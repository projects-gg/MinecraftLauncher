use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use futures::StreamExt;
use reqwest::StatusCode;
use tokio::io::{AsyncSeekExt, AsyncWriteExt};
use tokio_util::sync::CancellationToken;

use crate::client::{Http, backoff};
use crate::error::{NetError, Result, looks_offline, url_origin};
use crate::hash::{Checksum, Hasher, verify_file};

/// How much to trust files that already exist on disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VerifyMode {
    /// Re-hash existing files when a checksum is known. Safest; default for installs.
    #[default]
    Full,
    /// Trust existing files whose size matches. Fast repeat launches.
    Size,
    /// Trust any existing file. Offline launches.
    Exists,
}

/// One file to fetch. `urls` are tried in order (primary first, then mirrors).
#[derive(Debug, Clone)]
pub struct DownloadItem {
    pub urls: Vec<String>,
    pub dest: PathBuf,
    pub checksum: Option<Checksum>,
    pub size: Option<u64>,
    pub executable: bool,
}

impl DownloadItem {
    pub fn new(url: impl Into<String>, dest: impl Into<PathBuf>) -> Self {
        Self {
            urls: vec![url.into()],
            dest: dest.into(),
            checksum: None,
            size: None,
            executable: false,
        }
    }

    pub fn with_urls(urls: Vec<String>, dest: impl Into<PathBuf>) -> Self {
        Self {
            urls,
            dest: dest.into(),
            checksum: None,
            size: None,
            executable: false,
        }
    }

    pub fn mirror(mut self, url: impl Into<String>) -> Self {
        self.urls.push(url.into());
        self
    }

    pub fn checksum(mut self, checksum: Option<Checksum>) -> Self {
        self.checksum = checksum;
        self
    }

    pub fn sha1(self, hex: impl AsRef<str>) -> Self {
        self.checksum(Some(Checksum::sha1(hex)))
    }

    pub fn size(mut self, size: Option<u64>) -> Self {
        self.size = size;
        self
    }

    pub fn executable(mut self, executable: bool) -> Self {
        self.executable = executable;
        self
    }
}

/// Aggregated progress for a batch. Emitted at most every `progress_interval`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgress {
    pub total_files: usize,
    pub done_files: usize,
    pub total_bytes: u64,
    pub done_bytes: u64,
    /// The bytes that came over the network in this batch. A file found whole on disk, or the part
    /// an earlier attempt left, is only checked: it counts in `done_bytes`, never here. The speed
    /// is measured from these, and a batch that fetched nothing yet is only checking its files.
    pub fetched_bytes: u64,
    pub bytes_per_sec: u64,
}

pub type ProgressFn = Arc<dyn Fn(DownloadProgress) + Send + Sync>;

#[derive(Clone)]
pub struct DownloadOptions {
    pub concurrency: usize,
    pub verify: VerifyMode,
    pub cancel: CancellationToken,
    pub progress: Option<ProgressFn>,
    pub progress_interval: Duration,
}

impl Default for DownloadOptions {
    fn default() -> Self {
        Self {
            concurrency: 16,
            verify: VerifyMode::Full,
            cancel: CancellationToken::new(),
            progress: None,
            progress_interval: Duration::from_millis(120),
        }
    }
}

impl std::fmt::Debug for DownloadOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DownloadOptions")
            .field("concurrency", &self.concurrency)
            .field("verify", &self.verify)
            .field("has_progress", &self.progress.is_some())
            .finish()
    }
}

/// Runs `future` until it finishes or `cancel` fires. A cancelled future is dropped (a request
/// in flight is aborted) and [`NetError::Cancelled`] comes back. For single requests (metadata,
/// listings) that do not take a token themselves; downloads check the token on their own.
pub async fn until_cancelled<T, E>(
    cancel: &CancellationToken,
    future: impl std::future::Future<Output = std::result::Result<T, E>>,
) -> std::result::Result<T, E>
where
    E: From<NetError>,
{
    tokio::select! {
        biased;
        () = cancel.cancelled() => Err(NetError::Cancelled.into()),
        result = future => result,
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DownloadSummary {
    pub total: usize,
    pub downloaded: usize,
    pub skipped: usize,
    pub bytes: u64,
}

#[derive(Debug, Clone)]
pub struct Downloader {
    http: Http,
    /// A file a cancel or a dropped connection interrupted keeps what it got (its `.part` file).
    keep_partial: bool,
    /// How long the patient pass waits with nothing coming before it gives up ([`PATIENCE`]).
    patience: Duration,
    /// How long it waits for a server that has not answered at all ([`NEW_SERVER_PATIENCE`]).
    new_server_patience: Duration,
    /// Tests only: a write that would take a file past this many bytes fails as if the disk were
    /// full.
    #[cfg(test)]
    disk_full_after: Option<u64>,
    /// Tests only: whether servers answered a moment before the batch, for any server and for each
    /// one ([`crate::url_answered_within`]; the tests of one process share that clock); a server
    /// that answered during the batch still counts.
    #[cfg(test)]
    answered_lately: Option<bool>,
}

struct Counters {
    total_files: usize,
    done_files: AtomicUsize,
    total_bytes: AtomicU64,
    done_bytes: AtomicU64,
    /// Only what came over the network (a failed attempt's bytes too: they were fetched).
    fetched_bytes: AtomicU64,
}

impl Counters {
    fn snapshot(&self, bytes_per_sec: u64) -> DownloadProgress {
        DownloadProgress {
            total_files: self.total_files,
            done_files: self.done_files.load(Ordering::Relaxed),
            total_bytes: self.total_bytes.load(Ordering::Relaxed),
            done_bytes: self.done_bytes.load(Ordering::Relaxed),
            fetched_bytes: self.fetched_bytes.load(Ordering::Relaxed),
            bytes_per_sec,
        }
    }
}

/// How one file of a batch ended.
enum FileResult {
    Skipped,
    Downloaded(u64),
    Failed(NetError),
    /// Not done when the first pass stopped starting downloads ([`Health::broken`]): what its
    /// attempts ran into, if it had any.
    Waited(Option<NetError>),
}

impl FileResult {
    /// Another, gentler pass may bring it: it waited, or it failed on the way or on a busy server.
    fn worth_patience(&self) -> bool {
        match self {
            Self::Waited(_) => true,
            Self::Failed(error) => worth_patience(error),
            Self::Skipped | Self::Downloaded(_) => false,
        }
    }
}

/// The two passes of a batch (NET-HEAL, [`Downloader::download_all`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PassKind {
    /// A connection for each download at once (LIGHT), narrowing while downloads fail on the way.
    Quick,
    /// What the first pass could not bring, over one HTTP/2 connection per server, with longer waits.
    Patient,
}

struct Pass<'a> {
    kind: PassKind,
    lanes: Option<&'a Lanes>,
    /// When the pass began (a server that never answered gets [`NEW_SERVER_PATIENCE`] of it).
    since: Instant,
}

/// What both passes of a batch share.
struct Run<'a> {
    items: &'a [DownloadItem],
    /// Whether each file's size is in the total already: a file of unknown size adds the server's
    /// once, whichever pass gets it.
    accounted: &'a [AtomicBool],
    counters: &'a Counters,
    health: &'a Health,
    /// The caller's token: a cancel of the whole batch (not a full disk, not the patient pass
    /// giving up).
    user: &'a CancellationToken,
    /// Fires on a full disk: the files still running or queued stop.
    disk_full: &'a CancellationToken,
}

impl Downloader {
    pub fn new(http: Http) -> Self {
        Self {
            http,
            keep_partial: false,
            patience: PATIENCE,
            new_server_patience: NEW_SERVER_PATIENCE,
            #[cfg(test)]
            disk_full_after: None,
            #[cfg(test)]
            answered_lately: None,
        }
    }

    /// The same downloader for background downloads: a file a cancel or a dropped connection
    /// interrupts keeps what it got, and the next attempt (or the player's own launch) goes on
    /// from there. Any downloader resumes such a file when the whole file can be checked.
    pub fn keeping_partial_files(mut self) -> Self {
        self.keep_partial = true;
        self
    }

    /// The same downloader with another patience for its second pass: how long it waits with
    /// nothing coming before it gives up ([`PATIENCE`] by default; a server that never answered
    /// gets at most this too).
    pub fn with_patience(mut self, patience: Duration) -> Self {
        self.patience = patience;
        self
    }

    pub fn http(&self) -> &Http {
        &self.http
    }

    /// Download a single item. Returns `true` if it was fetched, `false` if the
    /// existing file was already valid.
    pub async fn download(&self, item: DownloadItem, options: &DownloadOptions) -> Result<bool> {
        let summary = self.download_all(vec![item], options).await?;
        Ok(summary.downloaded == 1)
    }

    /// Download many items in parallel. Items sharing a destination are fetched once.
    /// Fails with [`NetError::Batch`] if any item could not be fetched, after all
    /// other items have been attempted, so a retry only redoes the failures.
    ///
    /// Two passes (NET-HEAL). The first runs a connection for each download at once (LIGHT), fewer
    /// while downloads fail on the way ([`Lanes`]); once several fail in a row with nothing
    /// coming, it starts nothing more ([`Health`]). The second runs only when a server
    /// answered (during the batch or a moment before: the network is there): the files that failed
    /// on the way or on a busy server, and the ones that waited, go over one HTTP/2 connection per
    /// server (how every batch ran before LIGHT) with longer waits between attempts, until they
    /// come or nothing has come for [`PATIENCE`]. A transfer cut halfway keeps what it got
    /// when the whole file can be checked, and goes on from there. Without any answer (a computer
    /// without internet) the batch fails after its first failures, in seconds.
    ///
    /// A full disk stops the batch at once instead ([`NetError::is_disk_full`], the I/O error
    /// itself): every other file would fail the same way, each after a request of its own. The
    /// files already finished stay (verified, skipped by the next attempt) and partial files go.
    pub async fn download_all(
        &self,
        items: Vec<DownloadItem>,
        options: &DownloadOptions,
    ) -> Result<DownloadSummary> {
        let started = Instant::now();
        let mut seen = HashSet::new();
        let items: Vec<DownloadItem> = items
            .into_iter()
            .filter(|item| seen.insert(item.dest.clone()))
            .collect();

        let counters = Arc::new(Counters {
            total_files: items.len(),
            done_files: AtomicUsize::new(0),
            total_bytes: AtomicU64::new(items.iter().filter_map(|i| i.size).sum()),
            done_bytes: AtomicU64::new(0),
            fetched_bytes: AtomicU64::new(0),
        });

        // Stops with the batch, and at once when the batch is cancelled (no progress after that).
        let ticker_stop = options.cancel.child_token();
        let ticker = options.progress.clone().map(|progress| {
            tokio::spawn(run_ticker(
                Arc::clone(&counters),
                progress,
                options.progress_interval,
                ticker_stop.clone(),
            ))
        });

        // The files' own token: a full disk stops the files still running or queued, while
        // the caller's token keeps its meaning (a cancel of the whole batch).
        let disk_full = options.cancel.child_token();
        let file_options = DownloadOptions {
            cancel: disk_full.clone(),
            ..options.clone()
        };
        let at_once = options.concurrency.clamp(1, MAX_AT_ONCE);
        let accounted: Vec<AtomicBool> = items
            .iter()
            .map(|item| AtomicBool::new(item.size.is_some()))
            .collect();
        let health = Health::default();
        let run = Run {
            items: &items,
            accounted: &accounted,
            counters: &counters,
            health: &health,
            user: &options.cancel,
            disk_full: &disk_full,
        };

        let lanes = Lanes::new(at_once);
        let quick = Pass {
            kind: PassKind::Quick,
            since: Instant::now(),
            lanes: Some(&lanes),
        };
        let everything = (0..items.len()).map(|index| (index, None)).collect();
        let mut results: Vec<Option<FileResult>> = (0..items.len()).map(|_| None).collect();
        for (index, result) in self
            .run_pass(&run, everything, &quick, &file_options, at_once)
            .await
        {
            results[index] = Some(result);
        }

        // The second pass: the files that may come yet, while the network is there (a server
        // answered during the batch or a moment before; NET-HEAL). That includes a server first
        // asked while the line hiccups (a new install's asset server, a router refusing the first
        // burst of connections). Whether a failure then reads as a dropped connection or as no
        // answer at all (the troubleshooter's way) is decided per server, below.
        let again: Vec<usize> = (0..items.len())
            .filter(|&i| results[i].as_ref().is_some_and(FileResult::worth_patience))
            .collect();
        if !again.is_empty() && !disk_full.is_cancelled() && self.network_there(&health) {
            tracing::info!(
                files = again.len(),
                of = items.len(),
                "downloads failed on the way; trying them again gently"
            );
            let todo = again
                .iter()
                .map(|&index| match results[index].take() {
                    Some(FileResult::Failed(error) | FileResult::Waited(Some(error))) => {
                        (index, Some(error))
                    }
                    _ => (index, None),
                })
                .collect();
            // The pass gives up (this token) once nothing has come for a while.
            let give_up = disk_full.child_token();
            let patient_options = DownloadOptions {
                cancel: give_up.clone(),
                ..file_options.clone()
            };
            let watch = tokio::spawn(watch_progress(
                Arc::clone(&counters),
                self.patience,
                give_up.clone(),
            ));
            let patient = Pass {
                kind: PassKind::Patient,
                since: Instant::now(),
                lanes: None,
            };
            for (index, result) in self
                .run_pass(
                    &run,
                    todo,
                    &patient,
                    &patient_options,
                    at_once.min(PATIENT_AT_ONCE),
                )
                .await
            {
                results[index] = Some(result);
            }
            watch.abort();
        }

        ticker_stop.cancel();
        if let Some(handle) = ticker {
            let _ = handle.await;
        }
        if options.cancel.is_cancelled() {
            return Err(NetError::Cancelled);
        }
        if let Some(progress) = &options.progress {
            progress(counters.snapshot(0));
        }
        let mut results: Vec<(usize, FileResult)> = results
            .into_iter()
            .enumerate()
            .filter_map(|(index, result)| result.map(|result| (index, result)))
            .collect();
        // The files it stopped report a cancel; the batch reports the full disk.
        let full = results.iter().position(
            |(_, result)| matches!(result, FileResult::Failed(error) if error.is_disk_full()),
        );
        if let Some(position) = full
            && let (index, FileResult::Failed(error)) = results.swap_remove(position)
        {
            let dest = &items[index].dest;
            tracing::warn!(dest = %dest.display(), %error, "downloads stopped: the disk is full");
            return Err(error);
        }

        let mut summary = DownloadSummary {
            total: items.len(),
            ..Default::default()
        };
        // Every file that did not come is a failure, whatever stopped it (review P3-8: a file the
        // patient pass gave up before an attempt said anything used to pass for done). Failures
        // with an error of their own come first: they tell the cause.
        let mut failed = Vec::new();
        let mut unfinished = Vec::new();
        for (index, result) in results {
            let item = &items[index];
            let origin = item.urls.first().map_or("none", |url| url_origin(url));
            match result {
                FileResult::Skipped => summary.skipped += 1,
                FileResult::Downloaded(bytes) => {
                    summary.downloaded += 1;
                    summary.bytes += bytes;
                }
                FileResult::Failed(NetError::Cancelled) => return Err(NetError::Cancelled),
                FileResult::Failed(e) | FileResult::Waited(Some(e)) => {
                    tracing::warn!(dest = %item.dest.display(), error = %e, "download failed");
                    let text = e.to_string();
                    failed.push(Missed {
                        offline: e.is_network() || looks_offline(&text),
                        reached: failed_at(Some(&e), item)
                            .is_some_and(|url| self.reached(&health, url)),
                        cause: e.cause(),
                        origin,
                        text,
                    });
                }
                FileResult::Waited(None) => {
                    tracing::warn!(dest = %item.dest.display(), "download did not finish");
                    unfinished.push(Missed {
                        text: "the download did not finish: nothing came for a while".to_owned(),
                        cause: "timeout",
                        origin,
                        offline: true,
                        reached: failed_at(None, item)
                            .is_some_and(|url| self.reached(&health, url)),
                    });
                }
            }
        }
        failed.append(&mut unfinished);
        if let Some(error) = batch_error(&failed, summary.total) {
            return Err(error);
        }
        if summary.downloaded > 0 {
            // How fast a batch came (LIGHT): one line a batch, so a slow install says where.
            let elapsed_ms = started.elapsed().as_millis() as u64;
            tracing::debug!(
                files = summary.downloaded,
                skipped = summary.skipped,
                bytes = summary.bytes,
                elapsed_ms,
                at_once,
                kib_per_s = summary.bytes * 1000 / 1024 / elapsed_ms.max(1),
                "downloads done"
            );
        }
        Ok(summary)
    }

    /// The network is there: some server answered during the batch or a moment before (NET-HEAL,
    /// review round 2). The patient pass runs then, for every file that may come yet.
    fn network_there(&self, health: &Health) -> bool {
        if health.any_answered() {
            return true;
        }
        #[cfg(test)]
        if let Some(answered) = self.answered_lately {
            return answered;
        }
        crate::answered::any_answered_within(crate::answered::RECENT)
    }

    /// The server of `url` answered during the batch or a moment before (NET-HEAL,
    /// [`crate::url_answered_within`]): a failure with it is a line that broke (AG-KOPTU), not a
    /// server that never answered (AG-YOK, the troubleshooter's way).
    fn reached(&self, health: &Health, url: &str) -> bool {
        if health.answered(url) {
            return true;
        }
        #[cfg(test)]
        if let Some(answered) = self.answered_lately {
            return answered;
        }
        crate::url_answered_within(url, crate::answered::RECENT)
    }

    /// One pass over `todo` (an item's index and what an earlier pass ran into), `at_once` at a
    /// time. A file that hits a full disk stops the rest.
    async fn run_pass(
        &self,
        run: &Run<'_>,
        todo: Vec<(usize, Option<NetError>)>,
        pass: &Pass<'_>,
        options: &DownloadOptions,
        at_once: usize,
    ) -> Vec<(usize, FileResult)> {
        // Futures are built eagerly: a mapping closure inside the stream would make this
        // future higher-ranked and not `Send` for callers that spawn it (Tauri commands).
        let jobs: Vec<_> = todo
            .into_iter()
            .map(|(index, before)| async move {
                let result = self.fetch_one(run, index, before, pass, options).await;
                if matches!(&result, FileResult::Failed(error) if error.is_disk_full()) {
                    run.disk_full.cancel();
                }
                (index, result)
            })
            .collect();
        futures::stream::iter(jobs)
            .buffer_unordered(at_once.max(1))
            .collect()
            .await
    }

    async fn fetch_one(
        &self,
        run: &Run<'_>,
        index: usize,
        before: Option<NetError>,
        pass: &Pass<'_>,
        options: &DownloadOptions,
    ) -> FileResult {
        let item = &run.items[index];
        if pass.kind == PassKind::Quick {
            // Hashing a big existing file (a Java runtime's `lib/modules`) must not hold up a
            // cancel: the check is dropped (it only reads).
            let valid = tokio::select! {
                biased;
                () = options.cancel.cancelled() => return stopped(run, None),
                valid = verify_file(&item.dest, item.checksum.as_ref(), item.size, options.verify) => valid,
            };
            if valid {
                if let Some(size) = item.size {
                    run.counters.done_bytes.fetch_add(size, Ordering::Relaxed);
                }
                run.counters.done_files.fetch_add(1, Ordering::Relaxed);
                return FileResult::Skipped;
            }
            if item.urls.is_empty() {
                return FileResult::Failed(NetError::NoSource(item.dest.clone()));
            }
        }
        let (client, retries) = match pass.kind {
            PassKind::Quick => (self.http.files_client(), self.http.retries()),
            PassKind::Patient => (self.http.client(), PATIENT_RETRIES),
        };

        let mut last_error = before;
        for url in &item.urls {
            for attempt in 0..=retries {
                if options.cancel.is_cancelled() {
                    return stopped(run, last_error);
                }
                // A server that has never answered gets a shorter wait in the patient pass than
                // one whose line broke (review round 2): long enough for a hiccup at the first
                // contact, short enough that a filtered or blocked server is told within it.
                if pass.kind == PassKind::Patient
                    && pass.since.elapsed() >= self.patience.min(self.new_server_patience)
                    && !self.reached(run.health, url)
                {
                    return match last_error {
                        Some(error) => FileResult::Failed(error),
                        None => FileResult::Waited(None),
                    };
                }
                // The line broke: what has not come yet waits for the second pass.
                if pass.kind == PassKind::Quick && run.health.broken() {
                    return FileResult::Waited(last_error);
                }
                let lane = match pass.lanes {
                    Some(lanes) => match lanes.take(&options.cancel).await {
                        // The line broke while this one waited for a lane.
                        Some(_) if run.health.broken() => return FileResult::Waited(last_error),
                        Some(lane) => Some(lane),
                        None => return stopped(run, last_error),
                    },
                    None => None,
                };
                let kept_on_cancel = pass.kind == PassKind::Patient;
                match self
                    .stream_to_file(url, client, index, options, run, kept_on_cancel)
                    .await
                {
                    Ok(bytes) => {
                        if let Some(lane) = lane {
                            lane.end(LaneEnd::Came);
                        }
                        run.health.came();
                        run.counters.done_files.fetch_add(1, Ordering::Relaxed);
                        return FileResult::Downloaded(bytes);
                    }
                    Err(NetError::Cancelled) => {
                        drop(lane);
                        return stopped(run, last_error);
                    }
                    // No mirror can write to a full disk.
                    Err(error) if error.is_disk_full() => return FileResult::Failed(error),
                    Err(error) => {
                        let broke = on_the_way(&error);
                        if let Some(lane) = lane {
                            lane.end(if broke {
                                LaneEnd::Failed
                            } else {
                                LaneEnd::Other
                            });
                        }
                        if broke {
                            run.health.failed_on_the_way();
                        }
                        let transient = is_transient(&error);
                        tracing::debug!(%url, attempt, %error, transient, pass = ?pass.kind, "download attempt failed");
                        last_error = Some(error);
                        if !transient {
                            break; // try the next mirror right away
                        }
                        if attempt < retries {
                            let wait = match pass.kind {
                                PassKind::Quick => backoff(attempt),
                                // Up to 1.6 s, 3.2 s, 6.4 s, then 8 s: a line that comes back
                                // within half a minute or so is waited for.
                                PassKind::Patient => backoff(attempt + 2),
                            };
                            tokio::select! {
                                _ = options.cancel.cancelled() => return stopped(run, last_error),
                                _ = tokio::time::sleep(wait) => {}
                            }
                        }
                    }
                }
            }
        }
        match last_error {
            Some(error) => FileResult::Failed(error),
            None => FileResult::Failed(NetError::NoSource(item.dest.clone())),
        }
    }

    /// Writes the file at `url` (through `client`) into place. A transfer cut on the way, and
    /// with `kept_on_cancel` a cancel too, keeps what it got when the whole file can be checked
    /// once complete (the next attempt goes on from there); a background downloader always does.
    async fn stream_to_file(
        &self,
        url: &str,
        client: &reqwest::Client,
        index: usize,
        options: &DownloadOptions,
        run: &Run<'_>,
        kept_on_cancel: bool,
    ) -> Result<u64> {
        let item = &run.items[index];
        let counters = run.counters;
        let request_error = |source| NetError::Request {
            url: url.to_owned(),
            source,
        };
        let tmp = part_path(&item.dest);
        // What an interrupted download left goes on where it stopped, when the whole file can be
        // checked at the end (a part that does not belong to this file fails the check and goes).
        let mut resume_from = match &item.checksum {
            Some(_) => partial_len(&tmp, item.size).await,
            None => 0,
        };
        let mut response = tokio::select! {
            _ = options.cancel.cancelled() => return Err(NetError::Cancelled),
            r = request(client, url, resume_from) => r.map_err(request_error)?,
        };
        run.health.note_answer(url);
        if resume_from > 0 && !resumes(&response, resume_from) {
            let status = response.status();
            resume_from = 0;
            if status == StatusCode::PARTIAL_CONTENT || status == StatusCode::RANGE_NOT_SATISFIABLE
            {
                // The part does not fit the file the server has: start over without it.
                tracing::debug!(%url, status = status.as_u16(), "partial download not resumable");
                let _ = tokio::fs::remove_file(&tmp).await;
                response = tokio::select! {
                    _ = options.cancel.cancelled() => return Err(NetError::Cancelled),
                    r = request(client, url, 0) => r.map_err(request_error)?,
                };
            }
            // Otherwise the whole file came (no range support) and replaces the part, or an
            // error status is reported below and the part waits for the next attempt.
        }
        if !response.status().is_success() {
            return Err(NetError::Status {
                url: url.to_owned(),
                status: response.status().as_u16(),
            });
        }
        if let Some(len) = response.content_length()
            && !run.accounted[index].swap(true, Ordering::Relaxed)
        {
            counters
                .total_bytes
                .fetch_add(len + resume_from, Ordering::Relaxed);
        }

        if let Some(parent) = item.dest.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|e| NetError::io(parent, e))?;
        }
        let mut written = 0u64;
        // A background download, or a cancel that is not the player's, lets the write in
        // progress end so the part stays whole.
        let keep_on_cancel = self.keep_partial || kept_on_cancel;

        let result: Result<()> = async {
            let mut hasher = item.checksum.as_ref().map(|c| Hasher::new(c.algo));
            let mut file = if resume_from > 0 {
                // The part's bytes are checked again with the rest at the end.
                if let Some(fresh) = hasher.take() {
                    hasher = Some(hash_prefix(&tmp, resume_from, fresh).await?);
                }
                let mut file = tokio::fs::OpenOptions::new()
                    .write(true)
                    .open(&tmp)
                    .await
                    .map_err(|e| NetError::io(&tmp, e))?;
                file.set_len(resume_from)
                    .await
                    .map_err(|e| NetError::io(&tmp, e))?;
                file.seek(std::io::SeekFrom::End(0))
                    .await
                    .map_err(|e| NetError::io(&tmp, e))?;
                written = resume_from;
                counters
                    .done_bytes
                    .fetch_add(resume_from, Ordering::Relaxed);
                tracing::debug!(dest = %item.dest.display(), from = resume_from, "download resumed");
                file
            } else {
                tokio::fs::File::create(&tmp)
                    .await
                    .map_err(|e| NetError::io(&tmp, e))?
            };
            let mut stream = response.bytes_stream();
            loop {
                let next = tokio::select! {
                    _ = options.cancel.cancelled() => {
                        // What was written stays whole for the next attempt.
                        if keep_on_cancel {
                            let _ = tokio::time::timeout(KEEP_FLUSH, file.flush()).await;
                        }
                        return Err(NetError::Cancelled);
                    }
                    next = stream.next() => next,
                };
                let Some(chunk) = next else { break };
                let chunk = chunk.map_err(request_error)?;
                crate::answered::heard();
                if let Some(hasher) = hasher.as_mut() {
                    hasher.update(&chunk);
                }
                #[cfg(test)]
                if self
                    .disk_full_after
                    .is_some_and(|limit| written + chunk.len() as u64 > limit)
                {
                    let full = std::io::Error::from(std::io::ErrorKind::StorageFull);
                    return Err(NetError::io(&tmp, full));
                }
                // A slow disk (a busy USB drive) must not hold up a cancel either (a download that
                // keeps its part still lets the write in progress end, so the part stays whole).
                let cancelled = tokio::select! {
                    biased;
                    _ = options.cancel.cancelled() => true,
                    result = file.write_all(&chunk) => {
                        result.map_err(|e| NetError::io(&tmp, e))?;
                        false
                    }
                };
                if cancelled {
                    if keep_on_cancel {
                        let _ = tokio::time::timeout(KEEP_FLUSH, file.flush()).await;
                    }
                    return Err(NetError::Cancelled);
                }
                written += chunk.len() as u64;
                counters
                    .done_bytes
                    .fetch_add(chunk.len() as u64, Ordering::Relaxed);
                counters
                    .fetched_bytes
                    .fetch_add(chunk.len() as u64, Ordering::Relaxed);
            }
            file.flush().await.map_err(|e| NetError::io(&tmp, e))?;
            drop(file);

            if let Some(expected) = item.size
                && expected != written
            {
                return Err(NetError::Size {
                    path: item.dest.clone(),
                    expected,
                    actual: written,
                });
            }
            if let (Some(sum), Some(hasher)) = (&item.checksum, hasher) {
                let actual = hasher.finalize_hex();
                if actual != sum.hex {
                    return Err(NetError::Checksum {
                        path: item.dest.clone(),
                        expected: sum.hex.clone(),
                        actual,
                    });
                }
            }
            if item.executable {
                set_executable(&tmp).await?;
            }
            tokio::fs::rename(&tmp, &item.dest)
                .await
                .map_err(|e| NetError::io(&item.dest, e))
        }
        .await;

        if let Err(error) = result {
            counters.done_bytes.fetch_sub(written, Ordering::Relaxed);
            // What a dropped connection interrupted stays for the next attempt (NET-HEAL), and
            // what a cancel did in a background download or in the patient pass; only when the
            // whole file can be checked once it is complete.
            let cut = match error {
                NetError::Request { .. } => true,
                NetError::Cancelled => keep_on_cancel,
                _ => false,
            };
            let keep = cut && written > 0 && item.checksum.is_some();
            if !keep {
                let _ = tokio::fs::remove_file(&tmp).await;
            }
            return Err(error);
        }
        Ok(written)
    }
}

/// How a file stops when its token fired: the player's cancel is a cancel; a full disk or the
/// patient pass giving up leaves what its attempts ran into (or a file that only waited).
fn stopped(run: &Run<'_>, last_error: Option<NetError>) -> FileResult {
    if run.user.is_cancelled() {
        return FileResult::Failed(NetError::Cancelled);
    }
    match last_error {
        Some(error) => FileResult::Failed(error),
        None => FileResult::Waited(None),
    }
}

/// A GET, asking for the rest of the file from `from` on (and the bytes as stored, so the range
/// means the same as the part on disk) when there is a part to go on with.
async fn request(
    client: &reqwest::Client,
    url: &str,
    from: u64,
) -> std::result::Result<reqwest::Response, reqwest::Error> {
    let mut request = client.get(url);
    if from > 0 {
        request = request
            .header(reqwest::header::RANGE, format!("bytes={from}-"))
            .header(reqwest::header::ACCEPT_ENCODING, "identity");
    }
    request.send().await
}

/// What a batch learned about the connection (NET-HEAL).
#[derive(Default)]
struct Health {
    /// The servers that answered (any status) during the batch ([`crate::answered::server_of`]).
    answered: parking_lot::Mutex<HashSet<String>>,
    /// Downloads that failed on the way since a file last came.
    streak: AtomicUsize,
    /// [`BREAK_AFTER`] of them in a row: the first pass starts nothing more.
    broken: AtomicBool,
}

impl Health {
    /// Whether any server answered during the batch.
    fn any_answered(&self) -> bool {
        !self.answered.lock().is_empty()
    }

    /// Whether the server of `url` answered during the batch.
    fn answered(&self, url: &str) -> bool {
        crate::answered::server_of(url).is_some_and(|server| self.answered.lock().contains(&server))
    }

    fn note_answer(&self, url: &str) {
        if let Some(server) = crate::answered::server_of(url) {
            self.answered.lock().insert(server);
        }
        crate::answered::note(url);
    }

    fn came(&self) {
        self.streak.store(0, Ordering::Relaxed);
    }

    fn failed_on_the_way(&self) {
        if self.streak.fetch_add(1, Ordering::Relaxed) + 1 >= BREAK_AFTER
            && !self.broken.swap(true, Ordering::Relaxed)
        {
            tracing::info!("downloads keep failing on the way; the rest wait for a gentler pass");
        }
    }

    fn broken(&self) -> bool {
        self.broken.load(Ordering::Relaxed)
    }
}

/// How many downloads of the first pass run at once (NET-HEAL): the batch's number at first, a
/// quarter fewer each time one fails on the way (no connection, a timeout, a dropped transfer;
/// not below [`LANES_FLOOR`]), and one more with each file that comes. A home router or a
/// security program that cannot take dozens of new connections at once gets fewer; a good line
/// keeps them all.
struct Lanes {
    open: tokio::sync::Semaphore,
    sizes: parking_lot::Mutex<LaneSizes>,
}

struct LaneSizes {
    /// Lanes wanted now.
    want: usize,
    /// Lanes that exist, taken or free: more than `want` after a failure, until enough
    /// come back.
    have: usize,
    max: usize,
    floor: usize,
}

#[derive(Debug, Clone, Copy)]
enum LaneEnd {
    Came,
    Failed,
    Other,
}

impl Lanes {
    fn new(max: usize) -> Self {
        let max = max.max(1);
        Self {
            open: tokio::sync::Semaphore::new(max),
            sizes: parking_lot::Mutex::new(LaneSizes {
                want: max,
                have: max,
                max,
                floor: LANES_FLOOR.min(max),
            }),
        }
    }

    /// A free lane, once there is one; `None` when the token fires first.
    async fn take(&self, cancel: &CancellationToken) -> Option<Lane<'_>> {
        tokio::select! {
            biased;
            () = cancel.cancelled() => None,
            permit = self.open.acquire() => {
                // Counted by hand from here (`give_back`); the semaphore is never closed.
                permit.ok()?.forget();
                Some(Lane { lanes: self, end: LaneEnd::Other })
            }
        }
    }

    fn give_back(&self, end: LaneEnd) {
        let mut sizes = self.sizes.lock();
        match end {
            LaneEnd::Failed => sizes.want = (sizes.want - sizes.want / 4).max(sizes.floor),
            LaneEnd::Came => sizes.want = (sizes.want + 1).min(sizes.max),
            LaneEnd::Other => {}
        }
        if sizes.have > sizes.want {
            // This lane goes.
            sizes.have -= 1;
        } else {
            let more = sizes.want - sizes.have;
            sizes.have += more;
            self.open.add_permits(1 + more);
        }
    }
}

/// A taken lane, given back when it goes (an attempt that ends without saying how gives it back
/// as it was).
struct Lane<'a> {
    lanes: &'a Lanes,
    end: LaneEnd,
}

impl Lane<'_> {
    fn end(mut self, end: LaneEnd) {
        self.end = end;
    }
}

impl Drop for Lane<'_> {
    fn drop(&mut self) {
        self.lanes.give_back(self.end);
    }
}

/// Fires `give_up` once nothing has come for `patience` (no byte, no file): the patient pass
/// waits for a line that comes back, not for one that is gone.
async fn watch_progress(counters: Arc<Counters>, patience: Duration, give_up: CancellationToken) {
    let seen = |c: &Counters| {
        (
            c.fetched_bytes.load(Ordering::Relaxed),
            c.done_files.load(Ordering::Relaxed),
        )
    };
    let mut last = seen(&counters);
    let mut since = Instant::now();
    loop {
        tokio::select! {
            () = give_up.cancelled() => return,
            () = tokio::time::sleep(WATCH_EVERY) => {}
        }
        let now = seen(&counters);
        if now != last {
            last = now;
            since = Instant::now();
        } else if since.elapsed() >= patience {
            tracing::warn!(
                after_s = patience.as_secs(),
                "nothing came for a while; the downloads left are given up"
            );
            give_up.cancel();
            return;
        }
    }
}

/// The address a file's failure came from: its error's, else the file's first.
fn failed_at<'a>(error: Option<&'a NetError>, item: &'a DownloadItem) -> Option<&'a str> {
    match error {
        Some(
            NetError::Request { url, .. }
            | NetError::Status { url, .. }
            | NetError::Json { url, .. },
        ) => Some(url),
        _ => item.urls.first().map(String::as_str),
    }
}

/// A file of a batch that did not come, as the batch's error tells it.
struct Missed {
    text: String,
    cause: &'static str,
    origin: &'static str,
    /// It looked like the connection (DNS, connect, a timeout, a dropped transfer).
    offline: bool,
    /// Its server answered during the batch or a moment before.
    reached: bool,
}

/// The batch's error when any file did not come (`None` when all came): the first one's words,
/// "offline" when every one looked like the connection, "reached" when every one's server had
/// answered (NET-HEAL: one server that never answered keeps the troubleshooter's way).
fn batch_error(missed: &[Missed], total: usize) -> Option<NetError> {
    let first = missed.first()?;
    Some(NetError::Batch {
        failed: missed.len(),
        total,
        first: first.text.clone(),
        offline: missed.iter().all(|m| m.offline),
        cause: first.cause,
        origin: first.origin,
        reached: missed.iter().all(|m| m.reached),
    })
}

/// A failure a later attempt may get past: the connection (no connection, a timeout, a dropped
/// transfer) or a busy server (5xx, 429, 408). A missing file (404) or a damaged one is not.
fn worth_patience(error: &NetError) -> bool {
    match error {
        NetError::Request { .. } => true,
        NetError::Status { status, .. } => *status >= 500 || *status == 429 || *status == 408,
        _ => false,
    }
}

/// A download that failed on its way (no connection, a timeout, a dropped transfer), not on the
/// server's answer.
fn on_the_way(error: &NetError) -> bool {
    matches!(error, NetError::Request { .. })
}

/// How long a cancelled background download may take to write out what it already got.
const KEEP_FLUSH: Duration = Duration::from_secs(2);

/// Downloads of one batch at once, at most: each is a connection of its own (HTTP/1.1, the files
/// client). Assets run at twice the player's setting, so its 48 would open 96 to Mojang; measured
/// (LIGHT, 1188 assets): 8 at once 7.0 s, 16 3.2–4.3 s, 32 1.8–3.8 s, 64 1.7–3.4 s.
const MAX_AT_ONCE: usize = 48;

/// Downloads failing on the way in a row, with no file coming between them, after which the first
/// pass starts nothing more (NET-HEAL): a computer without internet hears so in seconds, a line
/// that broke hands the rest to the patient pass.
const BREAK_AFTER: usize = 8;

/// The fewest downloads at once the first pass narrows to ([`Lanes`]).
const LANES_FLOOR: usize = 4;

/// The patient pass (NET-HEAL): downloads at once (streams on one HTTP/2 connection per server;
/// up to 32 ran that way before LIGHT), attempts after the first, and how long it waits with
/// nothing coming before it gives up.
const PATIENT_AT_ONCE: usize = 32;
const PATIENT_RETRIES: u32 = 6;
const PATIENCE: Duration = Duration::from_secs(40);
/// How long the patient pass waits for a server that has not answered at all (review round 2):
/// a hiccup at the first contact passes within it, a filtered or blocked server is told after it.
const NEW_SERVER_PATIENCE: Duration = Duration::from_secs(15);
const WATCH_EVERY: Duration = Duration::from_millis(500);

/// The bytes an interrupted download left in its part file: some, and fewer than the whole file.
async fn partial_len(part: &Path, size: Option<u64>) -> u64 {
    match tokio::fs::metadata(part).await {
        Ok(meta)
            if meta.is_file() && meta.len() > 0 && size.is_none_or(|size| meta.len() < size) =>
        {
            meta.len()
        }
        _ => 0,
    }
}

/// The server sends the rest of the file from `from` on.
fn resumes(response: &reqwest::Response, from: u64) -> bool {
    response.status() == StatusCode::PARTIAL_CONTENT
        && response
            .headers()
            .get(reqwest::header::CONTENT_RANGE)
            .and_then(|value| value.to_str().ok())
            .and_then(range_start)
            == Some(from)
}

/// The first byte of a `Content-Range` value (`bytes 1000-4999/5000`).
fn range_start(value: &str) -> Option<u64> {
    let rest = value.trim().strip_prefix("bytes")?.trim_start();
    rest.split('-').next()?.trim().parse().ok()
}

/// `hasher` fed with the first `len` bytes of `part` (a resumed download), on the blocking pool.
async fn hash_prefix(part: &Path, len: u64, mut hasher: Hasher) -> Result<Hasher> {
    use std::io::Read;
    let path = part.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let file = std::fs::File::open(&path).map_err(|e| NetError::io(&path, e))?;
        let mut reader = file.take(len);
        let mut buf = vec![0u8; 256 * 1024];
        loop {
            let n = reader.read(&mut buf).map_err(|e| NetError::io(&path, e))?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        Ok(hasher)
    })
    .await
    .map_err(|e| NetError::Setup(format!("hash task panicked: {e}")))?
}

/// Network hiccups, server errors and corrupted transfers are worth retrying;
/// 404s and local I/O errors are not.
fn is_transient(error: &NetError) -> bool {
    match error {
        NetError::Request { .. } => true,
        NetError::Status { status, .. } => *status >= 500 || *status == 429 || *status == 408,
        NetError::Checksum { .. } | NetError::Size { .. } => true,
        _ => false,
    }
}

fn part_path(dest: &Path) -> PathBuf {
    let mut name = dest
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    name.push(".part");
    dest.with_file_name(name)
}

#[cfg(unix)]
async fn set_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    tokio::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .await
        .map_err(|e| NetError::io(path, e))
}

#[cfg(not(unix))]
async fn set_executable(_path: &Path) -> Result<()> {
    Ok(())
}

/// A batch's speed: the bytes that came over the network, over time. Files found whole on disk
/// are done but not fetched, so a launch that only checks its files shows no speed (it used to
/// read as gigabytes per second).
struct Speed {
    last_bytes: u64,
    last_at: Instant,
    value: f64,
}

impl Speed {
    fn new(now: Instant) -> Self {
        Self {
            last_bytes: 0,
            last_at: now,
            value: 0.0,
        }
    }

    /// The speed in bytes per second once `fetched` bytes in all came by `now`.
    fn update(&mut self, fetched: u64, now: Instant) -> u64 {
        let elapsed = now.duration_since(self.last_at).as_secs_f64();
        if elapsed > 0.0 {
            let instant = fetched.saturating_sub(self.last_bytes) as f64 / elapsed;
            // Exponential moving average keeps the speed readout calm.
            self.value = if self.value == 0.0 {
                instant
            } else {
                self.value * 0.75 + instant * 0.25
            };
        }
        self.last_bytes = fetched;
        self.last_at = now;
        self.value as u64
    }
}

async fn run_ticker(
    counters: Arc<Counters>,
    progress: ProgressFn,
    interval: Duration,
    stop: CancellationToken,
) {
    let mut speed = Speed::new(Instant::now());
    let mut last_emitted = None;
    loop {
        tokio::select! {
            _ = stop.cancelled() => break,
            _ = tokio::time::sleep(interval) => {}
        }
        let fetched = counters.fetched_bytes.load(Ordering::Relaxed);
        let snapshot = counters.snapshot(speed.update(fetched, Instant::now()));
        if last_emitted != Some(snapshot) {
            progress(snapshot);
            last_emitted = Some(snapshot);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn part_path_appends_suffix() {
        assert_eq!(
            part_path(Path::new("/a/b/client.jar")),
            PathBuf::from("/a/b/client.jar.part")
        );
        assert_eq!(
            part_path(Path::new("/a/b/obj")),
            PathBuf::from("/a/b/obj.part")
        );
    }

    #[test]
    fn transient_classification() {
        assert!(is_transient(&NetError::Status {
            url: String::new(),
            status: 503
        }));
        assert!(!is_transient(&NetError::Status {
            url: String::new(),
            status: 404
        }));
        assert!(!is_transient(&NetError::NoSource(PathBuf::new())));
    }

    #[test]
    fn patience_is_for_the_line_and_busy_servers() {
        let status = |status| NetError::Status {
            url: String::new(),
            status,
        };
        assert!(worth_patience(&status(503)));
        assert!(worth_patience(&status(429)));
        assert!(!worth_patience(&status(404)));
        assert!(!worth_patience(&NetError::Checksum {
            path: PathBuf::new(),
            expected: "a".into(),
            actual: "b".into(),
        }));
        assert!(!worth_patience(&NetError::NoSource(PathBuf::new())));
    }

    /// Every file that did not come fails the batch, an unfinished one without an error of its own
    /// too (review P3-8); one server that never answered keeps the batch "not reached".
    #[test]
    fn every_file_that_did_not_come_fails_the_batch() {
        let unfinished = |reached| Missed {
            text: "the download did not finish".to_owned(),
            cause: "timeout",
            origin: "assets",
            offline: true,
            reached,
        };
        assert!(batch_error(&[], 10).is_none());
        match batch_error(&[unfinished(true)], 10) {
            Some(NetError::Batch {
                failed: 1,
                total: 10,
                cause: "timeout",
                offline: true,
                reached: true,
                ..
            }) => {}
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            batch_error(&[unfinished(true), unfinished(false)], 10),
            Some(NetError::Batch {
                failed: 2,
                reached: false,
                ..
            })
        ));
    }

    /// The patient pass gives up while the last files are on their first attempt: they did not
    /// come, so the batch fails (review P3-8: it used to report them done).
    #[tokio::test]
    async fn files_given_up_before_any_error_still_fail_the_batch() {
        let dir = tempfile::tempdir().unwrap();
        let content = sample(8 * 1024);
        // One file comes, eight attempts break (the first pass stops), two files come in the
        // patient pass, then the server goes silent.
        let plan: Plan = Arc::new(|number, _| match number {
            0 | 9 | 10 => Reply::Serve,
            1..=8 => Reply::Close,
            _ => Reply::Hang,
        });
        let (base, _asked) = flaky_server(content.clone(), plan).await;
        let items = checked_items(&base, &content, dir.path(), 6);
        let mut downloader = downloader();
        downloader.answered_lately = Some(false);
        downloader.patience = Duration::from_secs(1);
        let options = DownloadOptions {
            concurrency: 1,
            ..DownloadOptions::default()
        };
        let error = tokio::time::timeout(
            Duration::from_secs(120),
            downloader.download_all(items, &options),
        )
        .await
        .expect("the batch kept running")
        .unwrap_err();
        match &error {
            NetError::Batch {
                failed,
                total,
                reached,
                ..
            } => {
                assert_eq!((*failed, *total), (3, 6), "{error:?}");
                assert!(*reached, "{error:?}");
            }
            other => panic!("{other:?}"),
        }
        for i in 0..3 {
            let file = dir.path().join(format!("file{i}"));
            assert_eq!(std::fs::read(file).unwrap(), content, "file{i}");
        }
    }

    /// One server answers, another never does (a filtered address, a blocked host): the patient
    /// pass gives the silent one a short time of its own (the network is there; a busy batch's
    /// patience would be longer), then the batch fails as not "reached", so the player gets AG-YOK
    /// and the troubleshooter's way rather than "the connection dropped" (review P2-5, round 2).
    /// The answering server's files are in place.
    #[tokio::test]
    async fn a_server_that_never_answers_still_reads_as_not_reached() {
        let dir = tempfile::tempdir().unwrap();
        let content = sample(8 * 1024);
        let plan: Plan = Arc::new(|_, _| Reply::Serve);
        let (good, _asked) = flaky_server(content.clone(), plan).await;
        let silent = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let mut items = checked_items(&good, &content, dir.path(), 4);
        items.extend((0..4).map(|i| {
            DownloadItem::new(
                format!("http://127.0.0.1:{silent}/f{i}"),
                dir.path().join(format!("silent{i}")),
            )
            .size(Some(10))
        }));
        let mut downloader = downloader();
        downloader.answered_lately = Some(false);
        // A busy batch's patience is long; a server that never answered gets a short one.
        downloader.patience = Duration::from_secs(30);
        downloader.new_server_patience = Duration::from_secs(2);
        let options = DownloadOptions {
            concurrency: 4,
            ..DownloadOptions::default()
        };
        let started = Instant::now();
        let error = tokio::time::timeout(
            Duration::from_secs(120),
            downloader.download_all(items, &options),
        )
        .await
        .expect("the batch kept running")
        .unwrap_err();
        let took = started.elapsed();
        match &error {
            NetError::Batch {
                failed,
                total,
                reached,
                offline,
                ..
            } => {
                assert_eq!((*failed, *total), (4, 8), "{error:?}");
                assert!(!*reached && *offline, "{error:?}");
            }
            other => panic!("{other:?}"),
        }
        assert!(
            took < Duration::from_secs(25),
            "not given up within the patience: {took:?}"
        );
        for i in 0..4 {
            let file = dir.path().join(format!("file{i}"));
            assert_eq!(std::fs::read(file).unwrap(), content, "file{i}");
        }
    }

    /// A server first asked while the line hiccups (a new install's asset server; a router that
    /// refuses the first burst of connections) gets the patient pass because another server
    /// answered, and every file comes once it answers (review round 2: per-server patience made
    /// it fail at once as "no internet").
    #[tokio::test]
    async fn a_new_server_that_hiccups_at_first_still_gets_the_patient_pass() {
        let dir = tempfile::tempdir().unwrap();
        let content = sample(8 * 1024);
        let (good, _) = flaky_server(content.clone(), Arc::new(|_, _| Reply::Serve)).await;
        let hiccup: Plan = Arc::new(|_, since| {
            if since >= Duration::from_secs(4) {
                Reply::Serve
            } else {
                Reply::Close
            }
        });
        let (late, _) = flaky_server(content.clone(), hiccup).await;
        let mut items = checked_items(&good, &content, dir.path(), 2);
        items.extend((0..6).map(|i| {
            DownloadItem::new(
                format!("{late}/late{i}"),
                dir.path().join(format!("late{i}")),
            )
            .sha1(crate::hash_bytes(&content, crate::HashAlgo::Sha1))
            .size(Some(content.len() as u64))
        }));
        let mut downloader = downloader();
        downloader.answered_lately = Some(false);
        let options = DownloadOptions {
            concurrency: 4,
            ..DownloadOptions::default()
        };
        let summary = tokio::time::timeout(
            Duration::from_secs(120),
            downloader.download_all(items, &options),
        )
        .await
        .expect("the batch kept running")
        .unwrap();
        assert_eq!(summary.downloaded, 8);
        for i in 0..6 {
            let file = dir.path().join(format!("late{i}"));
            assert_eq!(std::fs::read(file).unwrap(), content, "late{i}");
        }
    }

    /// Lanes narrow by a quarter on each failure on the way (not below the floor) and widen by
    /// one with each file that comes, up to the batch's number (NET-HEAL).
    #[tokio::test]
    async fn lanes_narrow_on_failures_and_widen_as_files_come() {
        let lanes = Lanes::new(32);
        let never = CancellationToken::new();
        for _ in 0..40 {
            lanes.take(&never).await.unwrap().end(LaneEnd::Failed);
        }
        assert_eq!(lanes.sizes.lock().want, LANES_FLOOR);
        assert_eq!(lanes.open.available_permits(), LANES_FLOOR);
        for _ in 0..40 {
            lanes.take(&never).await.unwrap().end(LaneEnd::Came);
        }
        assert_eq!(lanes.sizes.lock().want, 32);
        assert_eq!(lanes.open.available_permits(), 32);
        // A lane given back without a word changes nothing.
        drop(lanes.take(&never).await.unwrap());
        assert_eq!(lanes.open.available_permits(), 32);
        // Every lane taken: the token stops the wait.
        let one = Lanes::new(1);
        let held = one.take(&never).await.unwrap();
        let cancel = CancellationToken::new();
        cancel.cancel();
        assert!(one.take(&cancel).await.is_none());
        drop(held);
        assert_eq!(one.open.available_permits(), 1);
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Reply {
        /// The whole file, or the range asked for.
        Serve,
        /// The connection closes without a word.
        Close,
        /// Half of what it would send, then the connection closes.
        Half,
        /// The connection stays open and nothing is sent.
        Hang,
    }

    type Plan = Arc<dyn Fn(usize, Duration) -> Reply + Send + Sync>;

    /// A local HTTP server for `content` (ranges as in `range_server`) that asks `plan`, for each
    /// request (its number from 0, and the time since the first one), whether to answer, to close
    /// the connection without a word, to send half and close, or to keep silent. Records every
    /// request's range.
    async fn flaky_server(content: Vec<u8>, plan: Plan) -> (String, Asked) {
        use tokio::io::AsyncReadExt;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let asked: Asked = Arc::default();
        let log = Arc::clone(&asked);
        let content = Arc::new(content);
        let first = Arc::new(parking_lot::Mutex::new(None::<Instant>));
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let log = Arc::clone(&log);
                let content = Arc::clone(&content);
                let plan = Arc::clone(&plan);
                let first = Arc::clone(&first);
                tokio::spawn(async move {
                    let mut head = Vec::new();
                    let mut buf = [0u8; 1024];
                    while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                        match socket.read(&mut buf).await {
                            Ok(0) | Err(_) => return,
                            Ok(n) => head.extend_from_slice(&buf[..n]),
                        }
                    }
                    let text = String::from_utf8_lossy(&head).to_ascii_lowercase();
                    let from = text
                        .lines()
                        .find_map(|line| line.strip_prefix("range: bytes="))
                        .and_then(|value| value.trim().trim_end_matches('-').parse::<usize>().ok());
                    let number = {
                        let mut asked = log.lock();
                        asked.push(from.map(|from| from as u64));
                        asked.len() - 1
                    };
                    let since = first.lock().get_or_insert_with(Instant::now).elapsed();
                    let reply = plan(number, since);
                    if reply == Reply::Close {
                        return;
                    }
                    if reply == Reply::Hang {
                        tokio::time::sleep(Duration::from_secs(600)).await;
                        drop(socket);
                        return;
                    }
                    let total = content.len();
                    let start = from.filter(|&from| from < total).unwrap_or(0);
                    let body = &content[start..];
                    let header = if start > 0 {
                        format!(
                            "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {start}-{}/{total}\r\nConnection: close\r\n\r\n",
                            body.len(),
                            total - 1
                        )
                    } else {
                        format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        )
                    };
                    let sent = if reply == Reply::Half {
                        &body[..body.len() / 2]
                    } else {
                        body
                    };
                    if socket.write_all(header.as_bytes()).await.is_err() {
                        return;
                    }
                    let _ = socket.write_all(sent).await;
                    let _ = socket.flush().await;
                });
            }
        });
        (format!("http://{address}"), asked)
    }

    fn checked_items(base: &str, content: &[u8], dir: &Path, count: usize) -> Vec<DownloadItem> {
        (0..count)
            .map(|i| {
                DownloadItem::new(format!("{base}/file{i}"), dir.join(format!("file{i}")))
                    .sha1(crate::hash_bytes(content, crate::HashAlgo::Sha1))
                    .size(Some(content.len() as u64))
            })
            .collect()
    }

    /// A transfer cut halfway in an ordinary (not background) download keeps what came: the next
    /// attempt asks only for the rest (NET-HEAL; it used to start over every time).
    #[tokio::test]
    async fn a_transfer_cut_halfway_goes_on_from_where_it_stopped() {
        let dir = tempfile::tempdir().unwrap();
        let content = sample(64 * 1024);
        let plan: Plan = Arc::new(|number, _| {
            if number == 0 {
                Reply::Half
            } else {
                Reply::Serve
            }
        });
        let (base, asked) = flaky_server(content.clone(), plan).await;
        let dest = dir.path().join("file");
        downloader()
            .download_all(
                vec![checked_item(&base, &content, &dest)],
                &DownloadOptions::default(),
            )
            .await
            .unwrap();
        assert_eq!(*asked.lock(), [None, Some(32 * 1024)]);
        assert_eq!(std::fs::read(&dest).unwrap(), content);
        assert_eq!(leftovers(dir.path()), ["file"]);
    }

    /// A line that breaks for a few seconds in the middle of a batch (NET-HEAL): the first pass
    /// starts nothing more once several downloads fail in a row, and the patient pass brings every
    /// file once the line is back. Nothing is lost and nothing reads as "no internet".
    #[tokio::test]
    async fn a_line_that_breaks_for_a_while_still_brings_every_file() {
        let dir = tempfile::tempdir().unwrap();
        let content = sample(16 * 1024);
        let plan: Plan = Arc::new(|number, since| {
            if number < 3 || since >= Duration::from_secs(4) {
                Reply::Serve
            } else {
                Reply::Close
            }
        });
        let (base, asked) = flaky_server(content.clone(), plan).await;
        let items = checked_items(&base, &content, dir.path(), 24);
        let mut downloader = downloader();
        downloader.answered_lately = Some(false);
        let options = DownloadOptions {
            concurrency: 8,
            ..DownloadOptions::default()
        };
        let summary = tokio::time::timeout(
            Duration::from_secs(120),
            downloader.download_all(items, &options),
        )
        .await
        .expect("the batch kept running")
        .unwrap();
        assert_eq!(summary.downloaded, 24);
        for i in 0..24 {
            let file = dir.path().join(format!("file{i}"));
            assert_eq!(std::fs::read(file).unwrap(), content, "file{i}");
        }
        // The first pass stopped starting downloads: far fewer asks than 24 files x 4 attempts.
        let asks = asked.lock().len();
        assert!(asks < 24 * 4, "{asks} asks");
    }

    /// A computer without internet (nothing answers, nothing answered lately) hears so in seconds:
    /// the first pass stops after a few failures, no second pass waits, and the batch says
    /// "offline" and "not reached" (NET-HEAL).
    #[tokio::test]
    async fn without_internet_a_batch_fails_in_seconds() {
        let dir = tempfile::tempdir().unwrap();
        // A port nothing listens on: every connection is refused.
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let items: Vec<DownloadItem> = (0..300)
            .map(|i| {
                DownloadItem::new(
                    format!("http://127.0.0.1:{port}/f{i}"),
                    dir.path().join(format!("f{i}")),
                )
                .size(Some(10))
            })
            .collect();
        let mut downloader = downloader();
        downloader.answered_lately = Some(false);
        let options = DownloadOptions {
            concurrency: 16,
            ..DownloadOptions::default()
        };
        let started = Instant::now();
        let error = tokio::time::timeout(
            Duration::from_secs(120),
            downloader.download_all(items, &options),
        )
        .await
        .expect("the batch kept running")
        .unwrap_err();
        let took = started.elapsed();
        match &error {
            NetError::Batch {
                failed,
                total,
                offline,
                reached,
                ..
            } => {
                assert_eq!((*failed, *total), (300, 300));
                assert!(*offline && !*reached, "{error:?}");
            }
            other => panic!("{other:?}"),
        }
        assert!(took < Duration::from_secs(20), "took {took:?}");
        assert!(leftovers(dir.path()).is_empty());
    }

    /// A line that breaks for good after the server answered: the patient pass gives up once
    /// nothing has come for its patience, the batch says the network was reached, and the file
    /// cut halfway keeps its part for the next launch (NET-HEAL).
    #[tokio::test]
    async fn a_line_that_breaks_for_good_is_given_up_after_a_while() {
        let dir = tempfile::tempdir().unwrap();
        let content = sample(64 * 1024);
        let plan: Plan = Arc::new(|number, _| match number {
            0 => Reply::Serve,
            1 => Reply::Half,
            _ => Reply::Close,
        });
        let (base, _asked) = flaky_server(content.clone(), plan).await;
        let items = checked_items(&base, &content, dir.path(), 2);
        let mut downloader = downloader();
        downloader.answered_lately = Some(false);
        downloader.patience = Duration::from_secs(1);
        let options = DownloadOptions {
            concurrency: 1,
            ..DownloadOptions::default()
        };
        let started = Instant::now();
        let error = tokio::time::timeout(
            Duration::from_secs(120),
            downloader.download_all(items, &options),
        )
        .await
        .expect("the batch kept running")
        .unwrap_err();
        match &error {
            NetError::Batch {
                failed,
                total,
                offline,
                reached,
                ..
            } => {
                assert_eq!((*failed, *total), (1, 2));
                assert!(*offline && *reached, "{error:?}");
            }
            other => panic!("{other:?}"),
        }
        assert!(started.elapsed() < Duration::from_secs(60));
        assert_eq!(std::fs::read(dir.path().join("file0")).unwrap(), content);
        let part = std::fs::read(dir.path().join("file1.part")).unwrap();
        assert_eq!(&part[..], &content[..content.len() / 2]);
    }

    #[tokio::test]
    async fn existing_valid_files_are_skipped() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("abc.txt");
        std::fs::write(&dest, b"abc").unwrap();
        let http = Http::new(crate::HttpConfig::new("pl-net-test")).unwrap();
        let downloader = Downloader::new(http);
        // Unreachable URL: the item must be satisfied from disk without any request.
        let item = DownloadItem::new("http://127.0.0.1:9/never", &dest)
            .sha1("a9993e364706816aba3e25717850c26c9cd0d89d")
            .size(Some(3));
        let summary = downloader
            .download_all(vec![item.clone(), item], &DownloadOptions::default())
            .await
            .unwrap();
        assert_eq!(summary.total, 1, "duplicate destinations are merged");
        assert_eq!(summary.skipped, 1);
        assert_eq!(summary.downloaded, 0);
    }

    /// A local HTTP server that answers every request with `size` bytes, sent slowly (1 KiB
    /// every 20 ms), and counts the requests it got.
    async fn slow_server(size: usize) -> (String, Arc<AtomicUsize>) {
        use tokio::io::AsyncReadExt;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let requests = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&requests);
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let counter = Arc::clone(&counter);
                tokio::spawn(async move {
                    let mut head = Vec::new();
                    let mut buf = [0u8; 1024];
                    while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                        match socket.read(&mut buf).await {
                            Ok(0) | Err(_) => return,
                            Ok(n) => head.extend_from_slice(&buf[..n]),
                        }
                    }
                    counter.fetch_add(1, Ordering::SeqCst);
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {size}\r\nContent-Type: application/octet-stream\r\n\r\n"
                    );
                    if socket.write_all(header.as_bytes()).await.is_err() {
                        return;
                    }
                    let chunk = [b'x'; 1024];
                    let mut sent = 0;
                    while sent < size {
                        let n = chunk.len().min(size - sent);
                        if socket.write_all(&chunk[..n]).await.is_err() {
                            return;
                        }
                        sent += n;
                        tokio::time::sleep(Duration::from_millis(20)).await;
                    }
                });
            }
        });
        (format!("http://{address}"), requests)
    }

    fn leftovers(dir: &Path) -> Vec<String> {
        std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect()
    }

    /// Cancelling a running batch: the request in flight is aborted, queued files never start,
    /// the partial file goes, no progress is reported afterwards, and it all takes well under a
    /// second.
    #[tokio::test]
    async fn cancelling_stops_a_batch_at_once() {
        let dir = tempfile::tempdir().unwrap();
        let size = 4 * 1024 * 1024;
        let (base, requests) = slow_server(size).await;
        let items: Vec<DownloadItem> = (0..4)
            .map(|i| {
                DownloadItem::new(
                    format!("{base}/file{i}"),
                    dir.path().join(format!("file{i}")),
                )
                .size(Some(size as u64))
            })
            .collect();
        let downloader = Downloader::new(Http::new(crate::HttpConfig::new("pl-net-test")).unwrap());
        let cancel = CancellationToken::new();
        let reports = Arc::new(parking_lot::Mutex::new(Vec::<Instant>::new()));
        let seen = Arc::clone(&reports);
        let options = DownloadOptions {
            concurrency: 1,
            cancel: cancel.clone(),
            progress: Some(Arc::new(move |_| seen.lock().push(Instant::now()))),
            progress_interval: Duration::from_millis(20),
            ..DownloadOptions::default()
        };
        let run = tokio::spawn({
            let downloader = downloader.clone();
            async move { downloader.download_all(items, &options).await }
        });
        // Wait until the first file is being written (deadlines here only run out when something
        // is broken; a loaded machine is slow, not this slow).
        let part = dir.path().join("file0.part");
        let deadline = Instant::now() + Duration::from_secs(300);
        while !(part.is_file() && std::fs::metadata(&part).unwrap().len() > 0) {
            assert!(Instant::now() < deadline, "the download never started");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let cancelled_at = Instant::now();
        cancel.cancel();
        let result = tokio::time::timeout(Duration::from_secs(300), run)
            .await
            .expect("the batch kept running")
            .unwrap();
        let took = cancelled_at.elapsed();
        assert!(matches!(result, Err(NetError::Cancelled)), "{result:?}");
        // At once, not after the file (some 80 s more at 1 KiB every 20 ms).
        assert!(took < Duration::from_secs(30), "cancel took {took:?}");
        // Give a stray request or tick the chance to show up.
        tokio::time::sleep(Duration::from_millis(150)).await;
        assert_eq!(requests.load(Ordering::SeqCst), 1, "queued files started");
        assert!(
            leftovers(dir.path()).is_empty(),
            "{:?}",
            leftovers(dir.path())
        );
        assert!(
            reports.lock().iter().all(|at| *at <= cancelled_at + took),
            "progress was reported after the cancel"
        );
    }

    /// A batch cancelled before it starts makes no request at all.
    #[tokio::test]
    async fn a_cancelled_batch_makes_no_requests() {
        let dir = tempfile::tempdir().unwrap();
        let (base, requests) = slow_server(1024).await;
        let downloader = Downloader::new(Http::new(crate::HttpConfig::new("pl-net-test")).unwrap());
        let cancel = CancellationToken::new();
        cancel.cancel();
        let options = DownloadOptions {
            cancel,
            ..DownloadOptions::default()
        };
        let items = vec![DownloadItem::new(format!("{base}/a"), dir.path().join("a"))];
        let result = downloader.download_all(items, &options).await;
        assert!(matches!(result, Err(NetError::Cancelled)), "{result:?}");
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(requests.load(Ordering::SeqCst), 0);
        assert!(leftovers(dir.path()).is_empty());
    }

    /// A full disk stops a batch at once: the file being written goes, its mirror and the queued
    /// files are never asked for, files finished before stay, and the batch reports the full disk
    /// itself rather than a batch of failures.
    #[tokio::test]
    async fn a_full_disk_stops_the_batch() {
        let dir = tempfile::tempdir().unwrap();
        let size = 16 * 1024;
        let (base, requests) = slow_server(size).await;
        let done = dir.path().join("done");
        std::fs::write(&done, vec![b'x'; size]).unwrap();
        let mut items = vec![
            DownloadItem::new(format!("{base}/done"), &done).size(Some(size as u64)),
            DownloadItem::new(format!("{base}/file0"), dir.path().join("file0"))
                .mirror(format!("{base}/mirror0"))
                .size(Some(size as u64)),
        ];
        items.extend((1..4).map(|i| {
            DownloadItem::new(
                format!("{base}/file{i}"),
                dir.path().join(format!("file{i}")),
            )
            .size(Some(size as u64))
        }));
        let mut downloader =
            Downloader::new(Http::new(crate::HttpConfig::new("pl-net-test")).unwrap());
        downloader.disk_full_after = Some(4 * 1024);
        let options = DownloadOptions {
            concurrency: 1,
            ..DownloadOptions::default()
        };
        let result = tokio::time::timeout(
            Duration::from_secs(10),
            downloader.download_all(items, &options),
        )
        .await
        .expect("the batch kept running");
        let error = result.unwrap_err();
        assert!(error.is_disk_full(), "{error:?}");
        assert!(matches!(error, NetError::Io { .. }), "{error:?}");
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(
            requests.load(Ordering::SeqCst),
            1,
            "more files were asked for"
        );
        assert_eq!(leftovers(dir.path()), ["done"]);
    }

    #[test]
    fn content_ranges_are_read() {
        assert_eq!(range_start("bytes 1000-4999/5000"), Some(1000));
        assert_eq!(range_start("  bytes 0-9/*"), Some(0));
        assert_eq!(range_start("bytes */5000"), None);
        assert_eq!(range_start("items 1-2/3"), None);
    }

    /// The bytes a range test serves: not all the same, so a misplaced part shows.
    fn sample(len: usize) -> Vec<u8> {
        (0..len).map(|i| (i % 251) as u8).collect()
    }

    type Asked = Arc<parking_lot::Mutex<Vec<Option<u64>>>>;

    /// A local HTTP server for `content` that answers `Range: bytes=N-` with the rest when
    /// `ranges` is set (and with 416 past the end), and the whole file otherwise. Records the
    /// range of every request (`None` for a plain one). `slow`: 1 KiB every 20 ms.
    async fn range_server(content: Vec<u8>, ranges: bool, slow: bool) -> (String, Asked) {
        use tokio::io::AsyncReadExt;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let asked: Asked = Arc::default();
        let log = Arc::clone(&asked);
        let content = Arc::new(content);
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let log = Arc::clone(&log);
                let content = Arc::clone(&content);
                tokio::spawn(async move {
                    let mut head = Vec::new();
                    let mut buf = [0u8; 1024];
                    while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                        match socket.read(&mut buf).await {
                            Ok(0) | Err(_) => return,
                            Ok(n) => head.extend_from_slice(&buf[..n]),
                        }
                    }
                    let text = String::from_utf8_lossy(&head).to_ascii_lowercase();
                    let from = text
                        .lines()
                        .find_map(|line| line.strip_prefix("range: bytes="))
                        .and_then(|value| value.trim().trim_end_matches('-').parse::<usize>().ok());
                    log.lock().push(from.map(|from| from as u64));
                    let total = content.len();
                    let (status, range, body): (&str, Option<String>, &[u8]) = match from {
                        Some(from) if ranges && from >= total => (
                            "416 Range Not Satisfiable",
                            Some(format!("bytes */{total}")),
                            &[],
                        ),
                        Some(from) if ranges => (
                            "206 Partial Content",
                            Some(format!("bytes {from}-{}/{total}", total - 1)),
                            &content[from..],
                        ),
                        _ => ("200 OK", None, &content[..]),
                    };
                    let mut header = format!(
                        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n",
                        body.len()
                    );
                    if let Some(range) = range {
                        header.push_str(&format!("Content-Range: {range}\r\n"));
                    }
                    header.push_str("\r\n");
                    if socket.write_all(header.as_bytes()).await.is_err() {
                        return;
                    }
                    for chunk in body.chunks(1024) {
                        if socket.write_all(chunk).await.is_err() {
                            return;
                        }
                        if slow {
                            tokio::time::sleep(Duration::from_millis(20)).await;
                        }
                    }
                });
            }
        });
        (format!("http://{address}"), asked)
    }

    fn downloader() -> Downloader {
        Downloader::new(Http::new(crate::HttpConfig::new("pl-net-test")).unwrap())
    }

    fn checked_item(base: &str, content: &[u8], dest: &Path) -> DownloadItem {
        DownloadItem::new(format!("{base}/file"), dest)
            .sha1(crate::hash_bytes(content, crate::HashAlgo::Sha1))
            .size(Some(content.len() as u64))
    }

    /// A part an interrupted download left goes on from where it stopped, and the whole file is
    /// checked at the end.
    #[tokio::test]
    async fn a_part_left_behind_goes_on_where_it_stopped() {
        let dir = tempfile::tempdir().unwrap();
        let content = sample(64 * 1024);
        let (base, asked) = range_server(content.clone(), true, false).await;
        let dest = dir.path().join("file");
        std::fs::write(dir.path().join("file.part"), &content[..20_000]).unwrap();
        let summary = downloader()
            .download_all(
                vec![checked_item(&base, &content, &dest)],
                &DownloadOptions::default(),
            )
            .await
            .unwrap();
        assert_eq!(summary.downloaded, 1);
        assert_eq!(summary.bytes, content.len() as u64);
        assert_eq!(*asked.lock(), [Some(20_000)]);
        assert_eq!(std::fs::read(&dest).unwrap(), content);
        assert_eq!(leftovers(dir.path()), ["file"]);
    }

    /// The last progress a batch reported.
    fn last_progress() -> (DownloadOptions, Arc<parking_lot::Mutex<DownloadProgress>>) {
        let last = Arc::new(parking_lot::Mutex::new(DownloadProgress::default()));
        let sink = Arc::clone(&last);
        let options = DownloadOptions {
            progress: Some(Arc::new(move |p: DownloadProgress| *sink.lock() = p)),
            ..DownloadOptions::default()
        };
        (options, last)
    }

    /// A file found whole on disk is done but not fetched; only the server's bytes are.
    #[tokio::test]
    async fn checked_files_are_done_but_not_fetched() {
        let dir = tempfile::tempdir().unwrap();
        let content = sample(32 * 1024);
        let (base, _asked) = range_server(content.clone(), true, false).await;
        let present = dir.path().join("present");
        std::fs::write(&present, b"abc").unwrap();
        let on_disk = DownloadItem::new("http://127.0.0.1:9/never", &present)
            .sha1("a9993e364706816aba3e25717850c26c9cd0d89d")
            .size(Some(3));
        let (options, last) = last_progress();
        downloader()
            .download_all(
                vec![
                    on_disk,
                    checked_item(&base, &content, &dir.path().join("file")),
                ],
                &options,
            )
            .await
            .unwrap();
        let last = *last.lock();
        assert_eq!(last.done_bytes, 3 + content.len() as u64);
        assert_eq!(last.fetched_bytes, content.len() as u64);
    }

    /// A launch of an installed game only checks its files: nothing fetched, no speed.
    #[tokio::test]
    async fn a_batch_found_on_disk_fetches_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("abc.txt");
        std::fs::write(&dest, b"abc").unwrap();
        let item = DownloadItem::new("http://127.0.0.1:9/never", &dest)
            .sha1("a9993e364706816aba3e25717850c26c9cd0d89d")
            .size(Some(3));
        let (options, last) = last_progress();
        downloader()
            .download_all(vec![item], &options)
            .await
            .unwrap();
        let last = *last.lock();
        assert_eq!((last.done_files, last.done_bytes), (1, 3));
        assert_eq!((last.fetched_bytes, last.bytes_per_sec), (0, 0));
    }

    /// A part an interrupted download left is checked, not fetched again: only the rest counts.
    #[tokio::test]
    async fn a_resumed_part_fetches_only_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let content = sample(64 * 1024);
        let (base, _asked) = range_server(content.clone(), true, false).await;
        std::fs::write(dir.path().join("file.part"), &content[..20_000]).unwrap();
        let (options, last) = last_progress();
        downloader()
            .download_all(
                vec![checked_item(&base, &content, &dir.path().join("file"))],
                &options,
            )
            .await
            .unwrap();
        let last = *last.lock();
        assert_eq!(last.done_bytes, content.len() as u64);
        assert_eq!(last.fetched_bytes, content.len() as u64 - 20_000);
    }

    #[test]
    fn the_speed_counts_only_fetched_bytes() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut speed = Speed::new(start);
        // Files checked on disk fetch nothing: no speed, however fast the check runs.
        assert_eq!(speed.update(0, at(120)), 0);
        // 1 MB over the next second.
        assert_eq!(speed.update(1_000_000, at(1_120)), 1_000_000);
        // Nothing more for a second: the readout calms down instead of dropping at once.
        assert_eq!(speed.update(1_000_000, at(2_120)), 750_000);
    }

    /// A server without ranges sends the whole file, which replaces the part.
    #[tokio::test]
    async fn a_server_without_ranges_sends_the_whole_file() {
        let dir = tempfile::tempdir().unwrap();
        let content = sample(32 * 1024);
        let (base, asked) = range_server(content.clone(), false, false).await;
        let dest = dir.path().join("file");
        std::fs::write(dir.path().join("file.part"), &content[..5_000]).unwrap();
        downloader()
            .download_all(
                vec![checked_item(&base, &content, &dest)],
                &DownloadOptions::default(),
            )
            .await
            .unwrap();
        assert_eq!(*asked.lock(), [Some(5_000)]);
        assert_eq!(std::fs::read(&dest).unwrap(), content);
        assert_eq!(leftovers(dir.path()), ["file"]);
    }

    /// A part that does not belong to the file fails the check, goes, and the file comes again
    /// whole.
    #[tokio::test]
    async fn a_part_of_another_file_is_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let content = sample(32 * 1024);
        let (base, asked) = range_server(content.clone(), true, false).await;
        let dest = dir.path().join("file");
        std::fs::write(dir.path().join("file.part"), vec![b'?'; 10_000]).unwrap();
        downloader()
            .download_all(
                vec![checked_item(&base, &content, &dest)],
                &DownloadOptions::default(),
            )
            .await
            .unwrap();
        assert_eq!(*asked.lock(), [Some(10_000), None]);
        assert_eq!(std::fs::read(&dest).unwrap(), content);
    }

    /// A part longer than the file the server has (its size unknown here) gets 416 and goes.
    #[tokio::test]
    async fn a_part_past_the_end_starts_over() {
        let dir = tempfile::tempdir().unwrap();
        let content = sample(8 * 1024);
        let (base, asked) = range_server(content.clone(), true, false).await;
        let dest = dir.path().join("file");
        std::fs::write(dir.path().join("file.part"), sample(9 * 1024)).unwrap();
        let item = DownloadItem::new(format!("{base}/file"), &dest)
            .sha1(crate::hash_bytes(&content, crate::HashAlgo::Sha1));
        downloader()
            .download_all(vec![item], &DownloadOptions::default())
            .await
            .unwrap();
        assert_eq!(*asked.lock(), [Some(9 * 1024), None]);
        assert_eq!(std::fs::read(&dest).unwrap(), content);
    }

    /// Without a checksum a part could never be told apart from another file's: it is not used.
    #[tokio::test]
    async fn without_a_checksum_nothing_resumes() {
        let dir = tempfile::tempdir().unwrap();
        let content = sample(16 * 1024);
        let (base, asked) = range_server(content.clone(), true, false).await;
        let dest = dir.path().join("file");
        std::fs::write(dir.path().join("file.part"), &content[..4_000]).unwrap();
        let item =
            DownloadItem::new(format!("{base}/file"), &dest).size(Some(content.len() as u64));
        downloader()
            .download_all(vec![item], &DownloadOptions::default())
            .await
            .unwrap();
        assert_eq!(*asked.lock(), [None]);
        assert_eq!(std::fs::read(&dest).unwrap(), content);
    }

    /// A background download keeps what it got when it is cancelled; the next download (here an
    /// ordinary one, like the player's own launch) only asks for the rest.
    #[tokio::test]
    async fn a_background_download_keeps_its_part_for_the_next_one() {
        let dir = tempfile::tempdir().unwrap();
        let content = sample(256 * 1024);
        let (base, asked) = range_server(content.clone(), true, true).await;
        let dest = dir.path().join("file");
        let part = dir.path().join("file.part");
        let cancel = CancellationToken::new();
        let options = DownloadOptions {
            cancel: cancel.clone(),
            ..DownloadOptions::default()
        };
        let background = downloader().keeping_partial_files();
        let run = tokio::spawn({
            let item = checked_item(&base, &content, &dest);
            async move { background.download_all(vec![item], &options).await }
        });
        let deadline = Instant::now() + Duration::from_secs(10);
        while !(part.is_file() && std::fs::metadata(&part).unwrap().len() >= 8 * 1024) {
            assert!(Instant::now() < deadline, "the download never started");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        cancel.cancel();
        let result = tokio::time::timeout(Duration::from_secs(5), run)
            .await
            .expect("the batch kept running")
            .unwrap();
        assert!(matches!(result, Err(NetError::Cancelled)), "{result:?}");
        let kept = std::fs::metadata(&part).unwrap().len();
        assert!(kept > 0 && kept < content.len() as u64, "kept {kept}");
        assert_eq!(
            &std::fs::read(&part).unwrap()[..],
            &content[..kept as usize]
        );

        downloader()
            .download_all(
                vec![checked_item(&base, &content, &dest)],
                &DownloadOptions::default(),
            )
            .await
            .unwrap();
        assert_eq!(*asked.lock(), [None, Some(kept)]);
        assert_eq!(std::fs::read(&dest).unwrap(), content);
        assert_eq!(leftovers(dir.path()), ["file"]);
    }

    /// A single request that takes no token is dropped as soon as the token fires.
    #[tokio::test]
    async fn until_cancelled_aborts_a_request() {
        let (base, requests) = slow_server(4 * 1024 * 1024).await;
        let http = Http::new(crate::HttpConfig::new("pl-net-test")).unwrap();
        let cancel = CancellationToken::new();
        let trigger = cancel.clone();
        let fired = Arc::new(parking_lot::Mutex::new(None::<Instant>));
        // Fired once the request is at the server, however long that takes on a loaded machine
        // (a timer could fire before it was even sent).
        tokio::spawn({
            let requests = Arc::clone(&requests);
            let fired = Arc::clone(&fired);
            async move {
                while requests.load(Ordering::SeqCst) == 0 {
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
                *fired.lock() = Some(Instant::now());
                trigger.cancel();
            }
        });
        let result = until_cancelled(&cancel, http.get_bytes(&format!("{base}/big"))).await;
        assert!(matches!(result, Err(NetError::Cancelled)), "{result:?}");
        // The body would take some 80 s more (1 KiB every 20 ms).
        let took = fired.lock().expect("cancelled by the token").elapsed();
        assert!(took < Duration::from_secs(30), "{took:?}");
        assert_eq!(requests.load(Ordering::SeqCst), 1);
        // A finished future wins over a token cancelled later.
        let done: Result<u8> = until_cancelled(&CancellationToken::new(), async { Ok(7) }).await;
        assert_eq!(done.unwrap(), 7);
    }
}
