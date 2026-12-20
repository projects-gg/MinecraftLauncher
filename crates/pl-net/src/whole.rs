//! One file fetched whole into memory, patiently (UPD-RETRY): the launcher's own update, tens of
//! megabytes that must come complete. An address is asked again, a bounded few times with waits in
//! between, while it fails the passing way: no connection or no answer in time, a transfer that
//! broke, a busy server (5xx, 429). A transfer that broke goes on from where it stopped when the
//! server says it is still the same file (`Range` with `If-Range`), and starts over cleanly when it
//! cannot. An address whose answer is final (a 404), or that keeps failing, gives way to the next
//! one, the same file elsewhere, from its first byte. Only bytes come back: checking them (the
//! update's signature) is the caller's.

use std::time::{Duration, Instant, SystemTime};

use futures::StreamExt;
use reqwest::StatusCode;
use reqwest::header::{
    CONTENT_LENGTH, CONTENT_RANGE, ETAG, HeaderMap, IF_RANGE, LAST_MODIFIED, RANGE,
};

use crate::Http;
use crate::client::{MAX_RETRY_AFTER, random_unit, retry_after_delay};
use crate::error::{NetError, Result};

/// How patient [`Http::fetch_whole`] is with each address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WholePolicy {
    /// Asks of one address, the first included, while it fails the passing way.
    pub tries: u32,
    /// The waits before the second, third, … ask of an address (the last one repeats), each
    /// jittered between half and all of it; a busy server's `Retry-After` (capped) can make it longer.
    pub waits: Vec<Duration>,
    /// The largest file taken: a wrong answer never fills the memory.
    pub max_bytes: u64,
}

impl Default for WholePolicy {
    fn default() -> Self {
        Self {
            tries: 3,
            waits: vec![Duration::from_secs(2), Duration::from_secs(6)],
            max_bytes: 1 << 30,
        }
    }
}

/// An ask that failed this long after it started, without bringing anything new, already waited
/// (time-outs): its address is not asked again (NET-OFFLINE's rule for patient asks).
const SLOW_FAILURE: Duration = Duration::from_secs(20);

/// The file as far as it came from one address.
#[derive(Debug, Default)]
struct Part {
    bytes: Vec<u8>,
    /// The whole file's size, when the server said it.
    total: Option<u64>,
    /// What tells the same file again (a strong `ETag`, else `Last-Modified`): without it nothing
    /// resumes.
    validator: Option<String>,
    /// Bytes the latest ask brought (a transfer that started over can hold fewer than before).
    fresh: u64,
}

impl Part {
    /// Where the rest starts and the validator to ask it with, when the rest can be asked for.
    fn resume(&self) -> Option<(u64, String)> {
        let have = self.bytes.len() as u64;
        let total = self.total?;
        let validator = self.validator.clone()?;
        (have > 0 && have < total).then_some((have, validator))
    }

    fn start_over(&mut self) {
        self.bytes.clear();
        self.total = None;
        self.validator = None;
    }
}

impl Http {
    /// The file at the first of `urls` that gives it whole ([`WholePolicy`]). `progress` hears how much
    /// has come and of how much (from zero again when a transfer starts over). The error is the
    /// first address's own, the others only stand in for it: its cause tells what kept the file
    /// away where it lives.
    pub async fn fetch_whole<F>(
        &self,
        urls: &[String],
        policy: &WholePolicy,
        mut progress: F,
    ) -> Result<Vec<u8>>
    where
        F: FnMut(u64, Option<u64>) + Send,
    {
        let mut first: Option<NetError> = None;
        for url in urls {
            match self.fetch_from(url, policy, &mut progress).await {
                Ok(bytes) => return Ok(bytes),
                Err(error) => {
                    tracing::info!(%url, cause = error.cause(), %error, "a whole file did not come from this address");
                    first.get_or_insert(error);
                }
            }
        }
        Err(first.unwrap_or_else(|| NetError::AllMirrorsFailed {
            what: String::new(),
            last: "no URLs given".to_owned(),
        }))
    }

    async fn fetch_from<F>(
        &self,
        url: &str,
        policy: &WholePolicy,
        progress: &mut F,
    ) -> Result<Vec<u8>>
    where
        F: FnMut(u64, Option<u64>) + Send,
    {
        let mut part = Part::default();
        progress(0, None);
        let mut asked: u32 = 0;
        loop {
            asked += 1;
            let started = Instant::now();
            let (outcome, busy_wait) = self.ask(url, &mut part, policy.max_bytes, progress).await;
            let error = match outcome {
                Ok(()) => return Ok(std::mem::take(&mut part.bytes)),
                Err(error) => error,
            };
            let progressed = part.fresh > 0;
            if !passing(&error)
                || asked >= policy.tries.max(1)
                || (!progressed && started.elapsed() >= SLOW_FAILURE)
            {
                return Err(error);
            }
            let wait = wait_before(policy, asked, busy_wait, random_unit());
            tracing::debug!(%url, asked, have = part.bytes.len(), cause = error.cause(), wait_ms = wait.as_millis() as u64, "asking again");
            tokio::time::sleep(wait).await;
        }
    }

    /// One request for what `part` still lacks. With the failure comes the wait a busy server asked
    /// for, if it did.
    async fn ask<F>(
        &self,
        url: &str,
        part: &mut Part,
        max: u64,
        progress: &mut F,
    ) -> (Result<()>, Option<Duration>)
    where
        F: FnMut(u64, Option<u64>) + Send,
    {
        part.fresh = 0;
        let resume = part.resume();
        let mut request = self.files_client().get(url);
        if let Some((from, validator)) = &resume {
            request = request
                .header(RANGE, format!("bytes={from}-"))
                .header(IF_RANGE, validator.as_str());
        }
        let response = match request.send().await {
            Ok(response) => response,
            Err(source) => {
                return (
                    Err(NetError::Request {
                        url: url.to_owned(),
                        source,
                    }),
                    None,
                );
            }
        };
        crate::answered::note(url);
        let status = response.status();
        let headers = response.headers();
        match status {
            // The rest of the same file: from where it stopped, of the same size and, when the
            // answer says, the same version (a server or proxy that ignores `If-Range` would send
            // another file's rest).
            StatusCode::PARTIAL_CONTENT
                if resume.as_ref().is_some_and(|(from, sent)| {
                    content_range(headers) == Some((*from, part.total))
                        && validator(headers).is_none_or(|got| got == *sent)
                }) =>
            {
                tracing::debug!(%url, from = part.bytes.len(), "a broken transfer goes on");
            }
            StatusCode::OK => {
                // The whole file (again): a server without ranges, or a file that changed.
                part.start_over();
                part.total = content_length(headers);
                part.validator = validator(headers);
                progress(0, part.total);
            }
            StatusCode::PARTIAL_CONTENT | StatusCode::RANGE_NOT_SATISFIABLE => {
                // A part that does not fit what came: the next ask starts over.
                part.start_over();
                progress(0, None);
                return (
                    Err(NetError::Status {
                        url: url.to_owned(),
                        status: status.as_u16(),
                    }),
                    None,
                );
            }
            _ => {
                let busy = retry_after_delay(status, headers, SystemTime::now());
                return (
                    Err(NetError::Status {
                        url: url.to_owned(),
                        status: status.as_u16(),
                    }),
                    busy,
                );
            }
        }
        if let Some(total) = part.total
            && total > max
        {
            part.start_over();
            return (Err(too_large(url, max, total)), None);
        }
        let mut body = response.bytes_stream();
        while let Some(chunk) = body.next().await {
            match chunk {
                Ok(chunk) => {
                    part.bytes.extend_from_slice(&chunk);
                    part.fresh += chunk.len() as u64;
                    let have = part.bytes.len() as u64;
                    if have > max {
                        part.start_over();
                        return (Err(too_large(url, max, have)), None);
                    }
                    progress(have, part.total);
                }
                Err(source) => {
                    return (
                        Err(NetError::Request {
                            url: url.to_owned(),
                            source,
                        }),
                        None,
                    );
                }
            }
        }
        let have = part.bytes.len() as u64;
        match part.total {
            Some(total) if have != total => {
                if have > total {
                    // More than the server said: nothing of it can be trusted.
                    part.start_over();
                }
                (
                    Err(NetError::Size {
                        path: url.into(),
                        expected: total,
                        actual: have,
                    }),
                    None,
                )
            }
            _ => (Ok(()), None),
        }
    }
}

/// A failure the same address may get over: no connection or no answer in time, a transfer that
/// broke or ended early, a busy server, a part that did not fit (the next ask starts over). A
/// final answer (a 404) or a file larger than allowed is not asked again.
fn passing(error: &NetError) -> bool {
    match error {
        NetError::Request { .. } => true,
        NetError::Status { status, .. } => {
            *status >= 500 || matches!(*status, 206 | 408 | 416 | 429)
        }
        NetError::Size {
            expected, actual, ..
        } => actual < expected,
        _ => false,
    }
}

/// The wait before ask number `asked + 1` of an address: the policy's wait for it, jittered
/// between half and all of it (`unit` in [0, 1]), or a busy server's (capped) `Retry-After` when that is
/// longer.
fn wait_before(policy: &WholePolicy, asked: u32, busy: Option<Duration>, unit: f64) -> Duration {
    let index = usize::try_from(asked.saturating_sub(1)).unwrap_or(usize::MAX);
    let base = policy
        .waits
        .get(index)
        .or(policy.waits.last())
        .copied()
        .unwrap_or_default();
    let unit = if unit.is_finite() {
        unit.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let jittered = base / 2 + (base / 2).mul_f64(unit);
    match busy {
        Some(busy) => jittered.max(busy.min(MAX_RETRY_AFTER)),
        None => jittered,
    }
}

fn too_large(url: &str, max: u64, size: u64) -> NetError {
    NetError::Size {
        path: url.into(),
        expected: max,
        actual: size,
    }
}

fn content_length(headers: &HeaderMap) -> Option<u64> {
    headers
        .get(CONTENT_LENGTH)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// A strong `ETag` (a weak one cannot ask for a part), else `Last-Modified`.
fn validator(headers: &HeaderMap) -> Option<String> {
    let text = |name| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(str::trim)
            .filter(|value| !value.is_empty())
    };
    text(ETAG)
        .filter(|tag| !tag.starts_with("W/"))
        .or_else(|| text(LAST_MODIFIED))
        .map(str::to_owned)
}

/// The first byte and the whole size of a `Content-Range` value (`bytes 1000-4999/5000`; the size
/// `None` for `*`).
fn content_range(headers: &HeaderMap) -> Option<(u64, Option<u64>)> {
    let value = headers.get(CONTENT_RANGE)?.to_str().ok()?.trim();
    let range = value.strip_prefix("bytes ")?;
    let (span, total) = range.split_once('/')?;
    let (start, _) = span.split_once('-')?;
    let total = match total.trim() {
        "*" => None,
        total => Some(total.parse().ok()?),
    };
    Some((start.trim().parse().ok()?, total))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;
    use crate::HttpConfig;

    /// What the test server does on one ask.
    #[derive(Debug, Clone, Copy)]
    enum Reply {
        /// The file of `version` (its ETag `"v<version>"`); a `Range` asked with that ETag gets the
        /// rest (206). `cut`: the connection closes after this many body bytes.
        File {
            version: usize,
            ranges: bool,
            cut: Option<usize>,
        },
        /// The file of `version`, giving a `Range` its rest whatever the `If-Range` says (a server
        /// or proxy that ignores it).
        Careless { version: usize },
        /// Only this status, no body.
        Status(u16),
    }

    /// One ask as the server saw it: the range's first byte and the `If-Range` value.
    type Ask = (Option<u64>, Option<String>);

    struct Server {
        base: String,
        asks: Arc<parking_lot::Mutex<Vec<Ask>>>,
    }

    /// Bytes that are not all the same, so a misplaced part shows.
    fn sample(len: usize, seed: u8) -> Vec<u8> {
        (0..len)
            .map(|i| ((i % 251) as u8).wrapping_add(seed))
            .collect()
    }

    /// A local server that answers its asks with `replies` in order (the last one repeats);
    /// `files[version]` is what a `Reply::File` serves.
    async fn server(files: Vec<Vec<u8>>, replies: Vec<Reply>) -> Server {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let asks: Arc<parking_lot::Mutex<Vec<Ask>>> = Arc::default();
        let log = Arc::clone(&asks);
        let files = Arc::new(files);
        let replies = Arc::new(replies);
        let count = Arc::new(AtomicUsize::new(0));
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let (log, files, replies, count) = (
                    Arc::clone(&log),
                    Arc::clone(&files),
                    Arc::clone(&replies),
                    Arc::clone(&count),
                );
                tokio::spawn(async move {
                    let mut head = Vec::new();
                    let mut buf = [0u8; 1024];
                    while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                        match socket.read(&mut buf).await {
                            Ok(0) | Err(_) => return,
                            Ok(n) => head.extend_from_slice(&buf[..n]),
                        }
                    }
                    let text = String::from_utf8_lossy(&head).into_owned();
                    let header = |name: &str| {
                        text.lines().find_map(|line| {
                            let (key, value) = line.split_once(':')?;
                            key.trim()
                                .eq_ignore_ascii_case(name)
                                .then(|| value.trim().to_owned())
                        })
                    };
                    let from = header("range").and_then(|value| {
                        value
                            .strip_prefix("bytes=")?
                            .trim_end_matches('-')
                            .parse::<u64>()
                            .ok()
                    });
                    let if_range = header("if-range");
                    log.lock().push((from, if_range.clone()));
                    let index = count.fetch_add(1, Ordering::SeqCst);
                    let reply = replies[index.min(replies.len() - 1)];
                    let (head, body): (String, Vec<u8>) = match reply {
                        Reply::Status(status) => (
                            format!(
                                "HTTP/1.1 {status} X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                            ),
                            Vec::new(),
                        ),
                        Reply::File { .. } | Reply::Careless { .. } => {
                            let (version, ranges, cut, careful) = match reply {
                                Reply::File {
                                    version,
                                    ranges,
                                    cut,
                                } => (version, ranges, cut, true),
                                Reply::Careless { version } => (version, true, None, false),
                                Reply::Status(_) => unreachable!(),
                            };
                            let file = &files[version];
                            let etag = format!("\"v{version}\"");
                            let total = file.len();
                            let start = match from {
                                Some(from)
                                    if ranges
                                        && (!careful
                                            || if_range.as_deref() == Some(etag.as_str()))
                                        && (from as usize) < total =>
                                {
                                    Some(from as usize)
                                }
                                _ => None,
                            };
                            let (status, extra, rest) = match start {
                                Some(start) => (
                                    "206 Partial Content",
                                    format!(
                                        "Content-Range: bytes {start}-{}/{total}\r\n",
                                        total - 1
                                    ),
                                    &file[start..],
                                ),
                                None => ("200 OK", String::new(), &file[..]),
                            };
                            let sent = cut.map_or(rest.len(), |cut| cut.min(rest.len()));
                            (
                                format!(
                                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nETag: {etag}\r\n{extra}Connection: close\r\n\r\n",
                                    rest.len()
                                ),
                                rest[..sent].to_vec(),
                            )
                        }
                    };
                    if socket.write_all(head.as_bytes()).await.is_err() {
                        return;
                    }
                    let _ = socket.write_all(&body).await;
                    let _ = socket.shutdown().await;
                });
            }
        });
        Server {
            base: format!("http://{address}/file"),
            asks,
        }
    }

    fn http() -> Http {
        Http::new(HttpConfig::new("pl-net-test")).unwrap()
    }

    fn quick(tries: u32) -> WholePolicy {
        WholePolicy {
            tries,
            waits: vec![Duration::from_millis(5)],
            max_bytes: 1 << 20,
        }
    }

    async fn fetch(urls: &[String], policy: &WholePolicy) -> (Result<Vec<u8>>, Vec<u64>) {
        let mut heard = Vec::new();
        let result = http()
            .fetch_whole(urls, policy, |have, _| heard.push(have))
            .await;
        (result, heard)
    }

    #[tokio::test]
    async fn a_transfer_that_broke_goes_on_from_where_it_stopped() {
        let file = sample(64 * 1024, 0);
        let server = server(
            vec![file.clone()],
            vec![
                Reply::File {
                    version: 0,
                    ranges: true,
                    cut: Some(30_000),
                },
                Reply::File {
                    version: 0,
                    ranges: true,
                    cut: None,
                },
            ],
        )
        .await;
        let (result, _) = fetch(std::slice::from_ref(&server.base), &quick(3)).await;
        assert_eq!(result.unwrap(), file);
        assert_eq!(
            *server.asks.lock(),
            vec![(None, None), (Some(30_000), Some("\"v0\"".to_owned()))],
            "the second ask is for the rest of the same file"
        );
    }

    #[tokio::test]
    async fn a_server_without_ranges_starts_over_cleanly() {
        let file = sample(64 * 1024, 1);
        let server = server(
            vec![file.clone()],
            vec![
                Reply::File {
                    version: 0,
                    ranges: false,
                    cut: Some(30_000),
                },
                Reply::File {
                    version: 0,
                    ranges: false,
                    cut: None,
                },
            ],
        )
        .await;
        let (result, heard) = fetch(std::slice::from_ref(&server.base), &quick(3)).await;
        assert_eq!(result.unwrap(), file, "nothing doubled, nothing missing");
        let back = heard.windows(2).any(|pair| pair[1] < pair[0]);
        assert!(back, "the progress starts over with the file: {heard:?}");
    }

    #[tokio::test]
    async fn a_changed_file_starts_over_instead_of_mixing() {
        let old = sample(64 * 1024, 2);
        let new = sample(64 * 1024, 3);
        let server = server(
            vec![old, new.clone()],
            vec![
                Reply::File {
                    version: 0,
                    ranges: true,
                    cut: Some(30_000),
                },
                Reply::File {
                    version: 1,
                    ranges: true,
                    cut: None,
                },
            ],
        )
        .await;
        let (result, _) = fetch(std::slice::from_ref(&server.base), &quick(3)).await;
        assert_eq!(result.unwrap(), new);
    }

    #[tokio::test]
    async fn a_server_that_ignores_if_range_never_mixes_two_files() {
        let old = sample(64 * 1024, 9);
        let new = sample(64 * 1024, 10);
        let server = server(
            vec![old, new.clone()],
            vec![
                Reply::File {
                    version: 0,
                    ranges: true,
                    cut: Some(30_000),
                },
                // The file changed meanwhile, and the new one's rest comes for the old one's range.
                Reply::Careless { version: 1 },
            ],
        )
        .await;
        let (result, _) = fetch(std::slice::from_ref(&server.base), &quick(3)).await;
        assert_eq!(result.unwrap(), new);
        assert_eq!(
            server.asks.lock().len(),
            3,
            "the part is refused and the file asked whole"
        );
    }

    #[tokio::test]
    async fn a_busy_server_is_asked_again() {
        let file = sample(10_000, 4);
        let server = server(
            vec![file.clone()],
            vec![
                Reply::Status(503),
                Reply::Status(502),
                Reply::File {
                    version: 0,
                    ranges: true,
                    cut: None,
                },
            ],
        )
        .await;
        let (result, _) = fetch(std::slice::from_ref(&server.base), &quick(3)).await;
        assert_eq!(result.unwrap(), file);
        assert_eq!(server.asks.lock().len(), 3);
    }

    #[tokio::test]
    async fn a_final_answer_gives_way_to_the_next_address() {
        let file = sample(10_000, 5);
        let missing = server(vec![file.clone()], vec![Reply::Status(404)]).await;
        let mirror = server(
            vec![file.clone()],
            vec![Reply::File {
                version: 0,
                ranges: true,
                cut: None,
            }],
        )
        .await;
        let (result, _) = fetch(&[missing.base.clone(), mirror.base.clone()], &quick(3)).await;
        assert_eq!(result.unwrap(), file);
        assert_eq!(missing.asks.lock().len(), 1, "a 404 is not asked again");
    }

    #[tokio::test]
    async fn the_first_addresses_error_is_the_one_told() {
        let file = sample(10_000, 6);
        let busy = server(vec![file.clone()], vec![Reply::Status(503)]).await;
        let draft = server(vec![file], vec![Reply::Status(404)]).await;
        let (result, _) = fetch(&[busy.base.clone(), draft.base.clone()], &quick(3)).await;
        let error = result.unwrap_err();
        assert_eq!(error.cause(), "http5xx", "{error}");
        assert_eq!(busy.asks.lock().len(), 3, "a busy server gets its tries");
        assert_eq!(draft.asks.lock().len(), 1);
    }

    #[tokio::test]
    async fn a_file_larger_than_allowed_is_refused_at_once() {
        let file = sample(64 * 1024, 7);
        let server = server(
            vec![file],
            vec![Reply::File {
                version: 0,
                ranges: true,
                cut: None,
            }],
        )
        .await;
        let policy = WholePolicy {
            max_bytes: 10_000,
            ..quick(3)
        };
        let (result, _) = fetch(std::slice::from_ref(&server.base), &policy).await;
        assert_eq!(result.unwrap_err().cause(), "size");
        assert_eq!(server.asks.lock().len(), 1);
    }

    #[tokio::test]
    async fn a_line_that_keeps_breaking_gives_up_after_its_tries() {
        let file = sample(64 * 1024, 8);
        let server = server(
            vec![file],
            vec![Reply::File {
                version: 0,
                ranges: true,
                cut: Some(1_000),
            }],
        )
        .await;
        let (result, heard) = fetch(std::slice::from_ref(&server.base), &quick(3)).await;
        let error = result.unwrap_err();
        assert!(matches!(error.cause(), "dropped" | "size"), "{error}");
        assert_eq!(server.asks.lock().len(), 3);
        assert_eq!(
            heard.last().copied(),
            Some(3_000),
            "each ask brought the next part"
        );
    }

    #[tokio::test]
    async fn no_server_at_all_is_a_request_error() {
        // A port nothing listens on: the connection is refused.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        drop(listener);
        let (result, _) = fetch(&[format!("http://{address}/file")], &quick(2)).await;
        let error = result.unwrap_err();
        assert!(error.is_network(), "{error}");
    }

    #[test]
    fn waits_grow_and_a_busy_server_can_ask_for_longer() {
        let policy = WholePolicy {
            tries: 4,
            waits: vec![Duration::from_secs(2), Duration::from_secs(6)],
            max_bytes: 1,
        };
        assert_eq!(wait_before(&policy, 1, None, 1.0), Duration::from_secs(2));
        assert_eq!(wait_before(&policy, 1, None, 0.0), Duration::from_secs(1));
        assert_eq!(wait_before(&policy, 2, None, 1.0), Duration::from_secs(6));
        assert_eq!(
            wait_before(&policy, 3, None, 1.0),
            Duration::from_secs(6),
            "the last repeats"
        );
        assert_eq!(
            wait_before(&policy, 1, Some(Duration::from_secs(20)), 1.0),
            Duration::from_secs(20)
        );
        assert_eq!(
            wait_before(&policy, 1, Some(Duration::from_secs(3600)), 1.0),
            MAX_RETRY_AFTER,
            "capped"
        );
    }

    #[test]
    fn reads_content_ranges_and_validators() {
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_RANGE, "bytes 1000-4999/5000".parse().unwrap());
        assert_eq!(content_range(&headers), Some((1000, Some(5000))));
        headers.insert(CONTENT_RANGE, "bytes 0-9/*".parse().unwrap());
        assert_eq!(content_range(&headers), Some((0, None)));
        headers.insert(CONTENT_RANGE, "items 1-2/3".parse().unwrap());
        assert_eq!(content_range(&headers), None);

        let mut headers = HeaderMap::new();
        headers.insert(ETAG, "W/\"weak\"".parse().unwrap());
        assert_eq!(
            validator(&headers),
            None,
            "a weak tag cannot ask for a part"
        );
        headers.insert(
            LAST_MODIFIED,
            "Thu, 17 Dec 2026 22:19:42 GMT".parse().unwrap(),
        );
        assert_eq!(
            validator(&headers).as_deref(),
            Some("Thu, 17 Dec 2026 22:19:42 GMT")
        );
        headers.insert(ETAG, "\"6b6b\"".parse().unwrap());
        assert_eq!(validator(&headers).as_deref(), Some("\"6b6b\""));
    }

    #[test]
    fn only_passing_failures_are_asked_again() {
        let status = |status| NetError::Status {
            url: "https://cdn.projects.gg/x".into(),
            status,
        };
        assert!(passing(&status(503)));
        assert!(passing(&status(429)));
        assert!(passing(&status(416)), "the next ask starts over");
        assert!(!passing(&status(404)));
        assert!(!passing(&status(403)));
        let size = |expected, actual| NetError::Size {
            path: "x".into(),
            expected,
            actual,
        };
        assert!(passing(&size(100, 40)), "ended early");
        assert!(!passing(&size(100, 400)), "larger than allowed");
        assert!(!passing(&NetError::Cancelled));
    }
}
