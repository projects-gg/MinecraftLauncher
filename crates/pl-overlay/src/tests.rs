//! The whole path through real sockets: [`Overlay`] with a fake friends feature, and a mock mod that
//! connects the way the real one does (port and token from the game's JVM arguments, `hello`,
//! then frames both ways).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use pl_social::{
    CallAnswer as SocialAnswer, ChatChangeView, ChatPage, MessageState, PresenceState, SocialError,
    SocialNotice, SocialUpdate, SocialView,
};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::time::timeout;

use crate::feed::tests::{chat2_view, message, view};
use crate::protocol::ByeReason;
use crate::{Endpoint, Overlay, OverlayConfig, OverlayStatus, PORT_ARG, SocialActions, TOKEN_ARG};

/// The longest a test waits for a frame or a call: a loaded machine takes seconds where an idle
/// one takes milliseconds, and a test that hangs still fails.
const WAIT: Duration = Duration::from_secs(60);

#[derive(Default)]
struct Calls {
    sent: Vec<(String, String)>,
    replies: Vec<(String, String, i64)>,
    stickers: Vec<(String, String, Option<i64>)>,
    discarded: Vec<String>,
    read: Vec<String>,
    typing: Vec<String>,
    reacts: Vec<(String, i64, String, bool)>,
    unfurls: Vec<(String, String)>,
    dismissed: Vec<String>,
    answers: Vec<(String, SocialAnswer)>,
    refuse: Option<SocialError>,
    refuse_reaction: Option<SocialError>,
    /// SKIN1-O: the service offers codeless linking; the permits asked for (by name); a refusal;
    /// how often the permit was closed.
    codeless: bool,
    permits: Vec<String>,
    refuse_permit: bool,
    closed: u32,
    /// OVL-UX: the friend menu's actions as the service heard them, and a refusal for the next.
    invites: Vec<String>,
    removed: Vec<String>,
    blocks: Vec<String>,
    reports: Vec<(String, pl_social::ReportReason, Option<String>, bool)>,
    /// VOICE-O: the voice room each report carried.
    report_rooms: Vec<Option<String>>,
    refuse_people: Option<SocialError>,
    /// OVL-UX2: the categories saved, crew invites, crewmates asked and requests accepted.
    groups_saved: Vec<(Vec<pl_social::FriendGroup>, Vec<pl_social::GroupMember>)>,
    crew_invites: Vec<(String, String)>,
    crewmates_asked: Vec<String>,
    accepted: Vec<String>,
    /// OVL-SOC 2: friend requests declined.
    declined: Vec<String>,
    /// OVL-UX3: crew rows taken: (crew, member, what: `mod`, `unmod`, `lead` or `remove`).
    crew_rows: Vec<(String, String, &'static str)>,
    /// OVL-SOC2: the management presses the service heard, and what it answers next (else done).
    manages: Vec<crate::Manage>,
    managed: std::collections::VecDeque<pl_social::Result<crate::Managed>>,
}

/// A permit as the service makes them: `i` and 32 base64url characters.
const NONCE: &str = "iAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAB";

/// The friends feature as the overlay uses it, recording what it was asked.
#[derive(Clone)]
struct FakeSocial {
    view: Arc<Mutex<SocialView>>,
    calls: Arc<Mutex<Calls>>,
}

impl FakeSocial {
    fn new(view: SocialView) -> Self {
        Self {
            view: Arc::new(Mutex::new(view)),
            calls: Arc::new(Mutex::new(Calls::default())),
        }
    }

    fn calls(&self) -> std::sync::MutexGuard<'_, Calls> {
        self.calls.lock().unwrap()
    }
}

impl SocialActions for FakeSocial {
    fn view(&self) -> SocialView {
        self.view.lock().unwrap().clone()
    }

    fn chat_page(&self, conv: &str) -> ChatPage {
        let mut linked = message("i:3", "f-ayse", false, MessageState::Sent);
        linked.text = "bak https://youtu.be/dQw4w9WgXcQ".into();
        linked.at = now_ms();
        ChatPage {
            conv: conv.to_owned(),
            messages: vec![
                message("i:1", "f-ayse", false, MessageState::Sent),
                message("i:2", "me", true, MessageState::Sent),
                linked,
            ],
            more: false,
        }
    }

    fn chat_send(&self, conv: &str, text: &str) -> pl_social::Result<String> {
        let mut calls = self.calls();
        if let Some(error) = calls.refuse.take() {
            return Err(error);
        }
        calls.sent.push((conv.to_owned(), text.to_owned()));
        Ok(format!("n:k{}", calls.sent.len()))
    }

    fn chat_reply(&self, conv: &str, text: &str, reply: i64) -> pl_social::Result<String> {
        let mut calls = self.calls();
        calls
            .replies
            .push((conv.to_owned(), text.to_owned(), reply));
        Ok(format!("n:r{}", calls.replies.len()))
    }

    fn chat_sticker(
        &self,
        conv: &str,
        sticker: &str,
        reply: Option<i64>,
    ) -> pl_social::Result<String> {
        let mut calls = self.calls();
        calls
            .stickers
            .push((conv.to_owned(), sticker.to_owned(), reply));
        Ok(format!("n:s{}", calls.stickers.len()))
    }

    fn chat_discard(&self, key: &str) {
        self.calls().discarded.push(key.to_owned());
    }

    fn chat_read(&self, conv: &str) {
        self.calls().read.push(conv.to_owned());
    }

    fn chat_typing(&self, conv: &str) {
        self.calls().typing.push(conv.to_owned());
    }

    fn chat_react(
        &self,
        conv: &str,
        id: i64,
        emoji: &str,
        on: bool,
    ) -> impl Future<Output = pl_social::Result<()>> + Send + 'static {
        let mut calls = self.calls();
        calls
            .reacts
            .push((conv.to_owned(), id, emoji.to_owned(), on));
        std::future::ready(calls.refuse_reaction.take().map_or(Ok(()), Err))
    }

    fn chat_unfurl(
        &self,
        conv: &str,
        key: &str,
    ) -> impl Future<Output = pl_social::Result<()>> + Send + 'static {
        self.calls().unfurls.push((conv.to_owned(), key.to_owned()));
        std::future::ready(Ok(()))
    }

    fn dismiss_invite(&self, id: &str) {
        self.calls().dismissed.push(id.to_owned());
    }

    fn answer_call(
        &self,
        call: &str,
        answer: SocialAnswer,
    ) -> impl Future<Output = pl_social::Result<bool>> + Send + 'static {
        self.calls().answers.push((call.to_owned(), answer));
        std::future::ready(Ok(true))
    }

    fn codeless_offered(&self) -> bool {
        self.calls().codeless
    }

    fn codeless_permit(
        &self,
        name: &str,
    ) -> impl Future<Output = Option<pl_social::McIntent>> + Send + 'static {
        let mut calls = self.calls();
        calls.permits.push(name.to_owned());
        let intent = (!calls.refuse_permit).then(|| pl_social::McIntent {
            nonce: NONCE.to_owned(),
            expires_at: now_ms() / 1000 + 1_800,
        });
        std::future::ready(intent)
    }

    fn codeless_close(&self) -> impl Future<Output = ()> + Send + 'static {
        self.calls().closed += 1;
        std::future::ready(())
    }

    fn invite(
        &self,
        friend: &str,
    ) -> impl Future<Output = pl_social::Result<pl_social::InviteResult>> + Send + 'static {
        let mut calls = self.calls();
        calls.invites.push(friend.to_owned());
        let answer = match calls.refuse_people.take() {
            Some(error) => Err(error),
            // Can is offline: the invite waits for him.
            None if friend == "f-can" => Ok(pl_social::InviteResult::Queued),
            None => Ok(pl_social::InviteResult::Delivered),
        };
        std::future::ready(answer)
    }

    fn remove_friend(
        &self,
        friend: &str,
    ) -> impl Future<Output = pl_social::Result<()>> + Send + 'static {
        let mut calls = self.calls();
        calls.removed.push(friend.to_owned());
        std::future::ready(calls.refuse_people.take().map_or(Ok(()), Err))
    }

    fn block(&self, friend: &str) -> impl Future<Output = pl_social::Result<()>> + Send + 'static {
        let mut calls = self.calls();
        calls.blocks.push(friend.to_owned());
        std::future::ready(calls.refuse_people.take().map_or(Ok(()), Err))
    }

    fn report_player(
        &self,
        friend: &str,
        reason: pl_social::ReportReason,
        note: Option<String>,
        block: bool,
        voice: Option<String>,
    ) -> impl Future<Output = pl_social::Result<()>> + Send + 'static {
        let mut calls = self.calls();
        calls.reports.push((friend.to_owned(), reason, note, block));
        calls.report_rooms.push(voice);
        std::future::ready(calls.refuse_people.take().map_or(Ok(()), Err))
    }

    fn save_groups(
        &self,
        groups: Vec<pl_social::FriendGroup>,
        members: Vec<pl_social::GroupMember>,
    ) -> impl Future<Output = pl_social::Result<()>> + Send + 'static {
        let mut calls = self.calls();
        calls.groups_saved.push((groups, members));
        std::future::ready(calls.refuse_people.take().map_or(Ok(()), Err))
    }

    fn invite_to_team(
        &self,
        team: &str,
        friend: &str,
    ) -> impl Future<Output = pl_social::Result<()>> + Send + 'static {
        let mut calls = self.calls();
        calls
            .crew_invites
            .push((team.to_owned(), friend.to_owned()));
        std::future::ready(calls.refuse_people.take().map_or(Ok(()), Err))
    }

    fn request_crewmate(
        &self,
        user: &str,
    ) -> impl Future<Output = pl_social::Result<pl_social::SendOutcome>> + Send + 'static {
        let mut calls = self.calls();
        calls.crewmates_asked.push(user.to_owned());
        let answer = calls
            .refuse_people
            .take()
            .map_or(Ok(pl_social::SendOutcome::Requested), Err);
        std::future::ready(answer)
    }

    fn accept(&self, user: &str) -> impl Future<Output = pl_social::Result<()>> + Send + 'static {
        let mut calls = self.calls();
        calls.accepted.push(user.to_owned());
        std::future::ready(calls.refuse_people.take().map_or(Ok(()), Err))
    }

    fn decline(&self, user: &str) -> impl Future<Output = pl_social::Result<()>> + Send + 'static {
        let mut calls = self.calls();
        calls.declined.push(user.to_owned());
        std::future::ready(calls.refuse_people.take().map_or(Ok(()), Err))
    }

    fn set_team_moderator(
        &self,
        team: &str,
        member: &str,
        moderator: bool,
    ) -> impl Future<Output = pl_social::Result<()>> + Send + 'static {
        let mut calls = self.calls();
        let what = if moderator { "mod" } else { "unmod" };
        calls
            .crew_rows
            .push((team.to_owned(), member.to_owned(), what));
        std::future::ready(calls.refuse_people.take().map_or(Ok(()), Err))
    }

    fn transfer_team_founder(
        &self,
        team: &str,
        member: &str,
    ) -> impl Future<Output = pl_social::Result<()>> + Send + 'static {
        let mut calls = self.calls();
        calls
            .crew_rows
            .push((team.to_owned(), member.to_owned(), "lead"));
        std::future::ready(calls.refuse_people.take().map_or(Ok(()), Err))
    }

    fn remove_team_member(
        &self,
        team: &str,
        member: &str,
    ) -> impl Future<Output = pl_social::Result<()>> + Send + 'static {
        let mut calls = self.calls();
        calls
            .crew_rows
            .push((team.to_owned(), member.to_owned(), "remove"));
        std::future::ready(calls.refuse_people.take().map_or(Ok(()), Err))
    }

    fn manage(
        &self,
        act: crate::Manage,
    ) -> impl Future<Output = pl_social::Result<crate::Managed>> + Send + 'static {
        let mut calls = self.calls();
        calls.manages.push(act);
        std::future::ready(
            calls
                .managed
                .pop_front()
                .unwrap_or(Ok(crate::Managed::Done)),
        )
    }
}

/// The mod's side of the bridge.
struct MockMod {
    reader: BufReader<OwnedReadHalf>,
    writer: OwnedWriteHalf,
}

impl MockMod {
    /// Reads `-Dprojects.overlay.port` and `-Dprojects.overlay.token` like the mod reads its system
    /// properties, connects and says hello.
    async fn connect(endpoint: &Endpoint) -> Self {
        Self::connect_with(endpoint, &[]).await
    }

    /// [`MockMod::connect`] for a mod with these hello features.
    async fn connect_with(endpoint: &Endpoint, features: &[&str]) -> Self {
        let args = endpoint.jvm_args();
        let value = |prefix: &str| {
            args.iter()
                .find_map(|arg| arg.strip_prefix(prefix))
                .unwrap()
                .to_owned()
        };
        let port: u16 = value(PORT_ARG).parse().unwrap();
        let token = value(TOKEN_ARG);
        let stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let (read, writer) = stream.into_split();
        let mut client = Self {
            reader: BufReader::new(read),
            writer,
        };
        client
            .send(serde_json::json!({
                "t": "hello", "proto": 1, "token": token, "mod": "0.2.0", "mc": "26.1.2",
                "lang": "tr_tr", "features": features
            }))
            .await;
        client
    }

    async fn send(&mut self, frame: serde_json::Value) {
        self.writer
            .write_all(format!("{frame}\n").as_bytes())
            .await
            .unwrap();
    }

    async fn next(&mut self) -> Option<serde_json::Value> {
        let mut line = String::new();
        let n = timeout(WAIT, self.reader.read_line(&mut line))
            .await
            .expect("no frame in time")
            .unwrap_or(0);
        (n > 0).then(|| serde_json::from_str(&line).unwrap())
    }

    /// The next frame of type `t`, skipping others.
    async fn next_of(&mut self, t: &str) -> serde_json::Value {
        loop {
            let frame = self.next().await.expect("the bridge closed");
            if frame["t"] == t {
                return frame;
            }
        }
    }

    /// SKIN1-O: asks for the codeless linking permit and reads the answer (`link-offer` or
    /// `link-clear`), however long the permit's own task takes.
    async fn want_link(&mut self, name: &str) -> serde_json::Value {
        // The session hears `link-want` at most every 250 ms. It heard the last one before it
        // answered it, so this one comes more than that after.
        tokio::time::sleep(Duration::from_millis(300)).await;
        self.send(serde_json::json!({"t":"link-want","name":name}))
            .await;
        loop {
            let frame = self.next().await.expect("the bridge closed");
            if matches!(frame["t"].as_str(), Some("link-offer" | "link-clear")) {
                return frame;
            }
        }
    }

    /// [`MockMod::want_link`] for a mod the session does not answer: it drops the question as it
    /// reads it, so a `history` asked for right after comes before any answer.
    async fn want_link_unanswered(&mut self, name: &str) {
        self.send(serde_json::json!({"t":"link-want","name":name}))
            .await;
        self.send(serde_json::json!({"t":"open-conv","conv":"d:f-ayse"}))
            .await;
        loop {
            let frame = self.next().await.expect("the bridge closed");
            match frame["t"].as_str() {
                Some("link-offer" | "link-clear") => panic!("an answer: {frame}"),
                Some("history") => return,
                _ => {}
            }
        }
    }
}

fn statuses(overlay: &Overlay) -> Arc<Mutex<Vec<bool>>> {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&seen);
    overlay.on_status(move |OverlayStatus { connected, .. }| sink.lock().unwrap().push(connected));
    seen
}

async fn eventually(what: &str, check: impl Fn() -> bool) {
    let waited = timeout(WAIT, async {
        while !check() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
    assert!(waited.is_ok(), "{what}");
}

#[tokio::test]
async fn a_game_session_from_greeting_to_goodbye() {
    let social = FakeSocial::new(view());
    let overlay = Overlay::new(OverlayConfig::default());
    let seen = statuses(&overlay);
    let endpoint = overlay.start(social.clone(), "2.0.0-test").await.unwrap();
    assert!(overlay.active());

    let mut game = MockMod::connect(&endpoint).await;
    let welcome = game.next().await.unwrap();
    assert_eq!(welcome["t"], "welcome");
    assert_eq!(welcome["proto"], 1);
    assert_eq!(welcome["launcher"], "2.0.0-test");
    assert_eq!(welcome["me"]["name"], "Ece");
    assert_eq!(
        welcome["features"],
        serde_json::json!(["friends", "chat", "calls", "people", "people2", "people3"])
    );
    let snapshot = game.next().await.unwrap();
    assert_eq!(snapshot["t"], "snapshot");
    assert_eq!(snapshot["friends"][0]["name"], "Ayşe");
    assert_eq!(snapshot["friends"][0]["where"], "projects");
    assert_eq!(snapshot["convs"][0]["title"], "Ayşe");
    assert_eq!(snapshot["calls"][0]["answers"]["coming"], 1);
    eventually("connected is told", || overlay.connected()).await;

    // A direct message pops in game.
    overlay.on_social(SocialUpdate::Notice(SocialNotice::ChatMessage {
        conv: "d:f-ayse:me".into(),
        message: Box::new(message("i:9", "f-ayse", false, MessageState::Sent)),
        name: Some("Ayşe".into()),
        crew: None,
    }));
    let toast = game.next_of("toast").await;
    assert_eq!(toast["kind"], "message");
    assert_eq!(toast["title"], "Ayşe");
    assert_eq!(toast["body"], "metin i:9");
    assert_eq!(toast["conv"], "d:f-ayse:me");

    // A new view becomes only its differences.
    let mut changed = view();
    changed.friends[1].state = PresenceState::Launcher;
    overlay.on_social(SocialUpdate::View(Box::new(changed)));
    let friend = game.next().await.unwrap();
    assert_eq!(friend["t"], "friend");
    assert_eq!(friend["name"], "Can");
    assert_eq!(friend["where"], "launcher");

    // The panel writes: the message goes through the friends feature, the confirmation comes back.
    game.send(serde_json::json!({"t":"send","cid":"c1","conv":"d:f-ayse:me","text":"geliyorum"}))
        .await;
    eventually("the message was handed on", || {
        !social.calls().sent.is_empty()
    })
    .await;
    assert_eq!(
        social.calls().sent[0],
        ("d:f-ayse:me".to_owned(), "geliyorum".to_owned())
    );
    overlay.on_social(SocialUpdate::Chat(ChatChangeView {
        conv: "d:f-ayse:me".into(),
        upsert: vec![message("n:k1", "me", true, MessageState::Sent)],
        remove: Vec::new(),
        reset: false,
    }));
    let sent = game.next_of("sent").await;
    assert_eq!(sent, serde_json::json!({"t":"sent","cid":"c1","id":"n:k1"}));

    // Opening a conversation: its history, and it counts as read.
    game.send(serde_json::json!({"t":"open-conv","conv":"d:f-ayse:me"}))
        .await;
    let history = game.next_of("history").await;
    assert_eq!(history["conv"], "d:f-ayse:me");
    assert_eq!(history["msgs"][0]["from"], "Ayşe");
    assert_eq!(history["msgs"][1]["mine"], true);
    assert_eq!(social.calls().read, ["d:f-ayse:me"]);
    // A message arriving in the open conversation is read at once, and pops no toast there.
    overlay.on_social(SocialUpdate::Chat(ChatChangeView {
        conv: "d:f-ayse:me".into(),
        upsert: vec![message("i:10", "f-ayse", false, MessageState::Sent)],
        remove: Vec::new(),
        reset: false,
    }));
    assert_eq!(game.next_of("msg").await["id"], "i:10");
    eventually("read again", || social.calls().read.len() == 2).await;

    // Answering the call and joining a friend.
    game.send(serde_json::json!({"t":"answer","call":"k1","answer":"coming"}))
        .await;
    game.send(serde_json::json!({"t":"join","friend":"f-ayse"}))
        .await;
    eventually("the answer went", || !social.calls().answers.is_empty()).await;
    assert_eq!(
        social.calls().answers[0],
        ("k1".to_owned(), SocialAnswer::Yes)
    );
    eventually("the invite was answered by joining", || {
        social.calls().dismissed == ["inv-1"]
    })
    .await;

    // Turning the overlay off during the game ends the session.
    overlay.configure(OverlayConfig {
        enabled: false,
        ..OverlayConfig::default()
    });
    assert_eq!(
        game.next_of("bye").await,
        serde_json::json!({"t":"bye","reason":"disabled"})
    );
    assert!(game.next().await.is_none());
    assert!(!overlay.active() && !overlay.connected());
    assert_eq!(*seen.lock().unwrap(), [true, false]);
}

#[tokio::test]
async fn closing_for_the_game_says_so_and_a_reconnect_is_greeted_again() {
    let social = FakeSocial::new(view());
    let overlay = Overlay::new(OverlayConfig::default());
    let endpoint = overlay.start(social, "2.0.0-test").await.unwrap();
    let mut first = MockMod::connect(&endpoint).await;
    assert_eq!(first.next().await.unwrap()["t"], "welcome");
    assert_eq!(first.next().await.unwrap()["t"], "snapshot");

    // The mod reconnects (after a hiccup): the new connection gets everything again.
    let mut second = MockMod::connect(&endpoint).await;
    assert_eq!(first.next_of("bye").await["reason"], "replaced");
    assert_eq!(second.next().await.unwrap()["t"], "welcome");
    assert_eq!(second.next().await.unwrap()["t"], "snapshot");

    // "Oyun açılınca launcher: Kapansın".
    overlay.stop(ByeReason::GameStartClose).await;
    assert_eq!(
        second.next().await.unwrap(),
        serde_json::json!({"t":"bye","reason":"game-start-close"})
    );
    assert!(second.next().await.is_none());
    assert!(!overlay.active());
}

#[tokio::test]
async fn sends_that_cannot_go_are_told_at_once() {
    let mut offline = view();
    offline.connection = pl_social::Connection::Reconnecting;
    let social = FakeSocial::new(offline);
    let overlay = Overlay::new(OverlayConfig::default());
    let endpoint = overlay.start(social.clone(), "t").await.unwrap();
    let mut game = MockMod::connect(&endpoint).await;
    game.next_of("snapshot").await;
    game.send(serde_json::json!({"t":"send","cid":"a","conv":"d:f-ayse:me","text":"selam"}))
        .await;
    assert_eq!(
        game.next_of("send-failed").await,
        serde_json::json!({"t":"send-failed","cid":"a","reason":"offline"})
    );
    assert!(social.calls().sent.is_empty());

    // Back online: a refusal of the friends feature says why; a burst stops at the fifth.
    overlay.on_social(SocialUpdate::View(Box::new(view())));
    social.calls().refuse = Some(SocialError::ChatMuted { until: None });
    game.send(serde_json::json!({"t":"send","cid":"b","conv":"d:f-ayse:me","text":"selam"}))
        .await;
    assert_eq!(game.next_of("send-failed").await["reason"], "muted");
    for n in 0..5 {
        game.send(serde_json::json!({"t":"send","cid":format!("c{n}"),"conv":"d:f-ayse:me","text":"selam"}))
            .await;
    }
    assert_eq!(
        game.next_of("send-failed").await,
        serde_json::json!({"t":"send-failed","cid":"c4","reason":"rate"})
    );
    assert_eq!(social.calls().sent.len(), 4);

    // A message the service refused: the panel hears why, the launcher drops it.
    overlay.on_social(SocialUpdate::Chat(ChatChangeView {
        conv: "d:f-ayse:me".into(),
        upsert: vec![{
            let mut failed = message("n:k1", "me", true, MessageState::Failed);
            failed.failure = Some(pl_social::SendFailure::Phone);
            failed
        }],
        remove: Vec::new(),
        reset: false,
    }));
    assert_eq!(
        game.next_of("send-failed").await,
        serde_json::json!({"t":"send-failed","cid":"c0","reason":"phone"})
    );
    eventually("dropped from the history", || {
        social.calls().discarded == ["n:k1"]
    })
    .await;
    overlay.stop(ByeReason::LauncherExit).await;
}

#[tokio::test]
async fn connect_switches_the_game_only_where_and_when_it_may() {
    use crate::ConnectOutcome;

    let unavailable = |reason: &str| ConnectOutcome::Unavailable {
        reason: reason.to_owned(),
    };
    let social = FakeSocial::new(view());
    let overlay = Overlay::new(OverlayConfig::default());
    // No game, no overlay.
    assert_eq!(
        overlay.connect_in_game("play.projects.gg").await,
        unavailable("no-overlay")
    );
    let endpoint = overlay.start(social, "t").await.unwrap();

    // An older mod (no `connect` in its hello) cannot.
    let mut old = MockMod::connect(&endpoint).await;
    old.next_of("snapshot").await;
    assert_eq!(
        overlay.connect_in_game("play.projects.gg").await,
        unavailable("unsupported")
    );

    // A mod that can: the game joins Projects once it says so.
    let mut game = MockMod::connect_with(&endpoint, &["connect"]).await;
    game.next_of("snapshot").await;
    let asking = {
        let overlay = overlay.clone();
        tokio::spawn(async move { overlay.connect_in_game("play.projects.gg").await })
    };
    let connect = game.next_of("connect").await;
    assert_eq!(connect["host"], "play.projects.gg");
    assert_eq!(connect["port"], 25565);
    // Another one meanwhile waits its turn: busy.
    assert_eq!(
        overlay.connect_in_game("play.projects.gg").await,
        unavailable("busy")
    );
    game.send(serde_json::json!({"t":"connect-result","id":connect["id"],"ok":true}))
        .await;
    assert_eq!(asking.await.unwrap(), ConnectOutcome::Done);

    // A call from one of our games goes on to the sub-server it waits on, while Studio lists it.
    overlay.set_sub_servers(vec![pl_content::SubServer {
        id: "hg".into(),
        name: "MultiGames".into(),
        command: "/hg".into(),
        testers_only: false,
    }]);
    for (sub, command) in [
        (Some("hg"), Some("/hg")),
        (Some("gone"), None),
        (None, None),
    ] {
        let asking = {
            let overlay = overlay.clone();
            tokio::spawn(async move {
                overlay
                    .connect_in_game_at(None, "play.projects.gg", sub.map(str::to_owned))
                    .await
            })
        };
        let connect = game.next_of("connect").await;
        assert_eq!(
            connect["route"]["command"].as_str(),
            command,
            "sub-server {sub:?}"
        );
        game.send(serde_json::json!({"t":"connect-result","id":connect["id"],"ok":true}))
            .await;
        assert_eq!(asking.await.unwrap(), ConnectOutcome::Done);
    }

    // A friend's shared server is a target; one nobody shares is not, and nothing is sent.
    let asking = {
        let overlay = overlay.clone();
        tokio::spawn(async move { overlay.connect_in_game("mc.example.net").await })
    };
    let connect = game.next_of("connect").await;
    assert_eq!(connect["host"], "mc.example.net");
    game.send(
        serde_json::json!({"t":"connect-result","id":connect["id"],"ok":false,"reason":"busy"}),
    )
    .await;
    assert_eq!(asking.await.unwrap(), unavailable("busy"));
    assert_eq!(
        overlay.connect_in_game("evil.example.org:25565").await,
        unavailable("not-allowed")
    );

    // No answer in time: unavailable, and the next one may go.
    let started = std::time::Instant::now();
    assert_eq!(
        overlay.connect_in_game("play.projects.gg").await,
        unavailable("timeout")
    );
    assert!(started.elapsed() >= crate::CONNECT_WAIT);
    game.next_of("connect").await;
    let asking = {
        let overlay = overlay.clone();
        tokio::spawn(async move { overlay.connect_in_game("play.projects.gg").await })
    };
    let connect = game.next_of("connect").await;
    // The game closes before it answers.
    drop(game);
    let _ = connect;
    assert_eq!(asking.await.unwrap(), unavailable("no-overlay"));
    overlay.stop(ByeReason::LauncherExit).await;
}

#[tokio::test]
async fn two_games_keep_their_own_sessions_and_hear_everything() {
    // PLAY-AGAIN: a second game starts while the first runs; neither loses its overlay.
    let social = FakeSocial::new(view());
    let overlay = Overlay::new(OverlayConfig::default());
    let seen = statuses(&overlay);
    let first = overlay.start(social.clone(), "t").await.unwrap();
    let mut one = MockMod::connect_with(&first, &["lang"]).await;
    assert_eq!(one.next_of("welcome").await["lang"], "tr");
    one.next_of("snapshot").await;
    let second = overlay.start(social.clone(), "t").await.unwrap();
    assert_ne!(first.port(), second.port());
    let mut two = MockMod::connect_with(&second, &["lang"]).await;
    two.next_of("snapshot").await;
    eventually("both connected", || overlay.connected()).await;

    // A message pops in both games (each decides for itself).
    overlay.on_social(SocialUpdate::Notice(SocialNotice::ChatMessage {
        conv: "d:f-ayse:me".into(),
        message: Box::new(message("i:9", "f-ayse", false, MessageState::Sent)),
        name: Some("Ayşe".into()),
        crew: None,
    }));
    assert_eq!(one.next_of("toast").await["title"], "Ayşe");
    assert_eq!(two.next_of("toast").await["title"], "Ayşe");

    // The language picked in one game reaches the other at once (a new greeting in it).
    one.send(serde_json::json!({"t":"lang","lang":"en"})).await;
    assert_eq!(one.next_of("welcome").await["lang"], "en");
    assert_eq!(two.next_of("welcome").await["lang"], "en");
    assert_eq!(overlay.language(), pl_lang::Lang::En);

    // The first game ends: the second keeps its session, and the page still hears a mod.
    overlay
        .stop_for(first.port(), ByeReason::LauncherExit)
        .await;
    assert_eq!(one.next_of("bye").await["reason"], "launcher-exit");
    assert!(overlay.active() && overlay.connected());
    overlay.on_social(SocialUpdate::Notice(SocialNotice::ChatMessage {
        conv: "d:f-ayse:me".into(),
        message: Box::new(message("i:10", "f-ayse", false, MessageState::Sent)),
        name: Some("Ayşe".into()),
        crew: None,
    }));
    assert_eq!(two.next_of("toast").await["body"], "metin i:10");
    // A late stop for the first game's bridge leaves the second game's session alone.
    overlay
        .stop_for(first.port(), ByeReason::LauncherExit)
        .await;
    assert!(overlay.active());
    overlay
        .stop_for(second.port(), ByeReason::LauncherExit)
        .await;
    assert!(!overlay.active() && !overlay.connected());
    assert_eq!(*seen.lock().unwrap(), [true, false]);
    // Stopping again is harmless.
    overlay.stop(ByeReason::LauncherExit).await;
}

#[tokio::test]
async fn world_sharing_follows_one_game_and_moves_when_the_launcher_says() {
    use crate::protocol::{ToGame, WorldMark};
    use crate::{HostSignal, WorldsShown};

    let social = FakeSocial::new(view());
    let overlay = Overlay::new(OverlayConfig::default());
    let heard = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&heard);
    overlay.on_host(move |signal| sink.lock().unwrap().push(signal));
    overlay.set_worlds(WorldsShown {
        marks: [("f-mert".to_owned(), WorldMark { guests: 1, max: 7 })].into(),
        may_host: true,
    });
    let first = overlay.start(social.clone(), "t").await.unwrap();
    let mut one = MockMod::connect_with(&first, &["connect", "host"]).await;
    let snapshot = one.next_of("snapshot").await;
    let marked = |snapshot: &serde_json::Value| {
        snapshot["friends"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["id"] == "f-mert" && !f["world"].is_null())
    };
    assert!(marked(&snapshot), "the first game shows world sharing");
    assert_eq!(overlay.host_port(), Some(first.port()));

    // A second game: no world sharing in it, its hello and frames go nowhere.
    let second = overlay.start(social.clone(), "t").await.unwrap();
    let mut two = MockMod::connect_with(&second, &["connect", "host"]).await;
    assert!(!lists(&two.next_of("welcome").await, "host"));
    let snapshot = two.next_of("snapshot").await;
    assert!(!marked(&snapshot), "the second game shows none");
    two.send(serde_json::json!({"t":"host-world","open":true,"folder":"B","mode":"survival"}))
        .await;
    eventually("the first game's hello reached world sharing", || {
        heard
            .lock()
            .unwrap()
            .contains(&HostSignal::Connected { hosts: true })
    })
    .await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(
        heard.lock().unwrap().len(),
        1,
        "only the first game's hello: {:?}",
        heard.lock().unwrap()
    );
    // Its frames go to the first game alone.
    overlay.host_send(vec![ToGame::HostPublish {
        id: "p1".into(),
        mode: "survival".into(),
        commands: false,
        max: 7,
        binding: "sW9hzU3c".into(),
    }]);
    assert_eq!(one.next_of("host-publish").await["id"], "p1");

    // The first game ends; its going still reaches world sharing. The launcher hands world
    // sharing to the second game: it hears the second mod's hello again and shows the marks.
    overlay
        .stop_for(first.port(), ByeReason::LauncherExit)
        .await;
    drop(one);
    eventually("the first game's going", || {
        heard.lock().unwrap().contains(&HostSignal::Gone)
    })
    .await;
    heard.lock().unwrap().clear();
    overlay.set_host(Some(second.port()));
    assert_eq!(
        *heard.lock().unwrap(),
        [HostSignal::Connected { hosts: true }]
    );
    // Its features now name `host`: it is greeted again, Mert's world marked.
    assert!(lists(&two.next_of("welcome").await, "host"));
    assert!(marked(&two.next_of("snapshot").await));
    overlay.host_send(vec![ToGame::HostPublish {
        id: "p2".into(),
        mode: "survival".into(),
        commands: false,
        max: 7,
        binding: "sW9hzU3c".into(),
    }]);
    assert_eq!(two.next_of("host-publish").await["id"], "p2");
    // Naming it again changes nothing.
    overlay.set_host(Some(second.port()));
    assert_eq!(heard.lock().unwrap().len(), 1);
    overlay.stop(ByeReason::LauncherExit).await;
}

fn now_ms() -> i64 {
    i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis(),
    )
    .unwrap()
}

#[tokio::test]
async fn chat2_from_the_panel_and_to_it() {
    let social = FakeSocial::new(chat2_view());
    let overlay = Overlay::new(OverlayConfig::default());
    let endpoint = overlay.start(social.clone(), "t").await.unwrap();
    let mut game = MockMod::connect_with(&endpoint, &["connect", "chat2"]).await;
    let welcome = game.next_of("welcome").await;
    assert_eq!(
        welcome["features"],
        serde_json::json!([
            "friends",
            "chat",
            "calls",
            "replies",
            "reactions",
            "stickers",
            "typing",
            "reads",
            "links",
            "people",
            "people2",
            "people3"
        ])
    );
    let snapshot = game.next_of("snapshot").await;
    assert_eq!(snapshot["convs"][0]["seen"], 5);

    // "Yazıyor…" reaches the game only while the panel is open.
    let typing = || {
        SocialUpdate::Typing(pl_social::ChatTypingView {
            conv: "d:f-ayse:me".into(),
            by: "f-ayse".into(),
        })
    };
    overlay.on_social(typing());
    game.send(serde_json::json!({"t":"open-conv","conv":"d:f-ayse:me"}))
        .await;
    let history = game.next_of("history").await;
    assert_eq!(
        history["msgs"][2]["links"][0]["url"],
        "https://youtu.be/dQw4w9WgXcQ"
    );
    assert_eq!(history["msgs"][2]["sid"], 3);
    // Opening it asks for the card of the link on screen, once.
    eventually("the card was asked for", || {
        social.calls().unfurls == [("d:f-ayse:me".to_owned(), "i:3".to_owned())]
    })
    .await;
    overlay.on_social(typing());
    let frame = game.next_of("typing").await;
    assert_eq!(
        frame,
        serde_json::json!({"t":"typing","conv":"d:f-ayse:me","by":"f-ayse","name":"Ayşe"})
    );
    // The player writes: passed on, a burst only once.
    game.send(serde_json::json!({"t":"typing","conv":"d:f-ayse:me"}))
        .await;
    game.send(serde_json::json!({"t":"typing","conv":"d:f-ayse:me"}))
        .await;
    eventually("typing passed on", || !social.calls().typing.is_empty()).await;

    // A sticker as a reply, and a reply in words.
    game.send(serde_json::json!({
        "t":"send","cid":"s1","conv":"d:f-ayse:me","sticker":"pl1/gg","reply":3
    }))
    .await;
    game.send(serde_json::json!({
        "t":"send","cid":"r1","conv":"d:f-ayse:me","text":"tamam","reply":3
    }))
    .await;
    eventually("both went", || {
        social.calls().stickers.len() == 1 && social.calls().replies.len() == 1
    })
    .await;
    assert_eq!(
        social.calls().stickers[0],
        ("d:f-ayse:me".to_owned(), "pl1/gg".to_owned(), Some(3))
    );
    assert_eq!(
        social.calls().replies[0],
        ("d:f-ayse:me".to_owned(), "tamam".to_owned(), 3)
    );
    assert_eq!(social.calls().typing.len(), 1);
    // A made-up sticker never reaches the friends feature.
    game.send(serde_json::json!({"t":"send","cid":"s2","conv":"d:f-ayse:me","sticker":"../x"}))
        .await;
    assert_eq!(
        game.next_of("send-failed").await,
        serde_json::json!({"t":"send-failed","cid":"s2","reason":"feature-off"})
    );

    // A reaction goes; a refused one comes back to the panel.
    game.send(serde_json::json!({"t":"react","conv":"d:f-ayse:me","sid":1,"e":"👍","on":true}))
        .await;
    eventually("the reaction went", || social.calls().reacts.len() == 1).await;
    social.calls().refuse_reaction = Some(SocialError::Refused {
        status: 409,
        code: pl_social::ErrorCode::ChatReactionsFull,
        message: String::new(),
        detail: Some("mine".into()),
    });
    game.send(serde_json::json!({"t":"react","conv":"d:f-ayse:me","sid":1,"e":"😂","on":true}))
        .await;
    assert_eq!(
        game.next_of("react-failed").await,
        serde_json::json!({
            "t":"react-failed","conv":"d:f-ayse:me","sid":1,"e":"😂","reason":"full"
        })
    );

    // The panel closes: no more "yazıyor…".
    game.send(serde_json::json!({"t":"panel","open":false}))
        .await;
    // The panel's frame and the launcher's next update race. The session reads the game's frames
    // in order and passes the player's typing on (at most once a second, the last a moment ago):
    // once the service hears this one, the panel's frame has landed.
    tokio::time::sleep(Duration::from_millis(1_100)).await;
    game.send(serde_json::json!({"t":"typing","conv":"d:f-ayse:me"}))
        .await;
    eventually("the panel's frame landed", || {
        social.calls().typing.len() == 2
    })
    .await;
    overlay.on_social(typing());
    overlay.on_social(SocialUpdate::Notice(SocialNotice::ChatMessage {
        conv: "d:f-ayse:me".into(),
        message: Box::new({
            let mut sticker = message("i:20", "f-ayse", false, MessageState::Sent);
            sticker.text = String::new();
            sticker.sticker = Some("pl1/hi".into());
            sticker
        }),
        name: Some("Ayşe".into()),
        crew: None,
    }));
    let toast = game.next().await.unwrap();
    assert_eq!(toast["t"], "toast", "no typing frame came before it");
    assert_eq!(toast["body"], "Çıkartma · Selam");
    assert_eq!(toast["sticker"], "pl1/hi");
    overlay.stop(ByeReason::LauncherExit).await;
}

#[tokio::test]
async fn an_older_mod_hears_none_of_chat2s_frames() {
    let social = FakeSocial::new(chat2_view());
    let overlay = Overlay::new(OverlayConfig::default());
    let endpoint = overlay.start(social.clone(), "t").await.unwrap();
    let mut game = MockMod::connect_with(&endpoint, &["connect"]).await;
    game.next_of("snapshot").await;
    game.send(serde_json::json!({"t":"open-conv","conv":"d:f-ayse:me"}))
        .await;
    game.next_of("history").await;
    overlay.on_social(SocialUpdate::Typing(pl_social::ChatTypingView {
        conv: "d:f-ayse:me".into(),
        by: "f-ayse".into(),
    }));
    // A sticker message reads as words; no card is asked for a mod that cannot show it.
    overlay.on_social(SocialUpdate::Chat(ChatChangeView {
        conv: "d:f-ayse:me".into(),
        upsert: vec![{
            let mut sticker = message("i:21", "f-ayse", false, MessageState::Sent);
            sticker.text = String::new();
            sticker.sticker = Some("pl1/gg".into());
            sticker
        }],
        remove: Vec::new(),
        reset: false,
    }));
    let msg = game.next().await.unwrap();
    assert_eq!(msg["t"], "msg", "no typing frame came before it");
    assert_eq!(msg["text"], "[Çıkartma: GG]");
    assert!(social.calls().unfurls.is_empty());
    overlay.stop(ByeReason::LauncherExit).await;
}

#[tokio::test]
async fn crew_tags_reach_a_mod_that_draws_them_and_follow_their_wearers() {
    use crate::feed::tests::team6_view;

    let social = FakeSocial::new(team6_view());
    let overlay = Overlay::new(OverlayConfig::default());
    let endpoint = overlay.start(social.clone(), "t").await.unwrap();

    // An older mod: the rows carry `badge` (it skips the field), no card and no line comes.
    let mut old = MockMod::connect_with(&endpoint, &["connect", "chat2"]).await;
    old.next_of("welcome").await;
    let snapshot = old.next().await.unwrap();
    assert_eq!(snapshot["t"], "snapshot", "no cards before it");
    drop(old);

    let mut game = MockMod::connect_with(&endpoint, &["connect", "chat2", "tags"]).await;
    let welcome = game.next_of("welcome").await;
    assert!(
        welcome["features"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f == "tags")
    );
    let cards = game.next().await.unwrap();
    assert_eq!(
        (cards["t"].clone(), cards["all"].clone()),
        ("badges".into(), true.into())
    );
    assert_eq!(cards["cards"]["t9"]["tag"], "GK");
    assert_eq!(cards["cards"]["t9"]["since"], "2026-09");
    assert_eq!(cards["cards"]["t1"]["mine"], true);
    let snapshot = game.next().await.unwrap();
    assert_eq!(snapshot["t"], "snapshot");
    let ayse = snapshot["friends"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["id"] == "f-ayse")
        .unwrap()
        .clone();
    assert_eq!(ayse["badge"], "t9");
    let first = game.next_of("note").await;
    assert_eq!(
        (first["name"].clone(), first["mine"].clone()),
        ("Ece".into(), true.into())
    );
    let second = game.next_of("note").await;
    assert_eq!(
        (
            second["conv"].clone(),
            second["kind"].clone(),
            second["name"].clone()
        ),
        ("c:t1".into(), "joined".into(), "Deniz".into())
    );

    // The panel shows the crew's chat: Ayşe's message names her tag.
    game.send(serde_json::json!({"t":"open-conv","conv":"c:t1"}))
        .await;
    let history = game.next_of("history").await;
    assert_eq!(history["msgs"][0]["badge"], "t9");
    assert!(
        history["msgs"][1].get("badge").is_none(),
        "the player's own"
    );

    // Ayşe takes her tag off: her card goes, her row loses it, and the conversation on screen
    // comes again without it.
    let mut off = team6_view();
    off.friends[0].badge = None;
    *social.view.lock().unwrap() = off.clone();
    overlay.on_social(SocialUpdate::View(Box::new(off)));
    let gone = game.next_of("badges").await;
    assert_eq!(gone["all"], false);
    assert!(gone["cards"]["t9"].is_null());
    let row = game.next_of("friend").await;
    assert!(row["id"] == "f-ayse" && row.get("badge").is_none());
    let again = game.next_of("history").await;
    assert_eq!(again["conv"], "c:t1");
    assert!(again["msgs"][0].get("badge").is_none());
    overlay.stop(ByeReason::LauncherExit).await;
}

#[tokio::test]
async fn world_sharing_hears_a_hosting_mod_and_only_it_gets_host_frames() {
    use crate::protocol::{FromGame, ToGame, WorldMark};
    use crate::{ConnectOutcome, HostSignal, WorldsShown};

    let social = FakeSocial::new(view());
    let overlay = Overlay::new(OverlayConfig::default());
    let heard = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&heard);
    overlay.on_host(move |signal| sink.lock().unwrap().push(signal));
    // Set before the game: kept for the session that starts later. Mert invited the player.
    overlay.set_worlds(WorldsShown {
        marks: [("f-mert".to_owned(), WorldMark { guests: 1, max: 7 })].into(),
        may_host: true,
    });
    let endpoint = overlay.start(social.clone(), "t").await.unwrap();

    // An older mod: its host frames go nowhere and a world connect is not for it.
    let mut old = MockMod::connect_with(&endpoint, &["connect"]).await;
    old.next_of("snapshot").await;
    old.send(serde_json::json!({"t":"host-world","open":true,"folder":"W","mode":"survival"}))
        .await;
    assert_eq!(
        overlay
            .connect_world_in_game(50123, "Arkadaş dünyası: Mert".into())
            .await,
        ConnectOutcome::Unavailable {
            reason: "unsupported".into()
        }
    );
    eventually("the older mod's hello reached world sharing", || {
        heard
            .lock()
            .unwrap()
            .contains(&HostSignal::Connected { hosts: false })
    })
    .await;

    // A mod that hosts: `host` in its welcome, Mert's row marked and joinable.
    let mut game = MockMod::connect_with(&endpoint, &["connect", "host"]).await;
    let welcome = game.next_of("welcome").await;
    assert!(
        welcome["features"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f == "host")
    );
    let snapshot = game.next_of("snapshot").await;
    let mert = snapshot["friends"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["id"] == "f-mert")
        .unwrap()
        .clone();
    assert_eq!(mert["world"], serde_json::json!({"guests": 1, "max": 7}));
    assert_eq!(mert["joinable"], true);
    eventually("the hosting mod's hello reached world sharing", || {
        heard
            .lock()
            .unwrap()
            .contains(&HostSignal::Connected { hosts: true })
    })
    .await;
    assert!(
        !heard
            .lock()
            .unwrap()
            .iter()
            .any(|s| matches!(s, HostSignal::Frame(_))),
        "the older mod's frame went nowhere"
    );

    // Its world reaches world sharing; world sharing's frames reach it.
    game.send(
        serde_json::json!({"t":"host-world","open":true,"folder":"Yeni Dünya","mode":"creative","lan":false}),
    )
    .await;
    eventually("the world reached world sharing", || {
        heard.lock().unwrap().iter().any(|s| {
            matches!(s, HostSignal::Frame(FromGame::HostWorld { open: true, folder, .. })
                if folder == "Yeni Dünya")
        })
    })
    .await;
    overlay.host_send(vec![ToGame::HostPublish {
        id: "p1".into(),
        mode: "creative".into(),
        commands: false,
        max: 7,
        binding: "sW9hzU3c".into(),
    }]);
    let publish = game.next_of("host-publish").await;
    assert_eq!(
        (publish["id"].clone(), publish["max"].clone()),
        ("p1".into(), 7.into())
    );

    // "Katıl" in game on Mert's world goes to world sharing, not to the friends feature.
    game.send(serde_json::json!({"t":"join","friend":"f-mert"}))
        .await;
    eventually("the in-game join reached world sharing", || {
        heard.lock().unwrap().contains(&HostSignal::Join {
            friend: "f-mert".into(),
        })
    })
    .await;
    assert!(social.calls().dismissed.is_empty());

    // Into Mert's world in game: 127.0.0.1 and the label, nothing else.
    let asking = {
        let overlay = overlay.clone();
        tokio::spawn(async move {
            overlay
                .connect_world_in_game(50123, "Arkadaş dünyası: Mert".into())
                .await
        })
    };
    let connect = game.next_of("connect").await;
    assert_eq!(connect["host"], "127.0.0.1");
    assert_eq!(connect["port"], 50123);
    assert_eq!(connect["label"], "Arkadaş dünyası: Mert");
    game.send(serde_json::json!({"t":"connect-result","id":connect["id"],"ok":true}))
        .await;
    assert_eq!(asking.await.unwrap(), ConnectOutcome::Done);

    // The game goes: world sharing hears it.
    drop(game);
    eventually("world sharing heard the mod go", || {
        heard.lock().unwrap().contains(&HostSignal::Gone)
    })
    .await;
    overlay.stop(ByeReason::LauncherExit).await;
}

fn lists(welcome: &serde_json::Value, feature: &str) -> bool {
    welcome["features"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f == feature)
}

#[tokio::test]
async fn codeless_linking_vouches_only_for_the_games_own_account() {
    let social = FakeSocial::new(view());
    social.calls().codeless = true;
    let overlay = Overlay::new(OverlayConfig::default());
    let endpoint = overlay
        .start_with_game(social.clone(), "t", "Ahmet")
        .await
        .unwrap();

    // An older mod asks nothing and hears nothing of it.
    let mut old = MockMod::connect_with(&endpoint, &["connect", "chat2"]).await;
    assert!(lists(&old.next_of("welcome").await, "link"));
    old.want_link_unanswered("Ahmet").await;
    drop(old);

    let mut game = MockMod::connect_with(&endpoint, &["connect", "chat2", "link"]).await;
    assert!(lists(&game.next_of("welcome").await, "link"));
    // Another account than the one the game plays as: no permit, the service is not asked.
    let other = game.want_link("Mehmet").await;
    assert_eq!(other["t"], "link-clear");
    assert!(social.calls().permits.is_empty());
    // The game's own account (whatever its case): the permit, for the launcher's spelling.
    let offer = game.want_link("ahmet").await;
    assert_eq!(offer["t"], "link-offer");
    assert_eq!(offer["nonce"], NONCE);
    assert_eq!(offer["name"], "Ahmet");
    assert!(offer["expiresAt"].as_i64().unwrap() > now_ms() / 1000 + 1_700);
    // Asked again (`/discord eşle` later): the same permit, the service is not asked again.
    let again = game.want_link("Ahmet").await;
    assert_eq!(again["nonce"], NONCE);
    assert_eq!(social.calls().permits, ["Ahmet"]);

    // Another friends account signs in: the permit is worthless, the mod forgets it.
    let mut other_account = view();
    let me = other_account.me.as_mut().unwrap();
    me.id = "me-2".into();
    me.name = "Deniz".into();
    *social.view.lock().unwrap() = other_account.clone();
    overlay.on_social(SocialUpdate::View(Box::new(other_account)));
    game.next_of("link-clear").await;

    // The game ends: the permit it opened stops working.
    overlay.stop(ByeReason::LauncherExit).await;
    eventually("the permit was closed", || social.calls().closed == 1).await;
}

#[tokio::test]
async fn without_codeless_linking_the_mod_hears_there_is_no_permit() {
    // Studio has it off (or the player is not signed in to friends): not in the welcome, and a
    // server's question gets "none" at once.
    let social = FakeSocial::new(view());
    let overlay = Overlay::new(OverlayConfig::default());
    let endpoint = overlay
        .start_with_game(social.clone(), "t", "Ahmet")
        .await
        .unwrap();
    let mut game = MockMod::connect_with(&endpoint, &["link"]).await;
    assert!(!lists(&game.next_of("welcome").await, "link"));
    assert_eq!(game.want_link("Ahmet").await["t"], "link-clear");

    // Switched on: the welcome comes again with it.
    social.calls().codeless = true;
    overlay.on_social(SocialUpdate::View(Box::new(view())));
    assert!(lists(&game.next_of("welcome").await, "link"));

    // The service refuses (linked, said "Hayır" lately, paused): none either.
    social.calls().refuse_permit = true;
    assert_eq!(game.want_link("Ahmet").await["t"], "link-clear");
    assert_eq!(social.calls().permits, ["Ahmet"]);
    overlay.stop(ByeReason::LauncherExit).await;
    // A refused permit was asked for, so the session closes what it may have opened.
    eventually("closed after the game", || social.calls().closed == 1).await;

    // A game this launcher did not name an account for vouches for nobody.
    let social = FakeSocial::new(view());
    social.calls().codeless = true;
    let endpoint = overlay.start(social.clone(), "t").await.unwrap();
    let mut game = MockMod::connect_with(&endpoint, &["link"]).await;
    assert!(!lists(&game.next_of("welcome").await, "link"));
    assert_eq!(game.want_link("Ahmet").await["t"], "link-clear");
    assert!(social.calls().permits.is_empty());
    overlay.stop(ByeReason::LauncherExit).await;
    assert_eq!(social.calls().closed, 0);
}

/// A friend's row in a snapshot.
fn friend_row(snapshot: &serde_json::Value, id: &str) -> serde_json::Value {
    snapshot["friends"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["id"] == id)
        .unwrap()
        .clone()
}

#[tokio::test]
async fn the_friend_menu_invites_and_opens_discord_and_says_how_it_went() {
    use serde_json::json;

    let mut start = view();
    // Ayşe's Discord profile is known; the player is on Projects ("Birlikte oyna" can go).
    start.friends[0].discord_url = "https://discord.com/users/f-ayse".into();
    start.activity = pl_social::ActivityView::Playing {
        host: Some("play.projects.gg".into()),
    };
    let social = FakeSocial::new(start);
    let overlay = Overlay::new(OverlayConfig::default());
    let opened = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&opened);
    overlay.on_discord(move |id, url| sink.lock().unwrap().push((id, url)));
    let endpoint = overlay.start(social.clone(), "t").await.unwrap();

    // An older mod: the rows carry the new fields (it skips them); a press of its is carried out,
    // never answered.
    let mut old = MockMod::connect_with(&endpoint, &["connect", "chat2"]).await;
    let welcome = old.next_of("welcome").await;
    assert!(lists(&welcome, "people") && lists(&welcome, "invite"));
    let snapshot = old.next_of("snapshot").await;
    let ayse = friend_row(&snapshot, "f-ayse");
    assert_eq!(ayse["dm"], "d:me:f-ayse");
    assert_eq!(ayse["discord"], true);
    assert!(friend_row(&snapshot, "f-can").get("discord").is_none());
    old.send(json!({"t":"invite","friend":"f-ayse"})).await;
    eventually("the older mod's invite went", || {
        social.calls().invites.len() == 1
    })
    .await;
    old.send(json!({"t":"open-conv","conv":"d:me:f-ayse"}))
        .await;
    assert_eq!(old.next().await.unwrap()["t"], "history", "no answer first");
    drop(old);

    let mut game = MockMod::connect_with(&endpoint, &["connect", "chat2", "people"]).await;
    game.next_of("snapshot").await;
    // Delivered to Ayşe, waiting for Can (offline).
    game.send(json!({"t":"invite","friend":"f-ayse"})).await;
    assert_eq!(
        game.next_of("friend-result").await,
        json!({"t":"friend-result","friend":"f-ayse","action":"invite","ok":true})
    );
    game.send(json!({"t":"invite","friend":"f-can"})).await;
    assert_eq!(game.next_of("friend-result").await["queued"], true);
    // The service says it is too soon.
    social.calls().refuse_people = Some(SocialError::RateLimited {
        retry_after: None,
        item: None,
    });
    game.send(json!({"t":"invite","friend":"f-mert"})).await;
    let wait = game.next_of("friend-result").await;
    assert_eq!(
        (wait["ok"].clone(), wait["reason"].clone()),
        (false.into(), "wait".into())
    );
    // Someone not on the friend list: refused at once, the service never asked.
    game.send(json!({"t":"block","friend":"x-bad"})).await;
    assert_eq!(game.next_of("friend-result").await["reason"], "failed");
    assert!(social.calls().blocks.is_empty());
    // Ayşe's profile opens through the launcher, once for a double press; Can has none.
    game.send(json!({"t":"discord","friend":"f-ayse"})).await;
    game.send(json!({"t":"discord","friend":"f-ayse"})).await;
    game.send(json!({"t":"discord","friend":"f-can"})).await;
    let none = game.next_of("friend-result").await;
    assert_eq!(
        (
            none["friend"].clone(),
            none["action"].clone(),
            none["reason"].clone()
        ),
        ("f-can".into(), "discord".into(), "failed".into())
    );
    assert_eq!(
        *opened.lock().unwrap(),
        [(
            "f-ayse".to_owned(),
            "https://discord.com/users/f-ayse".to_owned()
        )]
    );
    assert_eq!(
        social.calls().invites,
        ["f-ayse", "f-ayse", "f-can", "f-mert"]
    );
    overlay.stop(ByeReason::LauncherExit).await;
}

#[tokio::test]
async fn the_friend_menu_unfriends_blocks_reports_and_holds_back_a_flood() {
    use serde_json::json;

    let social = FakeSocial::new(view());
    let overlay = Overlay::new(OverlayConfig::default());
    let endpoint = overlay.start(social.clone(), "t").await.unwrap();
    let mut game = MockMod::connect_with(&endpoint, &["people"]).await;
    let welcome = game.next_of("welcome").await;
    assert!(lists(&welcome, "people"));
    assert!(
        !lists(&welcome, "invite"),
        "in the launcher: no Birlikte oyna"
    );
    game.next_of("snapshot").await;

    game.send(json!({"t":"unfriend","friend":"f-mert"})).await;
    assert_eq!(
        game.next_of("friend-result").await,
        json!({"t":"friend-result","friend":"f-mert","action":"unfriend","ok":true})
    );
    game.send(json!({"t":"report","friend":"f-zey","reason":"harassment","note":"  sürekli\n küfür ","block":true}))
        .await;
    assert_eq!(game.next_of("friend-result").await["action"], "report");
    assert_eq!(
        social.calls().reports,
        [(
            "f-zey".to_owned(),
            pl_social::ReportReason::Harassment,
            Some("sürekli küfür".to_owned()),
            true
        )]
    );
    // A message's reason is not a player's.
    game.send(json!({"t":"report","friend":"f-zey","reason":"inappropriate"}))
        .await;
    assert_eq!(game.next_of("friend-result").await["reason"], "failed");
    // The friends service is away: the block does not go.
    social.calls().refuse_people = Some(SocialError::Unavailable { retry_after: None });
    game.send(json!({"t":"block","friend":"f-can"})).await;
    let away = game.next_of("friend-result").await;
    assert_eq!(
        (
            away["action"].clone(),
            away["ok"].clone(),
            away["reason"].clone()
        ),
        ("block".into(), false.into(), "offline".into())
    );
    // "Birlikte oyna" cannot go now: refused without asking the service.
    game.send(json!({"t":"invite","friend":"f-ayse"})).await;
    assert_eq!(game.next_of("friend-result").await["reason"], "failed");
    assert!(social.calls().invites.is_empty());
    // Four went through the gate so far; two more go, the next is held back.
    game.send(json!({"t":"block","friend":"f-ayse"})).await;
    assert_eq!(game.next_of("friend-result").await["ok"], true);
    game.send(json!({"t":"block","friend":"f-zey"})).await;
    assert_eq!(game.next_of("friend-result").await["ok"], true);
    game.send(json!({"t":"block","friend":"f-can"})).await;
    assert_eq!(game.next_of("friend-result").await["reason"], "rate");
    assert_eq!(social.calls().blocks, ["f-can", "f-ayse", "f-zey"]);
    assert_eq!(social.calls().removed, ["f-mert"]);
    overlay.stop(ByeReason::LauncherExit).await;
}

/// OVL-UX2: the player's categories (Can in "Okul"), Mert invited to the crew already, crewmates
/// allowed to ask each other, and Cem (a crewmate, not a friend) asking the player.
fn people2_view() -> SocialView {
    let mut v = view();
    v.groups = Some(pl_social::FriendGroupsView {
        version: 3,
        groups: vec![
            pl_social::FriendGroup {
                id: "g1".into(),
                name: "Okul".into(),
            },
            pl_social::FriendGroup {
                id: "g2".into(),
                name: "PvP".into(),
            },
        ],
        members: vec![pl_social::GroupMember {
            friend: "f-can".into(),
            group: "g1".into(),
        }],
    });
    v.crews[0].invited = vec!["f-mert".into()];
    v.team_features.push("crewFriendRequests".into());
    v.incoming = vec![pl_social::RequestView {
        id: "u-cem".into(),
        name: "Cem".into(),
        username: "cem".into(),
        avatar: "discord".into(),
        avatar_url: None,
        marks: Vec::new(),
        discord_id: Some("u-cem".into()),
        sent_at: 1,
    }];
    v
}

#[tokio::test]
async fn favourites_online_notices_and_categories_from_the_game() {
    use serde_json::json;

    let social = FakeSocial::new(people2_view());
    let overlay = Overlay::new(OverlayConfig::default());
    let changes = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&changes);
    overlay.on_people(move |change| sink.lock().unwrap().push(change));
    let endpoint = overlay.start(social.clone(), "t").await.unwrap();

    // An older mod (OVL-UX's menu only): no lists, and a favourite from it changes nothing.
    let mut old = MockMod::connect_with(&endpoint, &["people"]).await;
    let welcome = old.next_of("welcome").await;
    assert!(lists(&welcome, "people2"));
    assert_eq!(old.next().await.unwrap()["t"], "snapshot", "no lists first");
    old.send(json!({"t":"favorite","friend":"f-ayse","on":true}))
        .await;
    old.send(json!({"t":"open-conv","conv":"d:me:f-ayse"}))
        .await;
    assert_eq!(old.next().await.unwrap()["t"], "history", "nothing first");
    assert!(changes.lock().unwrap().is_empty());
    drop(old);

    let mut game = MockMod::connect_with(&endpoint, &["people", "people2"]).await;
    game.next_of("welcome").await;
    let lists_frame = game.next().await.unwrap();
    assert_eq!(
        lists_frame["t"], "lists",
        "the lists before the friends that name them"
    );
    assert_eq!(
        lists_frame["groups"],
        json!([{"id":"g1","name":"Okul"},{"id":"g2","name":"PvP"}])
    );
    assert_eq!(
        lists_frame["crews"],
        json!([{"id":"t1","name":"Gece Kuşları"}])
    );
    assert_eq!(lists_frame["crewmates"], true);
    assert_eq!(lists_frame["asked"], json!(["u-cem"]));
    let snapshot = game.next_of("snapshot").await;
    assert_eq!(friend_row(&snapshot, "f-can")["group"], "g1");
    assert_eq!(
        friend_row(&snapshot, "f-mert")["crews"],
        json!({"t1":"invited"})
    );
    assert!(friend_row(&snapshot, "f-ayse").get("fav").is_none());

    // A favourite: the friend's frame says so at once (favourites are told when they come
    // online), the choices here follow and the page hears it.
    game.send(json!({"t":"favorite","friend":"f-ayse","on":true}))
        .await;
    let ayse = game.next_of("friend").await;
    assert_eq!(ayse["id"], "f-ayse");
    assert_eq!(
        (ayse["fav"].clone(), ayse["alert"].clone()),
        (true.into(), true.into())
    );
    assert_eq!(
        changes.lock().unwrap().as_slice(),
        [crate::PeopleChange::Favorite {
            friend: "f-ayse".into(),
            on: true
        }]
    );
    assert!(overlay.config().notify.favorite("f-ayse"));
    // "Çevrimiçi olunca bildir" off for her alone; the page pushing the same choices back changes
    // nothing.
    game.send(json!({"t":"alert","friend":"f-ayse","on":false}))
        .await;
    let ayse = game.next_of("friend").await;
    assert!(ayse.get("alert").is_none() && ayse["fav"] == true);
    assert!(!overlay.configure(overlay.config()));

    // A category: the document saved whole, as the launcher's list saves it.
    game.send(json!({"t":"move","friend":"f-ayse","group":"g2"}))
        .await;
    assert_eq!(
        game.next_of("friend-result").await,
        json!({"t":"friend-result","friend":"f-ayse","action":"move","ok":true})
    );
    let (groups, members) = social.calls().groups_saved[0].clone();
    assert_eq!(groups.len(), 2);
    assert!(
        members
            .iter()
            .any(|m| m.friend == "f-ayse" && m.group == "g2")
    );
    assert!(
        members
            .iter()
            .any(|m| m.friend == "f-can" && m.group == "g1")
    );
    // Back to "Arkadaşlar"; a category that does not exist goes nowhere.
    game.send(json!({"t":"move","friend":"f-can","group":""}))
        .await;
    assert_eq!(game.next_of("friend-result").await["ok"], true);
    assert!(
        !social.calls().groups_saved[1]
            .1
            .iter()
            .any(|m| m.friend == "f-can")
    );
    game.send(json!({"t":"move","friend":"f-can","group":"nope"}))
        .await;
    assert_eq!(game.next_of("friend-result").await["ok"], false);
    assert_eq!(social.calls().groups_saved.len(), 2);
    // The category they are in already (the service's view still has Can in "Okul"): nothing to
    // save, and no failure to show.
    game.send(json!({"t":"move","friend":"f-can","group":"g1"}))
        .await;
    assert_eq!(game.next_of("friend-result").await["ok"], true);
    assert_eq!(social.calls().groups_saved.len(), 2);
    overlay.stop(ByeReason::LauncherExit).await;
}

#[tokio::test]
async fn crew_invites_and_crewmates_from_the_game_and_never_anyone_else() {
    use serde_json::json;

    let social = FakeSocial::new(people2_view());
    let overlay = Overlay::new(OverlayConfig::default());
    let endpoint = overlay.start(social.clone(), "t").await.unwrap();
    let mut game = MockMod::connect_with(&endpoint, &["people", "people2"]).await;
    game.next_of("snapshot").await;

    // "Ekibe davet et": Ayşe may be invited; Mert is invited already.
    game.send(json!({"t":"crew-invite","friend":"f-ayse","crew":"t1"}))
        .await;
    assert_eq!(
        game.next_of("friend-result").await,
        json!({"t":"friend-result","friend":"f-ayse","action":"crew-invite","ok":true})
    );
    game.send(json!({"t":"crew-invite","friend":"f-mert","crew":"t1"}))
        .await;
    assert_eq!(game.next_of("friend-result").await["ok"], false);
    assert_eq!(
        social.calls().crew_invites,
        [("t1".to_owned(), "f-ayse".to_owned())]
    );

    // Cem asked first: "İsteği kabul et" makes them friends (not queued).
    game.send(json!({"t":"add-friend","friend":"u-cem"})).await;
    let added = game.next_of("friend-result").await;
    assert_eq!(
        (
            added["action"].clone(),
            added["ok"].clone(),
            added.get("queued").is_none()
        ),
        ("add-friend".into(), true.into(), true)
    );
    assert_eq!(social.calls().accepted, ["u-cem"]);
    // A friend is no crewmate to ask.
    game.send(json!({"t":"add-friend","friend":"f-ayse"})).await;
    assert_eq!(game.next_of("friend-result").await["ok"], false);
    assert!(social.calls().crewmates_asked.is_empty());

    // Crew chat's sender menu: a crewmate may be blocked; someone the player shares nothing with
    // may not be reported from the game.
    game.send(json!({"t":"block","friend":"u-cem"})).await;
    assert_eq!(game.next_of("friend-result").await["ok"], true);
    game.send(json!({"t":"report","friend":"u-zz","reason":"spam"}))
        .await;
    assert_eq!(game.next_of("friend-result").await["ok"], false);
    assert_eq!(social.calls().blocks, ["u-cem"]);
    assert!(social.calls().reports.is_empty());
    overlay.stop(ByeReason::LauncherExit).await;
}

#[tokio::test]
async fn a_crewmates_katil_and_discord_reach_crew_chats_menu() {
    use serde_json::json;

    // Cem (a crewmate, not a friend) plays on Projects and his Discord profile is known.
    let mut start = people2_view();
    let cem = &mut start.crews[0].members[1];
    assert_eq!(cem.id, "u-cem");
    cem.state = PresenceState::Playing;
    cem.game = crate::feed::tests::projects();
    cem.discord_url = "https://discord.com/users/u-cem".into();
    let social = FakeSocial::new(start);
    let overlay = Overlay::new(OverlayConfig::default());
    let opened = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&opened);
    overlay.on_discord(move |id, url| sink.lock().unwrap().push((id, url)));
    let endpoint = overlay.start(social.clone(), "t").await.unwrap();
    let mut game = MockMod::connect_with(&endpoint, &["people", "people2"]).await;
    let lists_frame = game.next_of("lists").await;
    assert_eq!(lists_frame["projects"], json!(["u-cem"]));
    assert_eq!(lists_frame["discord"], json!(["u-cem"]));
    game.next_of("snapshot").await;

    // His menu's "Discord'dan mesaj at" opens his profile through the launcher.
    game.send(json!({"t":"discord","friend":"u-cem"})).await;
    eventually("the crewmate's profile opened", || {
        opened.lock().unwrap().len() == 1
    })
    .await;
    assert_eq!(
        *opened.lock().unwrap(),
        [(
            "u-cem".to_owned(),
            "https://discord.com/users/u-cem".to_owned()
        )]
    );
    // Someone the player shares nothing with: never.
    game.send(json!({"t":"discord","friend":"u-zz"})).await;
    assert_eq!(game.next_of("friend-result").await["reason"], "failed");
    assert_eq!(opened.lock().unwrap().len(), 1);
    overlay.stop(ByeReason::LauncherExit).await;
}

/// OVL-UX3: the player leads "Gece Kuşları" (t1: Cem a member, Ali a moderator; the service offers
/// roles) and moderates "Akıncılar" (t2: Boss leads, Veli moderates too, Cem is a member;
/// moderators may remove members).
fn people3_view() -> SocialView {
    let mut v = people2_view();
    v.team_features.push("roles".into());
    let led = &mut v.crews[0];
    led.role = pl_social::TeamRole::Founder;
    led.members[0].role = pl_social::TeamRole::Founder;
    let mut ali = led.members[1].clone();
    ali.id = "u-ali".into();
    ali.name = "Ali".into();
    ali.moderator = true;
    led.members.push(ali);
    let mut other = crate::feed::tests::crew(
        "t2",
        "Akıncılar",
        &[
            ("u-boss", "Boss"),
            ("me", "Ece"),
            ("u-cem", "Cem"),
            ("u-veli", "Veli"),
        ],
    );
    other.members[0].role = pl_social::TeamRole::Founder;
    other.moderator = true;
    other.members[1].moderator = true;
    other.members[3].moderator = true;
    other.permissions.kick = pl_social::PermissionLevel::Moderators;
    v.crews.push(other);
    v
}

#[tokio::test]
async fn the_leaders_crew_rows_from_the_game() {
    use serde_json::json;

    let social = FakeSocial::new(people3_view());
    let overlay = Overlay::new(OverlayConfig::default());
    let endpoint = overlay.start(social.clone(), "t").await.unwrap();
    let mut game = MockMod::connect_with(&endpoint, &["people", "people2", "people3"]).await;
    let welcome = game.next_of("welcome").await;
    assert!(
        welcome["features"]
            .as_array()
            .unwrap()
            .contains(&json!("people3"))
    );
    // U1: the rights in both crews, only the crewmates a row may be about.
    assert_eq!(
        game.next_of("lists").await["roles"],
        json!({
            "t1": {"lead": true, "roles": true, "conv": "c:t1",
                "mates": {"u-ali": {"mod": true, "kick": true}, "u-cem": {"kick": true}}},
            "t2": {"mates": {"u-cem": {"kick": true}}}
        })
    );
    game.next_of("snapshot").await;

    game.send(json!({"t":"crew-mod","crew":"t1","friend":"u-cem","on":true}))
        .await;
    assert_eq!(
        game.next_of("friend-result").await,
        json!({"t":"friend-result","friend":"u-cem","action":"crew-mod","ok":true})
    );
    game.send(json!({"t":"crew-mod","crew":"t1","friend":"u-ali","on":false}))
        .await;
    assert_eq!(game.next_of("friend-result").await["ok"], true);
    // Ali is a moderator as the view has it: nothing to do, and nothing went wrong.
    game.send(json!({"t":"crew-mod","crew":"t1","friend":"u-ali","on":true}))
        .await;
    assert_eq!(game.next_of("friend-result").await["ok"], true);
    game.send(json!({"t":"crew-lead","crew":"t1","friend":"u-cem"}))
        .await;
    assert_eq!(
        game.next_of("friend-result").await,
        json!({"t":"friend-result","friend":"u-cem","action":"crew-lead","ok":true})
    );
    game.send(json!({"t":"crew-remove","crew":"t1","friend":"u-ali"}))
        .await;
    assert_eq!(game.next_of("friend-result").await["ok"], true);
    let row = |what: &'static str, member: &str| ("t1".to_owned(), member.to_owned(), what);
    assert_eq!(
        social.calls().crew_rows,
        [
            row("mod", "u-cem"),
            row("unmod", "u-ali"),
            row("lead", "u-cem"),
            row("remove", "u-ali"),
        ]
    );
    overlay.stop(ByeReason::LauncherExit).await;
}

#[tokio::test]
async fn a_moderators_rows_and_an_older_mod_go_by_the_launchers_rules_only() {
    use serde_json::json;

    let social = FakeSocial::new(people3_view());
    let overlay = Overlay::new(OverlayConfig::default());
    let endpoint = overlay.start(social.clone(), "t").await.unwrap();

    // An older mod (OVL-UX2's menu): no rights in its lists, and its crew rows and named moves go
    // nowhere.
    let mut old = MockMod::connect_with(&endpoint, &["people", "people2"]).await;
    assert!(old.next_of("lists").await.get("roles").is_none());
    old.send(json!({"t":"crew-remove","crew":"t1","friend":"u-cem"}))
        .await;
    old.send(json!({"t":"move","friend":"f-ayse","name":"Yeni"}))
        .await;
    old.send(json!({"t":"crew-invite","friend":"f-ayse","crew":"t1"}))
        .await;
    assert_eq!(old.next_of("friend-result").await["action"], "crew-invite");
    assert!(social.calls().crew_rows.is_empty());
    assert!(social.calls().groups_saved.is_empty());
    drop(old);

    let mut game = MockMod::connect_with(&endpoint, &["people", "people2", "people3"]).await;
    game.next_of("snapshot").await;
    // A moderator of t2 removes a plain member; never the leader, another moderator, and no
    // leader's row.
    game.send(json!({"t":"crew-remove","crew":"t2","friend":"u-cem"}))
        .await;
    assert_eq!(game.next_of("friend-result").await["ok"], true);
    for refused in [
        json!({"t":"crew-remove","crew":"t2","friend":"u-boss"}),
        json!({"t":"crew-remove","crew":"t2","friend":"u-veli"}),
        json!({"t":"crew-mod","crew":"t2","friend":"u-cem","on":true}),
        json!({"t":"crew-lead","crew":"t2","friend":"u-cem"}),
    ] {
        game.send(refused.clone()).await;
        assert_eq!(
            game.next_of("friend-result").await["reason"],
            "failed",
            "{refused}"
        );
    }
    assert_eq!(
        social.calls().crew_rows,
        [("t2".to_owned(), "u-cem".to_owned(), "remove")]
    );
    overlay.stop(ByeReason::LauncherExit).await;
}

#[tokio::test]
async fn a_new_category_from_the_game_and_no_moderators_cap() {
    use serde_json::json;

    // t1 has five moderators: the leader still names one more (no cap).
    let mut start = people3_view();
    for (id, name) in [("u-a", "A"), ("u-b", "B"), ("u-c", "C"), ("u-d", "D")] {
        let mut mate = start.crews[0].members[2].clone();
        mate.id = id.into();
        mate.name = name.into();
        start.crews[0].members.push(mate);
    }
    let social = FakeSocial::new(start);
    let overlay = Overlay::new(OverlayConfig::default());
    let endpoint = overlay.start(social.clone(), "t").await.unwrap();
    let mut game = MockMod::connect_with(&endpoint, &["people", "people2", "people3"]).await;
    let roles = game.next_of("lists").await["roles"]["t1"].clone();
    assert_eq!(
        (roles["roles"].clone(), roles.get("modsFull")),
        (json!(true), None)
    );
    game.next_of("snapshot").await;
    game.send(json!({"t":"crew-mod","crew":"t1","friend":"u-cem","on":true}))
        .await;
    assert_eq!(game.next_of("friend-result").await["ok"], true);
    assert_eq!(
        social.calls().crew_rows,
        [("t1".to_owned(), "u-cem".to_owned(), "mod")]
    );

    // "Yeni kategori…": the name with its spaces folded, the friend in it, saved whole.
    game.send(json!({"t":"move","friend":"f-ayse","name":"  Gece   Ekibi "}))
        .await;
    assert_eq!(
        game.next_of("friend-result").await,
        json!({"t":"friend-result","friend":"f-ayse","action":"move","ok":true})
    );
    {
        let calls = social.calls();
        let (groups, members) = calls.groups_saved.last().unwrap();
        assert_eq!(groups.len(), 3);
        let made = &groups[2];
        assert_eq!(made.name, "Gece Ekibi");
        assert!(
            made.id.len() == 8
                && made
                    .id
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        );
        assert!(
            members
                .iter()
                .any(|m| m.friend == "f-ayse" && m.group == made.id)
        );
        assert!(
            members
                .iter()
                .any(|m| m.friend == "f-can" && m.group == "g1")
        );
    }
    // No name, or a named move into a category that exists: no new one.
    game.send(json!({"t":"move","friend":"f-ayse","name":"   "}))
        .await;
    assert_eq!(game.next_of("friend-result").await["reason"], "failed");
    game.send(json!({"t":"move","friend":"f-ayse","group":"g1","name":"Okul"}))
        .await;
    assert_eq!(game.next_of("friend-result").await["reason"], "failed");
    assert_eq!(social.calls().groups_saved.len(), 1);
    overlay.stop(ByeReason::LauncherExit).await;
}

#[test]
fn a_new_categorys_name_and_id_are_the_launchers() {
    use crate::session::{clean_group_name, new_group_id};

    assert_eq!(
        clean_group_name("  Okul \t  arkadaşları "),
        "Okul arkadaşları"
    );
    assert_eq!(clean_group_name(&"ç".repeat(40)).chars().count(), 24);
    assert_eq!(clean_group_name(" \n "), "");
    let taken: Vec<pl_social::FriendGroup> = (0..19)
        .map(|i| pl_social::FriendGroup {
            id: format!("g{i}"),
            name: format!("G{i}"),
        })
        .collect();
    for _ in 0..50 {
        let id = new_group_id(&taken);
        assert_eq!(id.len(), 8);
        assert!(
            id != "rest"
                && id
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        );
        assert!(!taken.iter().any(|g| g.id == id));
    }
}

/// OVL-LANG: the overlay speaks the launcher's language until the player picks one in its settings;
/// the pick holds for this game and the next, and everything the launcher words for the mod
/// follows it. An older mod keeps its game's language and cannot pick.
#[tokio::test]
async fn the_overlay_speaks_the_launchers_language_until_the_player_picks_one() {
    use pl_lang::Lang;
    use serde_json::json;

    let social = FakeSocial::new(view());
    let overlay = Overlay::new(OverlayConfig::default());
    overlay.set_launcher_language(Lang::En);
    let picks = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&picks);
    overlay.on_language(move |lang| sink.lock().unwrap().push(lang));
    let endpoint = overlay.start(social.clone(), "t").await.unwrap();
    // G2: the game starts in it.
    assert!(
        endpoint
            .jvm_args()
            .contains(&format!("{}en", crate::LANG_ARG))
    );

    // An older mod: its welcome names no language, the launcher words for it in its game's
    // language, and a pick from it changes nothing.
    let mut old = MockMod::connect_with(&endpoint, &["chat2"]).await;
    assert!(old.next_of("welcome").await.get("lang").is_none());
    old.send(json!({"t":"lang","lang":"en"})).await;
    old.send(json!({"t":"open-conv","conv":"d:f-ayse:me"}))
        .await;
    assert_eq!(old.next_of("history").await["t"], "history");
    assert!(picks.lock().unwrap().is_empty());
    drop(old);

    // G3: a mod whose words follow the launcher hears the overlay's language, here the launcher's.
    let mut game = MockMod::connect_with(&endpoint, &["chat2", "lang"]).await;
    assert_eq!(game.next_of("welcome").await["lang"], "en");
    game.next_of("snapshot").await;
    let sticker = |key: &str| {
        let mut m = message(key, "f-ayse", false, MessageState::Sent);
        m.sticker = Some("pl1/gg".into());
        SocialUpdate::Notice(SocialNotice::ChatMessage {
            conv: "d:f-ayse:me".into(),
            message: Box::new(m),
            name: Some("Ayşe".into()),
            crew: None,
        })
    };
    overlay.on_social(sticker("i:21"));
    assert!(
        game.next_of("toast").await["body"]
            .as_str()
            .unwrap()
            .starts_with("Sticker")
    );

    // G4: the player picks Turkish in the game: a new greeting in it, the launcher keeps it.
    game.send(json!({"t":"lang","lang":"tr"})).await;
    let welcome = game.next_of("welcome").await;
    assert_eq!(welcome["lang"], "tr");
    game.next_of("snapshot").await;
    assert_eq!(picks.lock().unwrap().as_slice(), [Lang::Tr]);
    assert_eq!(overlay.language_pick(), Some(Lang::Tr));
    overlay.on_social(sticker("i:22"));
    assert!(
        game.next_of("toast").await["body"]
            .as_str()
            .unwrap()
            .starts_with("Çıkartma")
    );
    // The same pick again, a value that is no language, and the launcher changing its own
    // language: the pick holds, nothing greets again.
    game.send(json!({"t":"lang","lang":"tr"})).await;
    game.send(json!({"t":"lang","lang":"de"})).await;
    overlay.set_launcher_language(Lang::Tr);
    overlay.set_launcher_language(Lang::En);
    game.send(json!({"t":"open-conv","conv":"d:f-ayse:me"}))
        .await;
    assert_eq!(
        game.next().await.unwrap()["t"],
        "history",
        "no greeting first"
    );
    assert_eq!(
        picks.lock().unwrap().len(),
        2,
        "the same pick is kept again"
    );

    // Without a pick the overlay follows the launcher again, at once.
    overlay.set_language_pick(None);
    assert_eq!(game.next_of("welcome").await["lang"], "en");
    overlay.set_launcher_language(Lang::Tr);
    assert_eq!(game.next_of("welcome").await["lang"], "tr");
    overlay.stop(ByeReason::LauncherExit).await;

    // The next game starts in the language that holds now.
    overlay.set_language_pick(Some(Lang::En));
    let next = overlay.start(social, "t").await.unwrap();
    assert!(next.jvm_args().contains(&format!("{}en", crate::LANG_ARG)));
    overlay.stop(ByeReason::LauncherExit).await;
}

#[tokio::test]
async fn the_emoji_picker_hears_its_switch_and_the_servers_list() {
    use serde_json::json;

    let social = FakeSocial::new(view());
    let overlay = Overlay::new(OverlayConfig::default());
    let seen = statuses(&overlay);
    let switched = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&switched);
    overlay.on_emoji(move |on| sink.lock().unwrap().push(on));
    let endpoint = overlay.start(social.clone(), "t").await.unwrap();
    // Both switches on: neither is named on the command line.
    assert!(
        endpoint
            .jvm_args()
            .iter()
            .all(|arg| !arg.starts_with(crate::PANEL_ARG) && !arg.starts_with(crate::EMOJI_ARG))
    );

    // An older mod hears nothing of the picker: the answer to its first question comes first.
    let mut old = MockMod::connect_with(&endpoint, &["chat2"]).await;
    old.next_of("snapshot").await;
    old.send(json!({"t":"open-conv","conv":"d:f-ayse:me"}))
        .await;
    assert_eq!(old.next().await.unwrap()["t"], "history");
    old.send(json!({"t":"emoji","on":false})).await;
    drop(old);

    // E3: after the greeting, the switch and the built-in list.
    let mut game = MockMod::connect_with(&endpoint, &["chat2", "lang", "emoji"]).await;
    game.next_of("snapshot").await;
    let emojis = game.next_of("emojis").await;
    assert_eq!(emojis["on"], true);
    assert_eq!(emojis["hosts"], json!(["projects.gg"]));
    let builtin = pl_content::ChatEmojis::builtin();
    assert_eq!(
        emojis["emojis"].as_array().unwrap().len(),
        builtin.emojis.len()
    );
    assert!(
        switched.lock().unwrap().is_empty(),
        "the older mod changed nothing"
    );

    // Studio's list arrives with a content refresh: the game hears it once.
    let mut published = builtin.clone();
    published.emojis.truncate(2);
    overlay.set_emojis(published.clone());
    overlay.set_emojis(published);
    let emojis = game.next_of("emojis").await;
    assert_eq!(emojis["emojis"].as_array().unwrap().len(), 2);
    assert_eq!(emojis["emojis"][0]["code"], ":kalp:");

    // E4: switched off in the game: the launcher keeps it, the game hears it back.
    game.send(json!({"t":"emoji","on":false})).await;
    assert_eq!(game.next_of("emojis").await["on"], false);
    assert_eq!(switched.lock().unwrap().as_slice(), [false]);
    assert!(!overlay.emoji_enabled());
    // The page's own switch reaches the game the same way.
    overlay.configure(OverlayConfig::default());
    assert_eq!(game.next_of("emojis").await["on"], true);
    assert_eq!(
        switched.lock().unwrap().len(),
        1,
        "the page's push is not an echo"
    );
    overlay.stop(ByeReason::LauncherExit).await;
    assert_eq!(*seen.lock().unwrap(), [true, false, true, false]);
}

#[tokio::test]
async fn a_game_with_the_emoji_picker_alone_hears_only_its_words_and_list() {
    use serde_json::json;

    let social = FakeSocial::new(view());
    let overlay = Overlay::new(OverlayConfig {
        enabled: false,
        ..OverlayConfig::default()
    });
    assert!(overlay.wants_mod());
    let seen = statuses(&overlay);
    let endpoint = overlay.start(social.clone(), "t").await.unwrap();
    // E2: the game starts without its panel.
    assert!(
        endpoint
            .jvm_args()
            .contains(&format!("{}off", crate::PANEL_ARG))
    );
    let mut game = MockMod::connect_with(&endpoint, &["lang", "emoji", "panel-off"]).await;
    assert_eq!(game.next().await.unwrap()["t"], "welcome");
    assert_eq!(game.next().await.unwrap()["t"], "emojis", "no snapshot");
    // Nothing of the friends feature: a message makes no toast; the page keeps its notifications.
    overlay.on_social(SocialUpdate::Notice(SocialNotice::ChatMessage {
        conv: "d:f-ayse:me".into(),
        message: Box::new(message("i:31", "f-ayse", false, MessageState::Sent)),
        name: Some("Ayşe".into()),
        crew: None,
    }));
    game.send(json!({"t":"emoji","on":true})).await;
    assert_eq!(
        game.next().await.unwrap()["t"],
        "emojis",
        "no toast before it"
    );
    assert!(
        seen.lock().unwrap().is_empty(),
        "never counted as connected"
    );
    assert!(!overlay.connected());

    // The picker switched off while a client tweak is on (DIALOG-FOCUS) keeps the session: the game
    // hides its picker, and could show it again.
    overlay.configure(OverlayConfig {
        enabled: false,
        emoji: false,
        ..OverlayConfig::default()
    });
    assert_eq!(game.next_of("emojis").await["on"], false);
    assert!(overlay.wants_mod() && overlay.active());

    // The panel switched on during the game changes nothing for it; with everything off nothing is
    // left for the game, and the session ends.
    overlay.configure(OverlayConfig::default());
    overlay.configure(OverlayConfig {
        enabled: false,
        emoji: false,
        tweaks: crate::tweaks::ClientTweaks::OFF,
        ..OverlayConfig::default()
    });
    assert_eq!(game.next_of("bye").await["reason"], "disabled");
    assert!(!overlay.wants_mod() && !overlay.active());

    // The picker off and the panel on: the panel's game, told so on its command line.
    overlay.configure(OverlayConfig {
        emoji: false,
        ..OverlayConfig::default()
    });
    let next = overlay.start(social, "t").await.unwrap();
    let args = next.jvm_args();
    assert!(args.contains(&format!("{}off", crate::EMOJI_ARG)));
    assert!(!args.iter().any(|arg| arg.starts_with(crate::PANEL_ARG)));
    overlay.stop(ByeReason::LauncherExit).await;
}

// --- voice chat (VOICE-O) ------------------------------------------------------------------------

/// The player in a friend room with Ayşe (a friend), Cem (a crewmate) and someone the lists do not
/// know; Can's call rings for them.
fn voice_room() -> pl_voice::view::VoiceState {
    use pl_voice::view::{
        VoiceMe, VoicePerson, VoicePhase, VoicePowers, VoiceQuality, VoiceRing, VoiceRole,
        VoiceRoomKind, VoiceRoomView, VoiceState,
    };
    let person = |id: &str| VoicePerson {
        id: id.into(),
        role: VoiceRole::Member,
        mute: false,
        deaf: false,
        muted_by_moderator: false,
        quality: VoiceQuality::Good,
        speaking: false,
        volume: 100,
        muted_for_me: false,
        joined_at: 1_800_000_000,
        can: VoicePowers::default(),
    };
    VoiceState {
        available: true,
        enabled: true,
        room: Some(VoiceRoomView {
            id: "f0123456789abcdef".into(),
            kind: VoiceRoomKind::Friend,
            crew: None,
            name: None,
            general: false,
            max: 10,
            phase: VoicePhase::Live,
            me: VoiceMe {
                id: "me".into(),
                role: VoiceRole::Leader,
                mute: false,
                deaf: false,
                muted_by_moderator: false,
                talking: false,
                quality: VoiceQuality::Good,
                needs_key: false,
            },
            people: vec![person("f-ayse"), person("u-cem"), person("u-zz")],
            ringing: Vec::new(),
            can_rename: true,
            can_close: true,
            ptt: false,
            chat: false,
            grew: false,
        }),
        rings: vec![VoiceRing {
            room: "c0123456789abcdef".into(),
            from: "f-can".into(),
            with: Vec::new(),
            until: 1_800_000_030,
        }],
        ..VoiceState::off()
    }
}

#[tokio::test]
async fn voice_chat_reaches_a_mod_that_shows_it_and_its_presses_reach_the_launcher() {
    use pl_voice::view::{VoiceAnswer, VoiceNotice, VoiceRefusal, VoiceSpeaking, VoiceState};
    use serde_json::json;

    use crate::VoiceAct;

    let social = FakeSocial::new(view());
    let overlay = Overlay::new(OverlayConfig::default());
    let presses: Arc<Mutex<Vec<VoiceAct>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&presses);
    overlay.on_voice(move |act| {
        let answer = match &act {
            VoiceAct::Call { .. } => VoiceAnswer::refused(VoiceRefusal::Unreachable),
            _ => VoiceAnswer::OK,
        };
        sink.lock().unwrap().push(act);
        Box::pin(std::future::ready(answer))
    });
    // Voice chat spoke before the game started: the game hears the newest state at once.
    overlay.set_voice(&voice_room(), true);
    let endpoint = overlay.start(social.clone(), "t").await.unwrap();

    // An older mod hears none of it, and its presses go nowhere.
    let mut old = MockMod::connect_with(&endpoint, &["people"]).await;
    old.next_of("snapshot").await;
    old.send(json!({"t":"voice-leave"})).await;
    old.send(json!({"t":"open-conv","conv":"d:f-ayse:me"}))
        .await;
    loop {
        let frame = old.next().await.expect("the bridge closed");
        let t = frame["t"].as_str().unwrap_or_default().to_owned();
        assert!(!t.starts_with("voice"), "an older mod heard {frame}");
        if t == "history" {
            break;
        }
    }
    assert!(presses.lock().unwrap().is_empty());
    assert!(!overlay.shows_voice());
    drop(old);

    let mut game = MockMod::connect_with(&endpoint, &["people", "voice"]).await;
    let voice = game.next_of("voice").await;
    assert_eq!(voice["on"], true);
    assert_eq!(voice["sound"], true, "the launcher's window is away");
    let names: Vec<_> = voice["room"]["people"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].clone())
        .collect();
    assert_eq!(
        names,
        [json!("Ayşe"), json!("Cem"), serde_json::Value::Null],
        "a friend, a crewmate, and someone the lists do not know"
    );
    assert_eq!(
        voice["rings"],
        json!([{"room":"c0123456789abcdef","from":"f-can","name":"Can","until":1_800_000_030_000_i64}])
    );
    eventually("the hub hears the mod shows voice chat", || {
        overlay.shows_voice()
    })
    .await;

    // Speakers come as they change; the same again is not sent.
    let speaking = VoiceSpeaking {
        ids: vec!["f-ayse".into()],
        me: true,
    };
    overlay.voice_speaking(&speaking);
    assert_eq!(
        game.next().await.unwrap(),
        json!({"t":"voice-speaking","ids":["f-ayse"],"me":true})
    );
    overlay.voice_speaking(&speaking);
    // A friend's change makes the session look at voice chat again: the speakers it would say are
    // the newest ones, so nothing goes (the state's own flags are older).
    let mut moved = view();
    moved.friends[1].state = PresenceState::Launcher;
    overlay.on_social(SocialUpdate::View(Box::new(moved)));
    assert_eq!(game.next().await.unwrap()["t"], "friend");
    overlay.voice_notice(&VoiceNotice::MutedByModerator);
    assert_eq!(
        game.next().await.unwrap(),
        json!({"t":"voice-notice","kind":"muted"})
    );
    // A missed call is the launcher's to say.
    overlay.voice_notice(&VoiceNotice::Missed {
        from: "f-can".into(),
        room: "c0123456789abcdef".into(),
    });

    // The player's presses reach the launcher; one with a result hears it.
    game.send(json!({"t":"voice-set","mute":true})).await;
    game.send(json!({"t":"voice-answer","room":"c0123456789abcdef","join":true}))
        .await;
    assert_eq!(
        game.next().await.unwrap(),
        json!({"t":"voice-result","act":"join","ok":true})
    );
    game.send(json!({"t":"voice-call","friend":"f-ayse"})).await;
    assert_eq!(
        game.next().await.unwrap(),
        json!({"t":"voice-result","act":"call","ok":false,"reason":"unreachable","who":"f-ayse"})
    );
    // Someone not on the friend list is never called; a volume is held to its top.
    game.send(json!({"t":"voice-call","friend":"x-bad"})).await;
    assert_eq!(
        game.next().await.unwrap()["reason"],
        "unreachable",
        "refused at once"
    );
    game.send(json!({"t":"voice-vol","person":"u-zz","percent":900}))
        .await;
    eventually("four presses went", || presses.lock().unwrap().len() == 4).await;
    assert_eq!(
        *presses.lock().unwrap(),
        [
            VoiceAct::Mute(true),
            VoiceAct::Accept {
                room: "c0123456789abcdef".into()
            },
            VoiceAct::Call {
                friend: "f-ayse".into()
            },
            VoiceAct::Volume {
                person: "u-zz".into(),
                percent: 200
            },
        ]
    );
    // A report about someone in the room carries the room.
    game.send(json!({"t":"report","friend":"f-ayse","reason":"harassment"}))
        .await;
    assert_eq!(game.next_of("friend-result").await["action"], "report");
    assert_eq!(
        social.calls().report_rooms,
        [Some("f0123456789abcdef".to_owned())]
    );
    // A flood stops at the launcher's door (the first press, the microphone off, never counts:
    // going quiet is never held back).
    for _ in 0..9 {
        game.send(json!({"t":"voice-set","deaf":false})).await;
    }
    game.send(json!({"t":"voice-call","friend":"f-ayse"})).await;
    assert_eq!(game.next_of("voice-result").await["reason"], "rate-limited");
    assert_eq!(presses.lock().unwrap().len(), 13);
    game.send(json!({"t":"voice-leave"})).await;
    eventually("leaving is never held back", || {
        presses.lock().unwrap().last() == Some(&VoiceAct::Leave)
    })
    .await;

    // A change: only what the game shows (here a new microphone, with the speakers as they are). Off,
    // nothing is left to show but that.
    let mut changed = voice_room();
    changed.devices.inputs.push(pl_voice::view::VoiceDevice {
        id: "mic-2".into(),
        label: "USB".into(),
    });
    let room = changed.room.as_mut().unwrap();
    room.people[0].speaking = true;
    room.me.talking = true;
    overlay.set_voice(&changed, true);
    overlay.set_voice(&VoiceState::off(), false);
    assert_eq!(game.next().await.unwrap(), json!({"t":"voice"}));
    // Out of a room, speakers go nowhere.
    overlay.voice_speaking(&speaking);
    overlay.voice_notice(&VoiceNotice::MicChanged);
    assert_eq!(
        game.next().await.unwrap(),
        json!({"t":"voice-notice","kind":"mic-changed"})
    );
    drop(game);
    eventually("the mod went: voice chat is the launcher's again", || {
        !overlay.shows_voice()
    })
    .await;
    overlay.stop(ByeReason::LauncherExit).await;
}

#[tokio::test]
async fn without_voice_chat_wired_a_press_hears_it_cannot_go() {
    use serde_json::json;

    let social = FakeSocial::new(view());
    let overlay = Overlay::new(OverlayConfig::default());
    let endpoint = overlay.start(social, "t").await.unwrap();
    let mut game = MockMod::connect_with(&endpoint, &["voice"]).await;
    game.next_of("snapshot").await;
    // Voice chat never spoke: no frame, and a call has nothing to go to.
    game.send(json!({"t":"voice-call","friend":"f-ayse"})).await;
    assert_eq!(
        game.next().await.unwrap(),
        json!({"t":"voice-result","act":"call","ok":false,"reason":"off","who":"f-ayse"})
    );
    // The first state the launcher hears goes to the game at once.
    overlay.set_voice(&voice_room(), false);
    let voice = game.next_of("voice").await;
    assert!(voice.get("sound").is_none(), "the launcher rings itself");
    overlay.stop(ByeReason::LauncherExit).await;
}

#[tokio::test]
async fn the_crews_rooms_reach_a_mod_that_shows_them_and_its_joins_reach_the_launcher() {
    use pl_voice::view::{VoiceAnswer, VoiceCrewRoom, VoiceCrewRooms, VoiceState};
    use serde_json::json;

    use crate::VoiceAct;

    let social = FakeSocial::new(view());
    let overlay = Overlay::new(OverlayConfig::default());
    let presses: Arc<Mutex<Vec<VoiceAct>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&presses);
    overlay.on_voice(move |act| {
        sink.lock().unwrap().push(act);
        Box::pin(std::future::ready(VoiceAnswer::OK))
    });
    let mut state = VoiceState::off();
    state.available = true;
    state.crews = vec![VoiceCrewRooms {
        crew: "t1".into(),
        rooms: vec![VoiceCrewRoom {
            id: "c0123456789abcdef".into(),
            name: "Oda 2".into(),
            general: false,
            people: vec!["u-cem".into()],
            max: None,
            own: false,
            live: Vec::new(),
            ptt: false,
        }],
        can_add: false,
        manage: false,
        crew_max: 15,
        ptt: false,
    }];
    overlay.set_voice(&state, false);
    let endpoint = overlay.start(social, "t").await.unwrap();

    // A mod with voice chat but not the crews' rooms hears none of them, and its join goes nowhere.
    let mut plain = MockMod::connect_with(&endpoint, &["people", "voice"]).await;
    assert_eq!(plain.next_of("voice").await["on"], true);
    plain
        .send(json!({"t":"voice-join","crew":"t1","room":"c0123456789abcdef"}))
        .await;
    plain
        .send(json!({"t":"open-conv","conv":"d:f-ayse:me"}))
        .await;
    loop {
        let frame = plain.next().await.expect("the bridge closed");
        assert!(
            frame["t"] != "voice-crews" && frame["t"] != "voice-result",
            "{frame}"
        );
        if frame["t"] == "history" {
            break;
        }
    }
    assert!(presses.lock().unwrap().is_empty());
    drop(plain);

    let mut game = MockMod::connect_with(&endpoint, &["people", "voice", "voice-rooms"]).await;
    assert_eq!(
        game.next_of("voice-crews").await,
        json!({"t": "voice-crews", "crews": [{"crew": "t1", "conv": "c:t1", "rooms": [
            {"id": "c0123456789abcdef", "name": "Oda 2", "people": [{"id": "u-cem", "name": "Cem"}]},
        ]}]})
    );
    game.send(json!({"t":"voice-join","crew":"t1","room":"c0123456789abcdef"}))
        .await;
    assert_eq!(
        game.next_of("voice-result").await,
        json!({"t":"voice-result","act":"join","ok":true})
    );
    // Never a crew the player is not in.
    game.send(json!({"t":"voice-join","crew":"t9","room":"gt9"}))
        .await;
    assert_eq!(game.next_of("voice-result").await["reason"], "not-member");
    assert_eq!(
        *presses.lock().unwrap(),
        [VoiceAct::JoinCrew {
            crew: "t1".into(),
            room: Some("c0123456789abcdef".into()),
            new: false,
        }]
    );
    // The room emptied: the crew's "Genel" alone, and "Yeni oda" may show again.
    state.crews.clear();
    overlay.set_voice(&state, false);
    let crews = game.next_of("voice-crews").await;
    assert_eq!(
        crews["crews"][0]["rooms"],
        json!([{"id": "gt1", "general": true}])
    );
    assert_eq!(crews["crews"][0]["add"], true);
    overlay.stop(ByeReason::LauncherExit).await;
}

#[tokio::test]
async fn friend_requests_and_the_status_switcher_from_the_game() {
    use serde_json::json;

    let mut v = people2_view();
    v.incoming.push(pl_social::RequestView {
        id: "r-kaan".into(),
        name: "Kaan_07".into(),
        username: "kaan".into(),
        avatar: "discord".into(),
        avatar_url: None,
        marks: Vec::new(),
        discord_id: None,
        sent_at: 2,
    });
    let social = FakeSocial::new(v);
    let overlay = Overlay::new(OverlayConfig::default());
    let changes = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&changes);
    overlay.on_people(move |change| sink.lock().unwrap().push(change));
    let endpoint = overlay.start(social.clone(), "t").await.unwrap();

    // An older mod (OVL-UX3's menu): no requests in its lists, and its `request` and `status`
    // do nothing.
    let mut old = MockMod::connect_with(&endpoint, &["people", "people2", "people3"]).await;
    let welcome = old.next_of("welcome").await;
    assert!(!lists(&welcome, "people4"));
    assert!(old.next_of("lists").await.get("requests").is_none());
    old.next_of("snapshot").await;
    old.send(json!({"t":"request","id":"r-kaan","accept":true}))
        .await;
    old.send(json!({"t":"status","status":"dnd"})).await;
    old.send(json!({"t":"open-conv","conv":"d:me:f-ayse"}))
        .await;
    assert_eq!(old.next().await.unwrap()["t"], "history", "nothing first");
    assert!(social.calls().accepted.is_empty());
    assert!(changes.lock().unwrap().is_empty());
    drop(old);

    let mut game =
        MockMod::connect_with(&endpoint, &["people", "people2", "people3", "people4"]).await;
    let welcome = game.next_of("welcome").await;
    assert!(lists(&welcome, "people4") && !lists(&welcome, "next"));
    let lists_frame = game.next_of("lists").await;
    assert_eq!(
        lists_frame["requests"],
        json!([{"id":"u-cem","name":"Cem"},{"id":"r-kaan","name":"Kaan_07"}])
    );
    game.next_of("snapshot").await;

    // "Kabul et" and "Reddet": the friends service hears them, the mod how they went.
    game.send(json!({"t":"request","id":"r-kaan","accept":true}))
        .await;
    assert_eq!(
        game.next_of("friend-result").await,
        json!({"t":"friend-result","friend":"r-kaan","action":"accept","ok":true})
    );
    game.send(json!({"t":"request","id":"u-cem","accept":false}))
        .await;
    assert_eq!(
        game.next_of("friend-result").await,
        json!({"t":"friend-result","friend":"u-cem","action":"decline","ok":true})
    );
    // Someone who never asked: refused at once, nothing asked of the service.
    game.send(json!({"t":"request","id":"x-bad","accept":true}))
        .await;
    assert_eq!(
        game.next_of("friend-result").await,
        json!({"t":"friend-result","friend":"x-bad","action":"accept","ok":false,"reason":"failed"})
    );
    assert_eq!(social.calls().accepted, ["r-kaan"]);
    assert_eq!(social.calls().declined, ["u-cem"]);

    // The status switcher: the page changes it; without SOC-NEXT no duration goes along.
    game.send(json!({"t":"status","status":"dnd","for":"hour"}))
        .await;
    game.send(json!({"t":"status","status":"away"})).await;
    // Both are taken before the switch below (the socket and the hub's channel race otherwise).
    game.send(json!({"t":"open-conv","conv":"d:me:f-ayse"}))
        .await;
    game.next_of("history").await;
    overlay.configure(OverlayConfig {
        next: Some(crate::SocNextPrefs::default()),
        ..OverlayConfig::default()
    });
    assert!(lists(&game.next_of("welcome").await, "next"));
    game.send(json!({"t":"status","status":"invisible","for":"morning"}))
        .await;
    game.send(json!({"t":"status","status":"online","for":"hour"}))
        .await;
    game.send(json!({"t":"open-conv","conv":"d:me:f-ayse"}))
        .await;
    game.next_of("history").await;
    assert_eq!(
        changes.lock().unwrap().as_slice(),
        [
            crate::PeopleChange::Status {
                status: "dnd".into(),
                preset: None
            },
            crate::PeopleChange::Status {
                status: "invisible".into(),
                preset: Some("morning".into())
            },
            crate::PeopleChange::Status {
                status: "online".into(),
                preset: None
            },
        ]
    );
}

/// A 64 × 64 skin, grey, for the pictures' fetch.
fn skin_png() -> Vec<u8> {
    use image::ImageEncoder;
    let skin = image::RgbaImage::from_pixel(64, 64, image::Rgba([90, 90, 90, 255]));
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(std::io::Cursor::new(&mut out))
        .write_image(skin.as_raw(), 64, 64, image::ExtendedColorType::Rgba8)
        .unwrap();
    out
}

#[tokio::test]
async fn faces_get_the_launchers_pictures_and_their_changes() {
    use base64::Engine;
    use serde_json::json;

    let mut v = view();
    // Ayşe: a preset; Can: a skin's head; Zeynep: a photo the fetch cannot have; Mert: Discord's
    // stand-in (the letter).
    v.friends[0].avatar = "preset:fox".into();
    v.friends[1].avatar = format!("minecraft:{}", "a".repeat(64));
    v.friends[2].avatar_url = Some("https://cdn.discordapp.com/avatars/9/zz.png?size=128".into());
    v.friends[3].avatar_url = Some("https://cdn.discordapp.com/embed/avatars/1.png".into());
    // The player: a preset too (their own row in a voice room asks as `@me`); their row in the crew's member list
    // still shows the letter they had, and their own card wins.
    v.me.as_mut().unwrap().avatar = "preset:wolf".into();
    assert_eq!(v.crews[0].members[0].id, "me");
    let social = FakeSocial::new(v.clone());
    let overlay = Overlay::new(OverlayConfig::default());
    let fetched = Arc::new(Mutex::new(Vec::<String>::new()));
    let seen = Arc::clone(&fetched);
    overlay.on_pictures(move |url: String| {
        seen.lock().unwrap().push(url.clone());
        async move { url.contains("textures.minecraft.net").then(skin_png) }
    });
    let endpoint = overlay.start(social.clone(), "t").await.unwrap();

    // An older mod: its `avatar-want` is not heard.
    let mut old =
        MockMod::connect_with(&endpoint, &["people", "people2", "people3", "people4"]).await;
    old.next_of("snapshot").await;
    old.send(json!({"t":"avatar-want","ids":["f-ayse"]})).await;
    old.send(json!({"t":"open-conv","conv":"d:me:f-ayse"}))
        .await;
    loop {
        let frame = old.next().await.expect("the bridge closed");
        assert_ne!(frame["t"], "avatar", "{frame}");
        if frame["t"] == "history" {
            break;
        }
    }
    drop(old);

    let mut game = MockMod::connect_with(
        &endpoint,
        &["people", "people2", "people3", "people4", "avatars"],
    )
    .await;
    game.next_of("snapshot").await;
    game.send(
        json!({"t":"avatar-want","ids":["f-ayse","f-can","f-zey","f-mert","x-nobody","","@me"]}),
    )
    .await;
    let mut answers = std::collections::HashMap::new();
    while answers.len() < 6 {
        let frame = game.next_of("avatar").await;
        answers.insert(frame["id"].as_str().unwrap().to_owned(), frame);
    }
    let picture = |frame: &serde_json::Value| {
        let png = base64::engine::general_purpose::STANDARD
            .decode(frame["png"].as_str().expect("a picture"))
            .unwrap();
        let face = image::load_from_memory(&png).unwrap().to_rgba8();
        (face.width(), face.height())
    };
    // The presets and the skin's head come as pictures, the faces' size.
    assert_eq!(picture(&answers["f-ayse"]), (64, 64));
    assert_eq!(picture(&answers["f-can"]), (64, 64));
    assert_eq!(picture(&answers["@me"]), (64, 64));
    // The photo that could not be had keeps the letter for now, with its version; the stand-in and
    // someone the launcher does not know have none.
    assert!(answers["f-zey"].get("png").is_none());
    assert_eq!(answers["f-zey"]["v"].as_str().unwrap().len(), 16);
    for id in ["f-mert", "x-nobody"] {
        assert_eq!(answers[id]["v"], "-", "{id}");
        assert!(answers[id].get("png").is_none(), "{id}");
    }
    // Only the skin and the photo went to the network, the photo at the faces' size.
    let mut asked = fetched.lock().unwrap().clone();
    asked.sort();
    assert_eq!(
        asked,
        [
            "https://cdn.discordapp.com/avatars/9/zz.png?size=64".to_owned(),
            format!("https://textures.minecraft.net/texture/{}", "a".repeat(64)),
        ]
    );
    let newest = answers
        .values()
        .map(|frame| frame["n"].as_u64().unwrap())
        .max()
        .unwrap();

    // Asked again (the mod let it go): the same picture, from the launcher's cache.
    game.send(json!({"t":"avatar-want","ids":["f-can"]})).await;
    let again = game.next_of("avatar").await;
    assert_eq!(again["id"], "f-can");
    assert_eq!(again["v"], answers["f-can"]["v"]);
    assert!(again["n"].as_u64().unwrap() > newest);
    assert_eq!(fetched.lock().unwrap().len(), 2);

    // Ayşe picks another picture: the mod hears it by itself, nobody else's.
    let mut changed = v.clone();
    changed.friends[0].avatar = "preset:owl".into();
    overlay.on_social(SocialUpdate::View(Box::new(changed)));
    let told = game.next_of("avatar").await;
    assert_eq!(told["id"], "f-ayse");
    assert_ne!(told["v"], answers["f-ayse"]["v"]);
    assert_eq!(picture(&told), (64, 64));
    game.send(json!({"t":"open-conv","conv":"d:me:f-ayse"}))
        .await;
    loop {
        let frame = game.next().await.expect("the bridge closed");
        assert_ne!(frame["t"], "avatar", "{frame}");
        if frame["t"] == "history" {
            break;
        }
    }
}

/// A cape's picture for the capes' tests (the bridge never looks inside).
fn cape(sha: &str, png: &[u8]) -> crate::Cape {
    crate::Cape {
        sha: sha.into(),
        png: png.into(),
    }
}

#[tokio::test]
async fn crew_capes_reach_the_game_while_the_launchers_switch_is_on() {
    use serde_json::json;

    let blue = "00000000000000aa";
    let overlay = Overlay::new(OverlayConfig::default());
    let asked = Arc::new(Mutex::new(Vec::<Vec<String>>::new()));
    let worn = Arc::new(Mutex::new(std::collections::HashMap::from([
        ("Ayse_".to_owned(), cape(blue, b"abc")),
        ("Can".to_owned(), cape(blue, b"abc")),
    ])));
    let (seen, list) = (Arc::clone(&asked), Arc::clone(&worn));
    overlay.on_capes(move |names: Vec<String>| {
        seen.lock().unwrap().push(names);
        let list = list.lock().unwrap().clone();
        async move { list }
    });
    let social = FakeSocial::new(view());
    let endpoint = overlay.start(social, "t").await.unwrap();

    // The switch is off: the welcome does not say it and nothing is asked.
    let mut game = MockMod::connect_with(&endpoint, &["capes"]).await;
    let welcome = game.next_of("welcome").await;
    assert!(
        !welcome["features"]
            .as_array()
            .unwrap()
            .contains(&json!("capes"))
    );
    game.send(json!({"t":"cape-who","names":["Ayse_"]})).await;
    // Answered after that one was read.
    game.send(json!({"t":"open-conv","conv":"d:me:f-ayse"}))
        .await;
    game.next_of("history").await;

    // It goes on during the game: greeted again with it.
    overlay.set_capes(true);
    let welcome = loop {
        let welcome = game.next_of("welcome").await;
        if welcome["features"]
            .as_array()
            .unwrap()
            .contains(&json!("capes"))
        {
            break welcome;
        }
    };
    assert!(
        welcome["features"]
            .as_array()
            .unwrap()
            .contains(&json!("friends"))
    );
    game.send(json!({"t":"cape-who","names":["Ayse_","Mert"]}))
        .await;
    assert_eq!(
        game.next_of("capes").await,
        json!({"t":"capes","who":{"Ayse_":blue,"Mert":null},"art":{blue:"YWJj"}})
    );
    // The same picture on another player: only its name.
    game.send(json!({"t":"cape-who","names":["Can"]})).await;
    assert_eq!(
        game.next_of("capes").await,
        json!({"t":"capes","who":{"Can":blue},"art":{}})
    );
    assert_eq!(*asked.lock().unwrap(), [vec!["Ayse_", "Mert"], vec!["Can"]]);

    // The crew's leader took the cape off: the mod is told to ask again.
    worn.lock().unwrap().remove("Ayse_");
    overlay.capes_changed();
    assert_eq!(game.next_of("capes-new").await, json!({"t":"capes-new"}));
    game.send(json!({"t":"cape-who","names":["Ayse_"]})).await;
    assert_eq!(
        game.next_of("capes").await,
        json!({"t":"capes","who":{"Ayse_":null},"art":{}})
    );

    // Off: dropped at once, and the next welcome does not say it.
    overlay.set_capes(false);
    assert_eq!(game.next_of("capes-off").await, json!({"t":"capes-off"}));
    let welcome = game.next_of("welcome").await;
    assert!(
        !welcome["features"]
            .as_array()
            .unwrap()
            .contains(&json!("capes"))
    );
    // On again: the mod dropped the picture, so it goes again. A new connection has none either.
    overlay.set_capes(true);
    game.next_of("welcome").await;
    game.send(json!({"t":"cape-who","names":["Can"]})).await;
    assert_eq!(game.next_of("capes").await["art"], json!({blue:"YWJj"}));
    let mut again = MockMod::connect_with(&endpoint, &["capes"]).await;
    again.next_of("welcome").await;
    again.send(json!({"t":"cape-who","names":["Can"]})).await;
    assert_eq!(again.next_of("capes").await["art"], json!({blue:"YWJj"}));
}

#[tokio::test]
async fn crew_capes_need_no_account_and_no_panel_but_a_mod_that_knows_them() {
    use serde_json::json;

    let blue = "00000000000000aa";
    let overlay = Overlay::new(OverlayConfig::default());
    overlay.set_capes(true);
    overlay.on_capes(move |names: Vec<String>| async move {
        names
            .into_iter()
            .map(|name| (name, cape(blue, b"abc")))
            .collect()
    });
    let mut signed_out = view();
    signed_out.me = None;
    let social = FakeSocial::new(signed_out);
    let endpoint = overlay.start(social, "t").await.unwrap();

    // An older mod hears nothing of them.
    let mut old = MockMod::connect_with(&endpoint, &["people"]).await;
    assert_eq!(old.next_of("welcome").await["features"], json!([]));
    old.send(json!({"t":"cape-who","names":["Can"]})).await;
    overlay.capes_changed();
    old.send(json!({"t":"open-conv","conv":"d:me:f-ayse"}))
        .await;
    loop {
        let frame = old.next().await.expect("the bridge closed");
        assert!(
            !frame["t"].as_str().unwrap().starts_with("capes"),
            "{frame}"
        );
        if frame["t"] == "history" {
            break;
        }
    }
    drop(old);

    // Signed out, with the emoji picker alone: the capes still come.
    let mut picker = MockMod::connect_with(&endpoint, &["emoji", "panel-off", "capes"]).await;
    assert_eq!(
        picker.next_of("welcome").await["features"],
        json!(["capes"])
    );
    picker.send(json!({"t":"cape-who","names":["Can"]})).await;
    assert_eq!(
        picker.next_of("capes").await,
        json!({"t":"capes","who":{"Can":blue},"art":{blue:"YWJj"}})
    );
    overlay.set_capes(false);
    assert_eq!(picker.next_of("capes-off").await, json!({"t":"capes-off"}));
}

/// OVL-SOC2: a view with everything the friends page's, crews' and plans' management shows.
fn soc2_view() -> SocialView {
    let mut v = people2_view();
    v.me.as_mut().unwrap().friend_code = "PRJ-ABCD-2345".into();
    v.outgoing.push(pl_social::RequestView {
        id: "u-sent".into(),
        name: "BlokUstasi".into(),
        username: "blok".into(),
        avatar: "discord".into(),
        avatar_url: None,
        marks: Vec::new(),
        discord_id: None,
        sent_at: 3,
    });
    let profile = |id: &str, name: &str| pl_social::ProfileView {
        id: id.into(),
        name: name.into(),
        username: name.to_lowercase(),
        avatar: "discord".into(),
        avatar_url: None,
        marks: Vec::new(),
        discord_id: None,
    };
    v.blocked.push(profile("u-blocked", "KotuOyuncu"));
    v.team_invites.push(pl_social::TeamInviteView {
        team_id: "t9".into(),
        name: "Akıncılar".into(),
        tag: "AKN".into(),
        emblem: "e1".into(),
        color: "c1".into(),
        frame: "f1".into(),
        motto: String::new(),
        members: 4,
        max_members: Some(100),
        from: profile("f-mert", "Mert"),
        sent_at: 5,
    });
    v.crews[0].requests.push(pl_social::JoinRequestView {
        id: "u-ask".into(),
        name: "YeniGelen".into(),
        username: "yeni".into(),
        avatar: "discord".into(),
        avatar_url: None,
        marks: Vec::new(),
        discord_id: None,
        sent_at: 6,
        via: None,
        via_name: None,
    });
    v.team_features.push("plans".into());
    v.team_features.push("planNotes".into());
    v.call_place = pl_social::CallPlace::Ok;
    v.calls.clear();
    let now = now_secs();
    v.plans.push(pl_social::PlanView {
        id: "p1".into(),
        crew: v.crews[0].id.clone(),
        by: "f-ayse".into(),
        by_name: Some("Ayşe".into()),
        mine: false,
        can_cancel: false,
        at: now + 3600,
        starts_at: now + 3600,
        ends_at: now + 3 * 3600,
        created_at: now,
        answers: vec![pl_social::PlanAnswerView {
            id: "f-ayse".into(),
            answer: pl_social::PlanAnswer::Yes,
        }],
        my_answer: None,
        note: Some("Bedwars".into()),
        can_write_note: false,
        can_clear_note: false,
    });
    v
}

/// CREW-PLUS: the player's own plan templates reach a mod that shows plans (checked again, only
/// while they may plan somewhere), and a friend's game session start rides on the friend frame.
#[tokio::test]
async fn plan_templates_and_play_time_reach_the_game() {
    use crate::protocol::PlanTemplate;
    use serde_json::json;

    let mut view = soc2_view();
    let since = now_secs() - 1_500;
    let ayse = view.friends.iter_mut().find(|f| f.id == "f-ayse").unwrap();
    ayse.playing_since = Some(since);
    // An offline friend never carries one (the service sends none; a stale one is not shown).
    let can = view.friends.iter_mut().find(|f| f.id == "f-can").unwrap();
    can.playing_since = Some(since);
    let social = FakeSocial::new(view);
    let template = |name: &str, day: &str, time: u16, note: &str| PlanTemplate {
        name: name.into(),
        day: day.into(),
        time,
        note: note.into(),
    };
    let overlay = Overlay::new(OverlayConfig {
        plan_templates: vec![
            template("  Ada   turu ", "sat", 15 * 60, "Sesliye  gelin"),
            template("Gece", "today", 21 * 60 + 30, ""),
            template("Bozuk", "someday", 21 * 60, ""),
            template("Yamuk", "fri", 21 * 60 + 10, ""),
        ],
        ..OverlayConfig::default()
    });
    let endpoint = overlay.start(social.clone(), "t").await.unwrap();

    // A mod from before plans: no templates at all.
    let mut old = MockMod::connect_with(&endpoint, &["people", "people2", "people3"]).await;
    old.next_of("welcome").await;
    assert!(old.next_of("lists").await.get("templates").is_none());
    drop(old);

    let mut game = MockMod::connect_with(&endpoint, SOC2).await;
    game.next_of("welcome").await;
    let l = game.next_of("lists").await;
    assert_eq!(
        l["templates"],
        json!([
            {"name":"Ada turu","day":"sat","time":900,"note":"Sesliye gelin"},
            {"name":"Gece","day":"today","time":1290,"note":""}
        ])
    );
    let snapshot = game.next_of("snapshot").await;
    let friend = |id: &str| {
        snapshot["friends"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["id"] == id)
            .cloned()
            .unwrap()
    };
    assert_eq!(friend("f-ayse")["since"], json!(since * 1000));
    assert!(friend("f-can").get("since").is_none());
    assert!(friend("f-mert").get("since").is_none());

    // The page drops them: the next lists has none.
    overlay.configure(OverlayConfig::default());
    let l = game.next_of("lists").await;
    assert!(l.get("templates").is_none());
}

fn now_secs() -> i64 {
    i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
    )
    .unwrap()
}

const SOC2: &[&str] = &[
    "people", "people2", "people3", "people4", "people5", "crews2", "plans", "chat3", "cards2",
];

#[tokio::test]
async fn the_friends_page_crews_and_plans_are_managed_from_the_game() {
    use serde_json::json;

    let social = FakeSocial::new(soc2_view());
    let crew = social.view().crews[0].id.clone();
    let overlay = Overlay::new(OverlayConfig::default());
    let statuses = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&statuses);
    overlay.on_status(move |status| sink.lock().unwrap().push(status));
    let endpoint = overlay.start(social.clone(), "t").await.unwrap();

    // An older mod (OVL-SOC 2): no management in its lists or welcome, and its presses do nothing.
    let mut old =
        MockMod::connect_with(&endpoint, &["people", "people2", "people3", "people4"]).await;
    let welcome = old.next_of("welcome").await;
    assert!(!lists(&welcome, "people5") && !lists(&welcome, "cards2"));
    let old_lists = old.next_of("lists").await;
    for key in [
        "outgoing", "blocked", "code", "invites", "asks", "call", "plans",
    ] {
        assert!(old_lists.get(key).is_none(), "{key}");
    }
    old.next_of("snapshot").await;
    old.send(json!({"t":"cancel-request","id":"u-sent"})).await;
    old.send(json!({"t":"open-conv","conv":"d:me:f-ayse"}))
        .await;
    assert_eq!(old.next().await.unwrap()["t"], "history", "nothing first");
    assert!(social.calls().manages.is_empty());
    drop(old);

    let mut game = MockMod::connect_with(&endpoint, SOC2).await;
    let welcome = game.next_of("welcome").await;
    for feature in ["people5", "crews2", "plans", "chat3", "cards2"] {
        assert!(lists(&welcome, feature), "{feature}");
    }
    let l = game.next_of("lists").await;
    assert_eq!(l["outgoing"], json!([{"id":"u-sent","name":"BlokUstasi"}]));
    // The base view's own blocked player comes first.
    assert!(
        l["blocked"]
            .as_array()
            .unwrap()
            .iter()
            .any(|b| b["id"] == "u-blocked")
    );
    assert_eq!(l["code"], "PRJ-ABCD-2345");
    assert_eq!(
        l["invites"],
        json!([{"crew":"t9","name":"Akıncılar","from":"Mert","by":"f-mert","members":4}])
    );
    assert_eq!(l["asks"][0]["id"], "u-ask");
    assert_eq!(l["call"], "ok");
    assert_eq!(l["callers"], json!([crew]));
    assert_eq!(l["plans"][0]["id"], "p1");
    assert_eq!(l["plans"][0]["yes"], 1);
    assert_eq!(l["plans"][0]["note"], "Bedwars");
    assert_eq!(l["notes"], true);
    let prefs = game.next_of("prefs").await;
    assert_eq!(prefs["joinRequests"], true);
    game.next_of("snapshot").await;

    // "İsteği geri çek", "Engeli kaldır": the service hears them, the mod how they went.
    game.send(json!({"t":"cancel-request","id":"u-sent"})).await;
    assert_eq!(
        game.next_of("done").await,
        json!({"t":"done","act":"cancel-request","id":"u-sent","ok":true})
    );
    game.send(json!({"t":"unblock","id":"nobody"})).await;
    assert_eq!(
        game.next_of("done").await,
        json!({"t":"done","act":"unblock","id":"nobody","ok":false,"reason":"gone"})
    );

    // "Bul": a friend's code; a crew's invite link; something that is no code.
    social
        .calls()
        .managed
        .push_back(Ok(crate::Managed::Friend(Box::new(
            pl_social::LookupView {
                profile: profile_of("u-new", "YeniArkadas"),
                relation: pl_social::Relation::None,
                code: "PRJ-WXYZ-6789".into(),
            },
        ))));
    game.send(json!({"t":"find","code":"prj wxyz 6789"})).await;
    let found = game.next_of("found").await;
    assert_eq!(
        found,
        json!({"t":"found","code":"prj wxyz 6789","kind":"friend","id":"u-new","name":"YeniArkadas","relation":"none"})
    );
    game.send(json!({"t":"find","code":"bu bir kod değil"}))
        .await;
    assert_eq!(game.next_of("found").await["reason"], "invalid");
    // "İstek gönder": the request waits for them.
    social.calls().managed.push_back(Ok(crate::Managed::Queued));
    game.send(json!({"t":"add-code","code":"prj wxyz 6789"}))
        .await;
    assert_eq!(
        game.next_of("done").await,
        json!({"t":"done","act":"add-code","id":"prj wxyz 6789","ok":true,"queued":true})
    );

    // A crew invite and a join request answered.
    game.send(json!({"t":"crew-answer","crew":"t9","accept":true}))
        .await;
    assert_eq!(game.next_of("done").await["ok"], true);
    game.send(json!({"t":"crew-ask","crew":crew,"id":"u-ask","accept":false}))
        .await;
    assert_eq!(game.next_of("done").await["act"], "crew-ask");

    // "Ekibi çağır": the service says to wait.
    social
        .calls()
        .managed
        .push_back(Ok(crate::Managed::Call(pl_social::CallOutcome::Wait {
            seconds: 120,
        })));
    game.send(json!({"t":"crew-call","crew":crew})).await;
    assert_eq!(
        game.next_of("done").await,
        json!({"t":"done","act":"crew-call","id":crew,"ok":false,"reason":"wait","wait":120})
    );

    // A code nobody looked up here is acted on by nobody.
    game.send(json!({"t":"add-code","code":"PRJ-AAAA-BBBB"}))
        .await;
    assert_eq!(game.next_of("done").await["reason"], "gone");

    let manages = social.calls().manages.clone();
    assert_eq!(
        manages,
        [
            crate::Manage::CancelRequest("u-sent".into()),
            crate::Manage::Lookup("PRJ-WXYZ-6789".into()),
            crate::Manage::SendRequest("PRJ-WXYZ-6789".into()),
            crate::Manage::CrewInvite {
                crew: "t9".into(),
                accept: true
            },
            crate::Manage::CrewAsk {
                crew: crew.clone(),
                user: "u-ask".into(),
                accept: false
            },
            crate::Manage::CallCrew(crew.clone()),
        ]
    );

    // Until the mod says which cards it shows, the older four; then every kind it did not turn off.
    let first = statuses.lock().unwrap().last().cloned().unwrap();
    assert!(first.connected && !first.kinds.iter().any(|k| k == "friendOnline"));
    game.send(json!({"t":"cards","off":[]})).await;
    game.send(json!({"t":"open-conv","conv":"d:me:f-ayse"}))
        .await;
    game.next_of("history").await;
    // The card kinds turned off in the game: the page shows its own notifications for them.
    let before = statuses.lock().unwrap().last().cloned().unwrap();
    assert!(before.connected && before.kinds.iter().any(|k| k == "friendOnline"));
    assert!(before.kinds.iter().any(|k| k == "teamInvite"));
    game.send(json!({"t":"cards","off":["online","message","nonsense"]}))
        .await;
    game.send(json!({"t":"open-conv","conv":"d:me:f-ayse"}))
        .await;
    game.next_of("history").await;
    let after = statuses.lock().unwrap().last().cloned().unwrap();
    assert!(
        !after
            .kinds
            .iter()
            .any(|k| k == "friendOnline" || k == "chatMessage")
    );
    assert!(
        after
            .kinds
            .iter()
            .any(|k| k == "crewCall" && after.connected)
    );
    assert_eq!(overlay.shown_kinds(), after.kinds);
    overlay.stop(ByeReason::LauncherExit).await;
}

fn profile_of(id: &str, name: &str) -> pl_social::ProfileView {
    pl_social::ProfileView {
        id: id.into(),
        name: name.into(),
        username: name.to_lowercase(),
        avatar: "discord".into(),
        avatar_url: None,
        marks: Vec::new(),
        discord_id: None,
    }
}

#[tokio::test]
async fn new_cards_reach_a_mod_that_draws_them_and_the_switches_go_to_the_page() {
    use serde_json::json;

    let social = FakeSocial::new(soc2_view());
    let overlay = Overlay::new(OverlayConfig::default());
    let changes = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&changes);
    overlay.on_people(move |change| sink.lock().unwrap().push(change));
    let endpoint = overlay.start(social.clone(), "t").await.unwrap();
    let mut game = MockMod::connect_with(&endpoint, SOC2).await;
    game.next_of("snapshot").await;

    // A plan answered; a plan at a time that is no quarter of an hour never reaches the service.
    let crew = social.view().crews[0].id.clone();
    game.send(json!({"t":"plan-answer","plan":"p1","answer":"maybe"}))
        .await;
    assert_eq!(game.next_of("done").await["ok"], true);
    let quarter = (now_secs() + 7200) / 900 * 900;
    game.send(json!({"t":"plan-make","crew":crew,"at":quarter + 1,"note":"x"}))
        .await;
    assert_eq!(game.next_of("done").await["reason"], "time");
    game.send(json!({"t":"plan-make","crew":crew,"at":quarter,"note":"  Bedwars   sesli  "}))
        .await;
    assert_eq!(game.next_of("done").await["ok"], true);
    assert_eq!(
        social.calls().manages.clone(),
        [
            crate::Manage::AnswerPlan {
                plan: "p1".into(),
                answer: pl_social::PlanAnswer::Maybe
            },
            crate::Manage::MakePlan {
                crew: crew.clone(),
                at: quarter,
                note: Some("Bedwars sesli".into())
            },
        ]
    );

    // A friend request and a crew invite become cards of their own.
    overlay.on_social(SocialUpdate::Notice(SocialNotice::Request {
        request: pl_social::RequestView {
            id: "u-new".into(),
            name: "YeniArkadas".into(),
            username: "yeni".into(),
            avatar: "discord".into(),
            avatar_url: None,
            marks: Vec::new(),
            discord_id: None,
            sent_at: 9,
        },
    }));
    let card = game.next_of("toast").await;
    assert_eq!(
        (
            card["kind"].as_str(),
            card["title"].as_str(),
            card["by"].as_str()
        ),
        (Some("request"), Some("YeniArkadas"), Some("u-new"))
    );
    let view = social.view();
    overlay.on_social(SocialUpdate::Notice(SocialNotice::TeamInvite {
        invite: Box::new(view.team_invites[0].clone()),
    }));
    let card = game.next_of("toast").await;
    assert_eq!(
        (
            card["kind"].as_str(),
            card["title"].as_str(),
            card["crew"].as_str()
        ),
        (Some("crew-invite"), Some("Mert"), Some("Akıncılar"))
    );
    // A new plan: its crew's chat and its time.
    overlay.on_social(SocialUpdate::Notice(SocialNotice::CrewPlan {
        plan: Box::new(view.plans[0].clone()),
    }));
    let card = game.next_of("toast").await;
    assert_eq!(card["kind"], "plan");
    assert_eq!(card["at"], view.plans[0].at * 1000);
    assert_eq!(card["body"], "Bedwars");

    // Join requests turned off in the overlay's settings: the page keeps it; no card for the next.
    game.send(json!({"t":"notify-set","key":"joinRequests","on":false}))
        .await;
    assert_eq!(game.next_of("prefs").await["joinRequests"], false);
    assert_eq!(
        changes.lock().unwrap().clone(),
        [crate::PeopleChange::Notify {
            key: "joinRequests".into(),
            on: false
        }]
    );
    overlay.on_social(SocialUpdate::Notice(SocialNotice::JoinRequest {
        crew: view.crews[0].id.clone(),
        request: view.crews[0].requests[0].clone(),
    }));
    // A friend online still makes one: the next card is that, not the join request.
    overlay.on_social(SocialUpdate::Notice(SocialNotice::FriendOnline {
        id: "f-ayse".into(),
    }));
    overlay.configure(OverlayConfig {
        notify: crate::policy::NotifyPrefs {
            favorites: vec!["f-ayse".into()],
            join_requests: false,
            ..crate::policy::NotifyPrefs::default()
        },
        ..OverlayConfig::default()
    });
    overlay.on_social(SocialUpdate::Notice(SocialNotice::FriendOnline {
        id: "f-ayse".into(),
    }));
    let card = game.next_of("toast").await;
    assert_eq!(
        (card["kind"].as_str(), card["key"].as_str()),
        (Some("online"), Some("online:f-ayse"))
    );
    // The same friend again within ten minutes: no second card.
    overlay.on_social(SocialUpdate::Notice(SocialNotice::FriendOnline {
        id: "f-ayse".into(),
    }));
    game.send(json!({"t":"open-conv","conv":"d:me:f-ayse"}))
        .await;
    loop {
        let frame = game.next().await.unwrap();
        assert_ne!(frame["t"], "toast", "{frame}");
        if frame["t"] == "history" {
            break;
        }
    }
    overlay.stop(ByeReason::LauncherExit).await;
}

// --- the voice room's own chat (SQOL-O) ----------------------------------------------------------

#[tokio::test]
async fn the_rooms_own_chat_reaches_a_mod_that_shows_it_and_its_requests_reach_the_launcher() {
    use pl_social::ReportReason;
    use pl_voice::rchat::{RoomChatError, RoomChatMsg, RoomChatSend, VoiceChatEvent};
    use serde_json::json;

    use crate::rchat::{RoomChatAct, answer_of};

    const ROOM: &str = "f0123456789abcdef";
    const CONV: &str = "v:f0123456789abcdef";
    fn msg(id: &str, from: &str, text: &str) -> RoomChatMsg {
        RoomChatMsg {
            id: id.into(),
            from: from.into(),
            at: now_ms(),
            text: Some(text.into()),
            sticker: None,
        }
    }
    fn said(id: &str, from: &str, text: &str) -> VoiceChatEvent {
        VoiceChatEvent::Msg {
            room: ROOM.into(),
            msg: msg(id, from, text),
        }
    }

    let social = FakeSocial::new(view());
    let overlay = Overlay::new(OverlayConfig::default());
    let acts: Arc<Mutex<Vec<RoomChatAct>>> = Arc::new(Mutex::new(Vec::new()));
    let (sink, hub) = (Arc::clone(&acts), overlay.clone());
    overlay.on_room_chat(move |act| {
        sink.lock().unwrap().push(act.clone());
        let answer = match act {
            RoomChatAct::Send { .. } => {
                // The room's answer carries the message itself: the launcher tells it first.
                hub.room_chat(&said("100", "me", "selam"));
                RoomChatSend::Sent {
                    id: "100".into(),
                    at: 1,
                }
            }
            RoomChatAct::Delete { .. } => answer_of(None),
            RoomChatAct::Report { .. } => answer_of(Some(RoomChatError::RateLimited)),
        };
        Box::pin(std::future::ready(answer))
    });
    // A room of four with its chat; the launcher held a message before the game started.
    let mut state = voice_room();
    state.room.as_mut().unwrap().chat = true;
    overlay.set_voice(&state, false);
    overlay.room_chat(&VoiceChatEvent::Log {
        room: ROOM.into(),
        msgs: vec![msg("1", "u-cem", "selam herkese")],
    });
    let endpoint = overlay.start(social, "t").await.unwrap();

    // A mod without `rchat` hears nothing of it.
    let mut old = MockMod::connect_with(&endpoint, &["people", "voice"]).await;
    old.next_of("voice").await;
    old.send(json!({"t":"open-conv","conv":"d:me:f-ayse"}))
        .await;
    loop {
        let frame = old.next().await.expect("the bridge closed");
        assert_ne!(frame["t"], "room-chat", "an older mod heard {frame}");
        if frame["t"] == "history" {
            break;
        }
    }
    drop(old);

    let mut game = MockMod::connect_with(&endpoint, &["people", "voice", "rchat"]).await;
    assert_eq!(
        game.next_of("room-chat").await,
        json!({"t":"room-chat","conv":CONV})
    );
    // The chip opens: the room's whole log, its senders named as the lists know them.
    game.send(json!({"t":"open-conv","conv":CONV})).await;
    let history = game.next_of("history").await;
    assert_eq!(history["conv"], CONV);
    let first = &history["msgs"][0];
    assert_eq!(
        (
            first["from"].as_str(),
            first["by"].as_str(),
            first["text"].as_str()
        ),
        (Some("Cem"), Some("u-cem"), Some("selam herkese"))
    );
    // While the chip is on screen a message is only shown: nothing unread, no card.
    overlay.room_chat(&said("2", "u-zz", "hey"));
    let shown = game.next().await.unwrap();
    assert_eq!(
        (
            shown["t"].as_str(),
            shown["conv"].as_str(),
            shown["from"].as_str()
        ),
        (Some("msg"), Some(CONV), Some("Biri"))
    );
    // Another conversation on screen: they count, and one card comes for them after a moment.
    game.send(json!({"t":"open-conv","conv":"d:me:f-ayse"}))
        .await;
    game.next_of("history").await;
    overlay.room_chat(&said("3", "u-cem", "naber"));
    overlay.room_chat(&said("4", "u-cem", "orada mısın"));
    assert_eq!(game.next_of("room-chat").await["unread"], 1);
    assert_eq!(game.next_of("room-chat").await["unread"], 2);
    let card = game.next_of("toast").await;
    assert_eq!(
        (
            card["key"].as_str(),
            card["conv"].as_str(),
            card["title"].as_str(),
            card["body"].as_str(),
            card["by"].as_str()
        ),
        (
            Some("room:f0123456789abcdef"),
            Some(CONV),
            Some("Cem"),
            Some("orada mısın"),
            Some("u-cem")
        )
    );
    // The player's own message lands on its line, whichever comes first.
    game.send(json!({"t":"send","cid":"c1","conv":CONV,"text":"selam"}))
        .await;
    let sent = game.next_of("sent").await;
    assert_eq!(
        (sent["cid"].as_str(), sent["id"].as_str()),
        (Some("c1"), Some("100"))
    );
    let mine = game.next_of("msg").await;
    assert_eq!(
        (
            mine["id"].as_str(),
            mine["cid"].as_str(),
            mine["mine"].as_bool()
        ),
        (Some("100"), Some("c1"), Some(true))
    );
    // "Sil" on the player's own message; on someone else's it goes nowhere.
    game.send(json!({"t":"room-delete","conv":CONV,"id":"100"}))
        .await;
    assert_eq!(
        game.next_of("done").await,
        json!({"t":"done","act":"room-delete","id":"100","ok":true})
    );
    game.send(json!({"t":"room-delete","conv":CONV,"id":"3"}))
        .await;
    assert_eq!(
        game.next_of("done").await,
        json!({"t":"done","act":"room-delete","id":"3","ok":false,"reason":"gone"})
    );
    // "Rapor Et" on someone else's: a message's reason, the note as the launcher keeps it.
    game.send(
        json!({"t":"room-report","conv":CONV,"id":"3","reason":"spam","note":"  çok   spam "}),
    )
    .await;
    assert_eq!(
        game.next_of("done").await,
        json!({"t":"done","act":"room-report","id":"3","ok":false,"reason":"rate"})
    );
    game.send(json!({"t":"room-report","conv":CONV,"id":"3","reason":"name"}))
        .await;
    assert_eq!(game.next_of("done").await["reason"], "failed");
    assert_eq!(
        *acts.lock().unwrap(),
        [
            RoomChatAct::Send {
                room: ROOM.into(),
                text: Some("selam".into()),
                sticker: None,
            },
            RoomChatAct::Delete {
                room: ROOM.into(),
                id: "100".into(),
            },
            RoomChatAct::Report {
                room: ROOM.into(),
                id: "3".into(),
                reason: ReportReason::Spam,
                note: Some("çok spam".into()),
            },
        ]
    );
    // A friend room of two with a friend: their direct messages stand in, the chip goes.
    let mut two = voice_room();
    let room = two.room.as_mut().unwrap();
    room.people.truncate(1);
    room.chat = true;
    overlay.set_voice(&two, false);
    assert_eq!(game.next_of("room-chat").await, json!({"t":"room-chat"}));
    // Someone else writes in the room meanwhile: its own chat shows for the rest of the stay.
    overlay.room_chat(&said("5", "f-ayse", "buradayım"));
    assert_eq!(
        game.next_of("room-chat").await,
        json!({"t":"room-chat","conv":CONV})
    );
    overlay.stop(ByeReason::LauncherExit).await;
}

/// SQOL-O: a text field in the game keeps the launcher's single-key voice shortcuts quiet while it
/// has the keyboard, as the launcher's own fields do (`voice_typing`).
#[tokio::test]
async fn a_text_field_in_the_game_keeps_single_key_voice_shortcuts_quiet() {
    use serde_json::json;

    let social = FakeSocial::new(view());
    let overlay = Overlay::new(OverlayConfig::default());
    let endpoint = overlay.start(social, "t").await.unwrap();

    // An older mod is never asked, and its word goes nowhere.
    let mut old = MockMod::connect_with(&endpoint, &["people"]).await;
    old.send(json!({"t":"text-focus","on":true})).await;
    old.send(json!({"t":"open-conv","conv":"d:me:f-ayse"}))
        .await;
    loop {
        let frame = old.next().await.expect("the bridge closed");
        assert_ne!(frame["t"], "keys-guard", "an older mod was asked");
        if frame["t"] == "history" {
            break;
        }
    }
    assert!(!overlay.game_typing());
    drop(old);

    let mut game = MockMod::connect_with(&endpoint, &["people", "text-focus"]).await;
    assert_eq!(
        game.next_of("keys-guard").await,
        serde_json::json!({"t":"keys-guard"})
    );
    game.send(json!({"t":"text-focus","on":true})).await;
    eventually("the chat's field has the keyboard", || {
        overlay.game_typing()
    })
    .await;
    game.send(json!({"t":"text-focus","on":false})).await;
    eventually("it let go", || !overlay.game_typing()).await;
    game.send(json!({"t":"text-focus","on":true})).await;
    eventually("it has it again", || overlay.game_typing()).await;
    // The game going away takes it with it (a lost "off" never leaves the shortcuts dead).
    drop(game);
    eventually("the connection's end ends it", || !overlay.game_typing()).await;
    overlay.stop(ByeReason::LauncherExit).await;
}
