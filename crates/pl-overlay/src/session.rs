//! One game's overlay session: the bridge's live connection, fed from the friends feature.
//!
//! An actor task owns everything a session knows (the newest view, what the mod was told, the
//! panel's messages on their way) and waits on two channels: what the friends feature says
//! ([`Msg`], forwarded by [`crate::Overlay`]) and what the bridge says ([`BridgeEvent`]). It never
//! waits on the network itself: answering a call, reacting and asking for a link's card run in
//! tasks of their own.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use pl_content::{ChatEmojis, SubServer};
use pl_lang::Lang;
use pl_social::{
    CallAnswer as SocialAnswer, ChatChangeView, ChatMessageView, ChatPage, ChatRejection,
    ChatTypingView, ErrorCode, FriendGroup, GroupMember, InviteResult, McIntent, ReportReason,
    ReportTarget, SendOutcome, SocialError, SocialNotice, SocialService, SocialView,
    TEAM_FEATURE_ROLES, TeamRole,
};
use pl_voice::rchat::VoiceChatEvent;
use pl_voice::share::ShareNotice;
use pl_voice::view::{VoiceAnswer, VoiceNotice, VoiceRefusal, VoiceSpeaking, VoiceState};
use serde::Serialize;
use tokio::sync::{mpsc, oneshot};

use crate::OverlayConfig;
use crate::avatar::{Picture, Pictures};
use crate::capes::{self, CapesAnswer, CapesFn, CapesLink};
use crate::feed::{self, Listener, Mirror, Said, Scene, Sends};
use crate::host::{HostSignal, HostSink, WorldsShown};
use crate::protocol::{
    self, ByeReason, CallAnswer, FEATURE_AVATARS, FEATURE_CAPES, FEATURE_CONNECT, FEATURE_EMOJI,
    FEATURE_HOST, FEATURE_LANG, FEATURE_LINK, FEATURE_MARKS, FEATURE_PANEL_OFF, FEATURE_PEOPLE,
    FEATURE_PEOPLE2, FEATURE_PEOPLE3, FEATURE_PEOPLE4, FEATURE_RCHAT, FEATURE_TAGS,
    FEATURE_TEXT_FOCUS, FEATURE_VOICE, FEATURE_VOICE_ROOMS, FoundView, FriendAction, FriendRefusal,
    FromGame, MAX_MESSAGE_CHARS, ReactFailure, Secret, SendFailure, ToGame, ToastKind, ToastView,
};
use crate::rchat::{RoomChatAct, RoomChatFuture, RoomChatLink, RoomLog};
use crate::server::{BridgeEvent, ConnId, Control};
use crate::voice::{self, VoiceAct, VoiceFuture, VoiceMirror};

/// SQOL-O: the voice room's chat in the game (the "Oda" chip), a child with the session's fields.
#[path = "session_rchat.rs"]
mod room;
use room::RoomWake;

/// OVL-AVATARS: people one `avatar-want` names at most, and the people a connection keeps telling about at most
/// (past it the one asked about longest ago is let go: a change of theirs no longer comes by itself).
const MAX_AVATAR_WANT: usize = 32;
const MAX_AVATARS_TOLD: usize = 1024;
/// The player in `avatar-want` (the mod draws its own row in a voice room without the player's id; no user id has
/// an `@`).
const AVATAR_ME: &str = "@me";
/// `avatar-want`s heard in [`AVATAR_WANT_WINDOW`] at most: the mod sends one every half second at most (faces that
/// show meanwhile wait for the next), so only a broken one meets it; it asks again for what got no answer.
const MAX_AVATAR_WANTS: usize = 120;
const AVATAR_WANT_WINDOW: Duration = Duration::from_secs(60);

/// A picture's version as `avatar` says it, `-` for the letter.
fn avatar_version(picture: Option<&Picture>) -> String {
    picture.map_or_else(|| "-".to_owned(), Picture::version)
}

/// How long "Bağlan" waits for the game to say whether it switches servers.
pub const CONNECT_WAIT: Duration = Duration::from_secs(5);

/// SKIN1-O: a permit with less left than this is not handed out again: the server still has to
/// ask ProBot, wait for a free screen (up to 30 s) and give the player two minutes to answer.
const PERMIT_MARGIN_SECS: i64 = 5 * 60;
/// SKIN1-O: permits one game session opens at most (each lives 30 minutes; the service allows 20 a
/// day). Projects asks once a connection at most, so a session needs one or two.
const MAX_PERMITS: u32 = 6;
/// SKIN1-O: `link-want` is heard at most this often (a server asks once a connection; anything
/// faster is a stuck mod). The service is asked at most [`MAX_PERMITS`] times anyway.
const LINK_WANT_GAP: Duration = Duration::from_millis(250);

/// What asking the running game to join a server led to ([`crate::Overlay::connect_in_game`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum ConnectOutcome {
    /// The game is on its way to the server.
    Done,
    /// The overlay cannot do it now: start the game again as before. `reason`: `no-overlay` (no
    /// game, or no mod connected), `unsupported` (an older mod), `busy` (another one is on its
    /// way), `not-allowed` (not Projects nor an address shared now), `timeout` (no answer in 5 s),
    /// or the mod's own (`busy`, `refused`, …).
    Unavailable { reason: String },
}

impl ConnectOutcome {
    pub(crate) fn unavailable(reason: &str) -> Self {
        Self::Unavailable {
            reason: reason.to_owned(),
        }
    }
}

/// A mark the player changed on a friend from the game's person menu (OVL-UX2): the launcher's
/// page keeps these (its friend list's star and "Çevrimiçi olunca bildir"), so it hears them as
/// the `overlay-people` event and keeps them as its own buttons would.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PeopleChange {
    /// "Favorilere ekle" (`on`) or "Favorilerden çıkar".
    Favorite { friend: String, on: bool },
    /// "Çevrimiçi olunca bildir" on or off.
    Alert { friend: String, on: bool },
    /// OVL-SOC 2: the status switcher in the game's panel picked `status` (`online`, `dnd`,
    /// `invisible`): the page changes it as its own menu does; `preset` (SOC-NEXT on, `dnd` and
    /// `invisible` only): one of the crew mute's durations (`hour`, `eightHours`, `morning`,
    /// `forever`), for its timer.
    Status {
        status: String,
        preset: Option<String>,
    },
    /// OVL-SOC2: one of the friends notification switches changed in the overlay's settings
    /// (`favoritesOnline`, `favoritesProjects`, `crewCalls`, `crewChat`, `joinRequests`): the page
    /// keeps it as its own switch would.
    Notify { key: String, on: bool },
}

/// A "Bağlan" the game has not answered yet.
struct PendingConnect {
    id: String,
    asked: Instant,
    reply: oneshot::Sender<ConnectOutcome>,
}

/// What the overlay asks of the friends feature. [`SocialService`] is the real one; tests use a
/// fake.
pub trait SocialActions: Clone + Send + Sync + 'static {
    fn view(&self) -> SocialView;
    /// The game showed Cloud AFK's notice `id` (AFKPLUS).
    fn afk_seen(&self, _id: &str) {}
    fn chat_page(&self, conv: &str) -> ChatPage;
    fn chat_send(&self, conv: &str, text: &str) -> pl_social::Result<String>;
    /// CHAT2: a message answering message `reply` (its service id).
    fn chat_reply(&self, conv: &str, text: &str, reply: i64) -> pl_social::Result<String>;
    /// CHAT2: a Projects sticker, maybe as a reply.
    fn chat_sticker(
        &self,
        conv: &str,
        sticker: &str,
        reply: Option<i64>,
    ) -> pl_social::Result<String>;
    fn chat_discard(&self, key: &str);
    fn chat_read(&self, conv: &str);
    /// CHAT2: the player writes in a conversation ("yazıyor…"; the friends feature paces it).
    fn chat_typing(&self, conv: &str);
    /// CHAT2: gives (`on`) or takes back the player's reaction on message `id`.
    fn chat_react(
        &self,
        conv: &str,
        id: i64,
        emoji: &str,
        on: bool,
    ) -> impl Future<Output = pl_social::Result<()>> + Send + 'static;
    /// CHAT2: asks for the card of a message's first link; the message comes back with it.
    fn chat_unfurl(
        &self,
        conv: &str,
        key: &str,
    ) -> impl Future<Output = pl_social::Result<()>> + Send + 'static;
    fn dismiss_invite(&self, id: &str);
    fn answer_call(
        &self,
        call: &str,
        answer: SocialAnswer,
    ) -> impl Future<Output = pl_social::Result<bool>> + Send + 'static;
    /// SKIN1 §3.7: signed in to friends, and the service offers codeless linking now.
    fn codeless_offered(&self) -> bool;
    /// SKIN1 §3.7: a codeless linking permit for game account `name`; None when there is none
    /// (not signed in, refused, unreachable).
    fn codeless_permit(
        &self,
        name: &str,
    ) -> impl Future<Output = Option<McIntent>> + Send + 'static;
    /// SKIN1 §3.7: the permit stops working (the game that held it closed).
    fn codeless_close(&self) -> impl Future<Output = ()> + Send + 'static;
    /// OVL-UX: "Birlikte oyna" to a friend, from the game's friend menu.
    fn invite(
        &self,
        friend: &str,
    ) -> impl Future<Output = pl_social::Result<InviteResult>> + Send + 'static;
    /// OVL-UX: "Arkadaşlıktan çıkar".
    fn remove_friend(
        &self,
        friend: &str,
    ) -> impl Future<Output = pl_social::Result<()>> + Send + 'static;
    /// OVL-UX: "Engelle".
    fn block(&self, friend: &str) -> impl Future<Output = pl_social::Result<()>> + Send + 'static;
    /// OVL-UX: "Rapor et" about a friend: a reason, a note for moderators, and whether to block
    /// them too.
    /// `voice`: the voice room the player shares with them now (VOICE-O: the report carries it, as
    /// the launcher's room menu does).
    fn report_player(
        &self,
        friend: &str,
        reason: ReportReason,
        note: Option<String>,
        block: bool,
        voice: Option<String>,
    ) -> impl Future<Output = pl_social::Result<()>> + Send + 'static;
    /// OVL-UX2: "Kategoriye taşı": the player's friend categories, saved whole as the launcher's
    /// list saves them.
    fn save_groups(
        &self,
        groups: Vec<FriendGroup>,
        members: Vec<GroupMember>,
    ) -> impl Future<Output = pl_social::Result<()>> + Send + 'static;
    /// OVL-UX2: "Ekibe davet et".
    fn invite_to_team(
        &self,
        team: &str,
        friend: &str,
    ) -> impl Future<Output = pl_social::Result<()>> + Send + 'static;
    /// OVL-UX2: "Arkadaş ekle" on a crewmate (a request without their code).
    fn request_crewmate(
        &self,
        user: &str,
    ) -> impl Future<Output = pl_social::Result<SendOutcome>> + Send + 'static;
    /// OVL-UX2: "İsteği kabul et" on a crewmate who asked first; OVL-SOC 2: "Kabul et" on a
    /// friend request.
    fn accept(&self, user: &str) -> impl Future<Output = pl_social::Result<()>> + Send + 'static;
    /// OVL-SOC 2: "Reddet" on a friend request.
    fn decline(&self, user: &str) -> impl Future<Output = pl_social::Result<()>> + Send + 'static;
    /// OVL-UX3: "Moderatör yap" (`moderator`) or "Moderatörlükten al" in a crew the player leads.
    fn set_team_moderator(
        &self,
        team: &str,
        member: &str,
        moderator: bool,
    ) -> impl Future<Output = pl_social::Result<()>> + Send + 'static;
    /// OVL-UX3: "Liderliği devret".
    fn transfer_team_founder(
        &self,
        team: &str,
        member: &str,
    ) -> impl Future<Output = pl_social::Result<()>> + Send + 'static;
    /// OVL-UX3: "Ekipten çıkar".
    fn remove_team_member(
        &self,
        team: &str,
        member: &str,
    ) -> impl Future<Output = pl_social::Result<()>> + Send + 'static;
    /// OVL-SOC2: the friends page's, crews', plans' and own messages' management from the game.
    fn manage(
        &self,
        act: Manage,
    ) -> impl Future<Output = pl_social::Result<Managed>> + Send + 'static {
        let _ = act;
        async { Err(SocialError::InvalidInput("manage")) }
    }
}

/// OVL-SOC2: one of the game's management presses, as the friends feature carries it out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Manage {
    /// "İsteği geri çek" (the person's id).
    CancelRequest(String),
    /// "Engeli kaldır".
    Unblock(String),
    /// Who owns a friend code (`PRJ-XXXX-XXXX`), a crew code (`XXXX-XXXX`), an invite link.
    Lookup(String),
    LookupCrew(String),
    LookupLink(String),
    /// "İstek gönder" to a friend code.
    SendRequest(String),
    /// A crew invite answered.
    CrewInvite {
        crew: String,
        accept: bool,
    },
    /// A join request to one of the player's crews answered.
    CrewAsk {
        crew: String,
        user: String,
        accept: bool,
    },
    /// Joining by a crew code or an invite link (or asking to).
    JoinCrew(String),
    JoinLink(String),
    /// "Ekibi çağır".
    CallCrew(String),
    /// A plan answered; a new plan (`at` Unix seconds).
    AnswerPlan {
        plan: String,
        answer: pl_social::PlanAnswer,
    },
    MakePlan {
        crew: String,
        at: i64,
        note: Option<String>,
    },
    /// The player's own message edited or deleted for everyone.
    Edit {
        conv: String,
        sid: i64,
        text: String,
    },
    Delete {
        conv: String,
        sid: i64,
    },
}

/// OVL-SOC2: how a [`Manage`] went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Managed {
    Done,
    /// A friend request or a join request waits for its answer.
    Queued,
    /// What it was about is gone (a plan).
    Gone,
    Friend(Box<pl_social::LookupView>),
    Crew(Box<pl_social::TeamLookupView>),
    Call(pl_social::CallOutcome),
}

impl SocialActions for SocialService {
    fn view(&self) -> SocialView {
        SocialService::view(self)
    }

    fn afk_seen(&self, id: &str) {
        SocialService::afk_seen(self, id);
    }

    fn chat_page(&self, conv: &str) -> ChatPage {
        SocialService::chat_page(self, conv, None)
    }

    fn chat_send(&self, conv: &str, text: &str) -> pl_social::Result<String> {
        SocialService::chat_send(self, conv, text)
    }

    fn chat_reply(&self, conv: &str, text: &str, reply: i64) -> pl_social::Result<String> {
        SocialService::chat_reply(self, conv, text, reply)
    }

    fn chat_sticker(
        &self,
        conv: &str,
        sticker: &str,
        reply: Option<i64>,
    ) -> pl_social::Result<String> {
        SocialService::chat_sticker(self, conv, sticker, reply)
    }

    fn chat_discard(&self, key: &str) {
        SocialService::chat_discard(self, key);
    }

    fn chat_read(&self, conv: &str) {
        SocialService::chat_read(self, conv);
    }

    fn chat_typing(&self, conv: &str) {
        SocialService::chat_typing(self, conv);
    }

    fn chat_react(
        &self,
        conv: &str,
        id: i64,
        emoji: &str,
        on: bool,
    ) -> impl Future<Output = pl_social::Result<()>> + Send + 'static {
        let service = self.clone();
        let conv = conv.to_owned();
        let emoji = emoji.to_owned();
        async move { service.chat_react(&conv, id, &emoji, on).await }
    }

    fn chat_unfurl(
        &self,
        conv: &str,
        key: &str,
    ) -> impl Future<Output = pl_social::Result<()>> + Send + 'static {
        let service = self.clone();
        let conv = conv.to_owned();
        let key = key.to_owned();
        async move { service.chat_unfurl(&conv, &key).await }
    }

    fn dismiss_invite(&self, id: &str) {
        SocialService::dismiss_invite(self, id);
    }

    fn answer_call(
        &self,
        call: &str,
        answer: SocialAnswer,
    ) -> impl Future<Output = pl_social::Result<bool>> + Send + 'static {
        let service = self.clone();
        let call = call.to_owned();
        async move { service.answer_call(&call, answer).await }
    }

    fn codeless_offered(&self) -> bool {
        self.mc_codeless_offered()
    }

    fn codeless_permit(
        &self,
        name: &str,
    ) -> impl Future<Output = Option<McIntent>> + Send + 'static {
        let service = self.clone();
        let name = name.to_owned();
        async move { service.mc_codeless_permit(&name).await }
    }

    fn codeless_close(&self) -> impl Future<Output = ()> + Send + 'static {
        let service = self.clone();
        async move { service.mc_codeless_close().await }
    }

    fn invite(
        &self,
        friend: &str,
    ) -> impl Future<Output = pl_social::Result<InviteResult>> + Send + 'static {
        let service = self.clone();
        let friend = friend.to_owned();
        async move { SocialService::invite(&service, &friend).await }
    }

    fn remove_friend(
        &self,
        friend: &str,
    ) -> impl Future<Output = pl_social::Result<()>> + Send + 'static {
        let service = self.clone();
        let friend = friend.to_owned();
        async move { SocialService::remove_friend(&service, &friend).await }
    }

    fn block(&self, friend: &str) -> impl Future<Output = pl_social::Result<()>> + Send + 'static {
        let service = self.clone();
        let friend = friend.to_owned();
        async move { SocialService::block(&service, &friend).await }
    }

    fn report_player(
        &self,
        friend: &str,
        reason: ReportReason,
        note: Option<String>,
        block: bool,
        voice: Option<String>,
    ) -> impl Future<Output = pl_social::Result<()>> + Send + 'static {
        let service = self.clone();
        let target = ReportTarget::Player {
            id: friend.to_owned(),
            plan: None,
            reaction: None,
            voice,
            share: None,
        };
        async move { service.report(target, reason, note, block).await }
    }

    fn save_groups(
        &self,
        groups: Vec<FriendGroup>,
        members: Vec<GroupMember>,
    ) -> impl Future<Output = pl_social::Result<()>> + Send + 'static {
        let service = self.clone();
        async move { SocialService::save_groups(&service, groups, members).await }
    }

    fn invite_to_team(
        &self,
        team: &str,
        friend: &str,
    ) -> impl Future<Output = pl_social::Result<()>> + Send + 'static {
        let service = self.clone();
        let team = team.to_owned();
        let friend = friend.to_owned();
        async move { SocialService::invite_to_team(&service, &team, &friend).await }
    }

    fn request_crewmate(
        &self,
        user: &str,
    ) -> impl Future<Output = pl_social::Result<SendOutcome>> + Send + 'static {
        let service = self.clone();
        let user = user.to_owned();
        async move { service.send_request_to_crewmate(&user).await }
    }

    fn accept(&self, user: &str) -> impl Future<Output = pl_social::Result<()>> + Send + 'static {
        let service = self.clone();
        let user = user.to_owned();
        async move { SocialService::accept(&service, &user).await }
    }

    fn decline(&self, user: &str) -> impl Future<Output = pl_social::Result<()>> + Send + 'static {
        let service = self.clone();
        let user = user.to_owned();
        async move { SocialService::decline(&service, &user).await }
    }

    fn set_team_moderator(
        &self,
        team: &str,
        member: &str,
        moderator: bool,
    ) -> impl Future<Output = pl_social::Result<()>> + Send + 'static {
        let service = self.clone();
        let team = team.to_owned();
        let member = member.to_owned();
        async move { SocialService::set_team_moderator(&service, &team, &member, moderator).await }
    }

    fn transfer_team_founder(
        &self,
        team: &str,
        member: &str,
    ) -> impl Future<Output = pl_social::Result<()>> + Send + 'static {
        let service = self.clone();
        let team = team.to_owned();
        let member = member.to_owned();
        async move { SocialService::transfer_team_founder(&service, &team, &member).await }
    }

    fn remove_team_member(
        &self,
        team: &str,
        member: &str,
    ) -> impl Future<Output = pl_social::Result<()>> + Send + 'static {
        let service = self.clone();
        let team = team.to_owned();
        let member = member.to_owned();
        async move { SocialService::remove_team_member(&service, &team, &member).await }
    }

    fn manage(
        &self,
        act: Manage,
    ) -> impl Future<Output = pl_social::Result<Managed>> + Send + 'static {
        let service = self.clone();
        async move {
            Ok(match act {
                Manage::CancelRequest(id) => {
                    service.cancel_request(&id).await?;
                    Managed::Done
                }
                Manage::Unblock(id) => {
                    service.unblock(&id).await?;
                    Managed::Done
                }
                Manage::Lookup(code) => Managed::Friend(Box::new(service.lookup(&code).await?)),
                Manage::LookupCrew(code) => {
                    Managed::Crew(Box::new(service.lookup_team(&code).await?))
                }
                Manage::LookupLink(link) => {
                    Managed::Crew(Box::new(service.lookup_crew_link(&link).await?))
                }
                Manage::SendRequest(code) => match service.send_request(&code).await? {
                    SendOutcome::Requested => Managed::Queued,
                    SendOutcome::Friends => Managed::Done,
                },
                Manage::CrewInvite { crew, accept } => {
                    if accept {
                        service.accept_team_invite(&crew).await?;
                    } else {
                        service.decline_team_invite(&crew).await?;
                    }
                    Managed::Done
                }
                Manage::CrewAsk { crew, user, accept } => {
                    service.answer_team_request(&crew, &user, accept).await?;
                    Managed::Done
                }
                Manage::JoinCrew(code) => joined(service.join_team(&code).await?),
                Manage::JoinLink(link) => joined(service.join_crew_link(&link).await?),
                Manage::CallCrew(crew) => Managed::Call(service.call_crew(vec![crew]).await?),
                Manage::AnswerPlan { plan, answer } => {
                    if service.answer_plan(&plan, answer).await? {
                        Managed::Done
                    } else {
                        Managed::Gone
                    }
                }
                Manage::MakePlan { crew, at, note } => {
                    service.make_plan(&crew, at, note.as_deref()).await?;
                    Managed::Done
                }
                Manage::Edit { conv, sid, text } => {
                    service.chat_edit(&conv, sid, &text).await?;
                    Managed::Done
                }
                Manage::Delete { conv, sid } => {
                    service.chat_delete(&conv, sid).await?;
                    Managed::Done
                }
            })
        }
    }
}

/// A crew joined, or a join request that waits.
fn joined(result: pl_social::JoinResult) -> Managed {
    match result {
        pl_social::JoinResult::Joined => Managed::Done,
        pl_social::JoinResult::Requested => Managed::Queued,
    }
}

/// OVL-SOC2: why a management press did not go, as the mod words it (`done`'s `reason`).
fn done_reason(error: &SocialError) -> &'static str {
    match error {
        SocialError::RateLimited { .. } => "rate",
        SocialError::Unavailable { .. } | SocialError::Network(_) | SocialError::Unauthorized => {
            "offline"
        }
        SocialError::Limited { .. } | SocialError::Restricted { .. } => "limited",
        SocialError::ChatRejected { .. } | SocialError::PlanNoteRejected { .. } => "words",
        SocialError::ChatMuted { .. } => "muted",
        SocialError::Refused { code, .. } => match code {
            ErrorCode::LimitTeamMembers | ErrorCode::LimitTeamPlans => "full",
            ErrorCode::LimitCrews
            | ErrorCode::AlreadyInTeam
            | ErrorCode::LimitFriends
            | ErrorCode::LimitFriendsTarget
            | ErrorCode::LimitOutgoingRequests
            | ErrorCode::LimitTeamRequests
            | ErrorCode::LimitOutgoingTeamRequests => "limit",
            ErrorCode::PlanExists => "exists",
            ErrorCode::PlanTime => "time",
            ErrorCode::ChatTooOld => "old",
            ErrorCode::Blocked | ErrorCode::BlockedMember => "blocked",
            ErrorCode::CodeNotFound
            | ErrorCode::InvalidCode
            | ErrorCode::TeamNotFound
            | ErrorCode::UserNotFound
            | ErrorCode::NotFound => "not-found",
            ErrorCode::RequestNotFound
            | ErrorCode::TeamInviteNotFound
            | ErrorCode::TeamRequestNotFound
            | ErrorCode::PlanNotFound
            | ErrorCode::MessageNotFound
            | ErrorCode::BlockNotFound => "gone",
            ErrorCode::CallActive => "active",
            ErrorCode::CallNeedsServer => "needs-server",
            ErrorCode::CallServerHidden => "server-hidden",
            ErrorCode::AlreadyFriends => "friends",
            ErrorCode::AlreadyMember => "member",
            ErrorCode::TeamNotPermitted | ErrorCode::ChatNotPermitted => "not-allowed",
            _ => "failed",
        },
        _ => "failed",
    }
}

/// OVL-SOC2: what a code typed in the game's "Ekle" is: a friend code, a crew code or a crew
/// invite link (pasted links too), normalised; none for anything else. A bare 8-symbol code is a
/// friend code (crew codes are shown with their `EKP-` prefix).
#[derive(Debug, Clone, PartialEq, Eq)]
enum Code {
    Friend(String),
    Crew(String),
    Link(String),
}

fn code_of(input: &str) -> Option<Code> {
    let input = input.trim();
    if input.is_empty() || input.len() > 200 {
        return None;
    }
    // A share link (`…/f/PRJ-…`, `projects://friend/…`) or an invite link's page (`…/e/…`,
    // `projects://crew/…`): its last part.
    let lower = input.to_ascii_lowercase();
    let last = input
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(input);
    if lower.starts_with("projects://friend/") || lower.contains("/f/") {
        return pl_social::normalize_friend_code(last).map(Code::Friend);
    }
    if lower.starts_with("projects://crew/") || lower.contains("/e/") {
        return pl_social::normalize_crew_link(last).map(Code::Link);
    }
    if let Some(link) = pl_social::normalize_crew_link(input) {
        return Some(Code::Link(link));
    }
    let upper = input.to_ascii_uppercase();
    if upper.starts_with("EKP") || upper.starts_with("TKM") {
        return pl_social::normalize_team_code(input).map(Code::Crew);
    }
    pl_social::normalize_friend_code(input).map(Code::Friend)
}

/// A plan's note as it goes: one line, spaces folded, at most [`PLAN_NOTE_CHARS`]; None when empty
/// (the service's own cleaning; it checks the words itself).
fn plan_note(note: &str) -> Option<String> {
    let folded = note
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| !c.is_control())
        .take(PLAN_NOTE_CHARS)
        .collect::<String>();
    let note = folded.trim();
    (!note.is_empty()).then(|| note.to_owned())
}

/// What the friends feature and the launcher tell a session.
pub(crate) enum Msg {
    View(Arc<SocialView>),
    Chat(ChatChangeView),
    Notice(SocialNotice),
    /// Someone writes in a conversation (CHAT2).
    Typing(ChatTypingView),
    Config(OverlayConfig),
    /// "Bağlan": the game joins `target` (`host[:port]`); `reply` hears how it went. With `label`
    /// (HOST1, H12) the target is the launcher's own way to a friend's world on `127.0.0.1`.
    Connect {
        target: String,
        label: Option<String>,
        /// The sub-server of Projects it goes on to after the lobby (its id in Studio's list).
        sub: Option<String>,
        reply: oneshot::Sender<ConnectOutcome>,
    },
    /// Ends the session; `done` fires once the bridge closed.
    Stop {
        reason: ByeReason,
        done: Option<oneshot::Sender<()>>,
    },
    /// HOST1: frames for a mod that hosts (dropped for one that does not).
    Host(Vec<ToGame>),
    /// HOST1: the friends who invited the player to their world, and whether the player may open
    /// theirs now.
    Worlds(WorldsShown),
    /// OVL-LANG: the overlay's language now (the player's pick, else the launcher's).
    Language(Lang),
    /// CHAT-EMOJI: the server's chat emojis now (Studio's list, else the built-in one).
    Emojis(Arc<ChatEmojis>),
    /// Studio's sub-servers of Projects now (where a call from a game of ours leads).
    SubServers(Arc<Vec<SubServer>>),
    /// VOICE-O: voice chat's newest state, and whether a ring rings in the game.
    Voice(Arc<VoiceState>, bool),
    /// VOICE-O: who speaks now.
    Speaking(VoiceSpeaking),
    /// VOICE-O: a voice chat moment worth a note.
    VoiceNotice(VoiceNotice),
    /// OVL-SHARE: a screen sharing moment worth a note.
    ShareNotice(ShareNotice),
    /// SQOL-O: the voice room chat's news.
    RoomChat(VoiceChatEvent),
    /// CREW-CAPE: the launcher's switch.
    Capes(bool),
    /// CREW-CAPE: who wears what changed.
    CapesChanged,
}

/// The panel sends at most this many messages ...
const SEND_BURST: usize = 5;
/// ... within this long (a person types slower; anything faster is a stuck key or a bad mod).
const SEND_WINDOW: Duration = Duration::from_secs(5);
/// The panel gives or takes back at most this many reactions within [`SEND_WINDOW`].
const REACT_BURST: usize = 8;
/// "Yazıyor…" from the panel is passed on at most this often (the friends feature sends it at most
/// every 4 s per conversation; this only keeps a stuck mod from keeping it busy).
const TYPING_GAP: Duration = Duration::from_secs(1);
/// Cards asked for at most when a conversation opens in the panel (its newest messages first).
const CARDS_PER_OPEN: usize = 8;
/// Cards asked for in one session at most (each message once; the friends feature keeps them).
const CARDS_PER_SESSION: usize = 200;
/// A sticker reference as the service takes it (`pl1/gg`).
fn sticker_ref_ok(sticker: &str) -> bool {
    let Some((set, name)) = sticker.split_once('/') else {
        return false;
    };
    (1..=8).contains(&set.len())
        && set
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        && (1..=24).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// The friend menu sends at most this many actions ... (OVL-UX)
const PEOPLE_BURST: usize = 6;
/// VOICE-O: the game's voice presses the launcher takes at most ...
const VOICE_BURST: usize = 12;
/// ... within this long (a press a second is a busy player; more is a stuck key or a bad mod).
const VOICE_WINDOW: Duration = Duration::from_secs(10);
/// ... within this long (a person picks slower; anything faster is a stuck key or a bad mod).
const PEOPLE_WINDOW: Duration = Duration::from_secs(10);
/// SHARE-LIVE: the hover card's still pictures the launcher asks for at most ...
const THUMB_BURST: usize = 6;
/// ... within this long (each one is kept 20 s; a pointer sweeping a list asks for more than a
/// reader).
const THUMB_WINDOW: Duration = Duration::from_secs(20);
/// "Discord'dan mesaj at" for the same friend again within this long opens nothing more (a double
/// click, as the launcher's own button).
const DISCORD_REPEAT: Duration = Duration::from_secs(2);
/// Longest note a report takes (the launcher's `NOTE_MAX`).
const REPORT_NOTE_CHARS: usize = 200;

/// As many friend categories as the service keeps (the launcher's `MAX_GROUPS`; OVL-UX3).
const MAX_GROUPS: usize = 20;
/// A category's name at most (the launcher's `GROUP_NAME_MAX`, what the service stores).
const GROUP_NAME_MAX: usize = 24;
/// The implicit "Arkadaşlar" category's id, never a new one's (the launcher's `REST`).
const REST_GROUP: &str = "rest";

/// A category's name as the launcher keeps it (its `cleanGroupName`): spaces folded and trimmed,
/// at most [`GROUP_NAME_MAX`] characters.
pub(crate) fn clean_group_name(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(GROUP_NAME_MAX)
        .collect()
}

/// A new category's id as the launcher makes it (its `newGroupId`): 8 lower case letters and
/// digits, not used yet and never [`REST_GROUP`].
pub(crate) fn new_group_id(groups: &[FriendGroup]) -> String {
    const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    loop {
        let mut bytes = [0u8; 8];
        rand::fill(&mut bytes[..]);
        let id: String = bytes
            .iter()
            .map(|byte| char::from(ALPHABET[usize::from(*byte) % ALPHABET.len()]))
            .collect();
        if id != REST_GROUP && !groups.iter().any(|group| group.id == id) {
            return id;
        }
    }
}

/// A crew row from the game (OVL-UX3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CrewRow {
    /// "Moderatör yap" (`true`) or "Moderatörlükten al".
    Moderator(bool),
    /// "Liderliği devret".
    Lead,
    /// "Ekipten çıkar".
    Remove,
}

impl CrewRow {
    fn action(self) -> FriendAction {
        match self {
            Self::Moderator(_) => FriendAction::CrewMod,
            Self::Lead => FriendAction::CrewLead,
            Self::Remove => FriendAction::CrewRemove,
        }
    }
}

/// Called with `true` once the mod is greeted and `false` when it goes.
pub(crate) type ConnectedFn = Arc<dyn Fn(bool) + Send + Sync>;

/// Opens a friend's Discord profile (their user id, their web profile): the app's own way, in the
/// Discord app when it is installed. False when nothing can open it (OVL-UX).
pub(crate) type DiscordFn = Arc<dyn Fn(&str, &str) -> bool + Send + Sync>;

/// A mark changed on a friend from the game (OVL-UX2): the launcher's page keeps it.
pub(crate) type PeopleFn = Arc<dyn Fn(PeopleChange) + Send + Sync>;

/// The player picked the overlay's language in its settings (OVL-LANG): the launcher keeps it.
pub(crate) type LangFn = Arc<dyn Fn(Lang) + Send + Sync>;

/// The player switched the chat's emoji picker in the overlay's settings (CHAT-EMOJI): the
/// launcher keeps it.
pub(crate) type EmojiFn = Arc<dyn Fn(bool) + Send + Sync>;

/// VOICE-O: hands a press to the launcher's voice chat (none: the app did not wire it).
pub(crate) type VoiceActFn = Arc<dyn Fn(VoiceAct) -> Option<VoiceFuture> + Send + Sync>;

/// SHARE-LIVE: asks the launcher for a share's still picture (room, sharer, share; none: the app
/// did not wire it).
pub(crate) type ThumbFn =
    Arc<dyn Fn(String, String, u8) -> Option<crate::voice::ThumbFuture> + Send + Sync>;

/// SQOL-O: hands a room chat request to the launcher's voice chat (none: the app did not wire it).
pub(crate) type RoomChatActFn = Arc<dyn Fn(RoomChatAct) -> Option<RoomChatFuture> + Send + Sync>;

/// VOICE-O: a session's ties to the launcher's voice chat.
pub(crate) struct VoiceHooks {
    /// Voice chat's newest state and whether a ring rings in the game; none while voice chat
    /// never said anything.
    pub(crate) state: Option<(Arc<VoiceState>, bool)>,
    /// Who speaks now, when that changed after the state.
    pub(crate) speaking: Option<VoiceSpeaking>,
    /// Where the game's presses go.
    pub(crate) act: VoiceActFn,
    /// Tells the hub whether this session's mod shows voice chat now.
    pub(crate) shown: ConnectedFn,
    /// OVL-SHARE: the player shares and hides notifications while sharing.
    pub(crate) quiet: Arc<AtomicBool>,
    /// SHARE-LIVE: where the game's hover card gets a share's still picture.
    pub(crate) thumb: ThumbFn,
    /// SQOL-O: the room chat's newest messages (the hub's copy), and where the game's room chat
    /// requests go.
    pub(crate) room_log: RoomLog,
    pub(crate) room_act: RoomChatActFn,
    /// SQOL-O: tells the hub whether a text field in this session's game has the keyboard now (the
    /// launcher's single-key voice shortcuts rest meanwhile; `crate::typing`).
    pub(crate) typing: ConnectedFn,
}

/// Whom a person menu frame may be about (OVL-UX2): the friend list's people for most rows; crew
/// chat's senders (a crewmate who is not a friend) for "Engelle", "Rapor et" and "Arkadaş ekle".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Who {
    Friend,
    FriendOrCrewmate,
    Crewmate,
}

/// A player's report reason from the friend menu (the launcher's player reasons), or None.
fn player_reason(reason: &str) -> Option<ReportReason> {
    Some(match reason {
        "name" => ReportReason::Name,
        "profile" => ReportReason::Profile,
        "harassment" => ReportReason::Harassment,
        "spam" => ReportReason::Spam,
        "scam" => ReportReason::Scam,
        "other" => ReportReason::Other,
        _ => return None,
    })
}

/// A report's note as it goes: spaces folded, trimmed, at most [`REPORT_NOTE_CHARS`]; None when
/// empty (the launcher's `noteOf`).
fn report_note(note: &str) -> Option<String> {
    let folded = note
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| !c.is_control())
        .take(REPORT_NOTE_CHARS)
        .collect::<String>();
    let note = folded.trim();
    (!note.is_empty()).then(|| note.to_owned())
}

/// Why a friend menu action did not go, as the mod says it.
fn friend_refusal(error: &SocialError) -> FriendRefusal {
    match error {
        SocialError::RateLimited { .. } => FriendRefusal::Wait,
        SocialError::Unavailable { .. } | SocialError::Network(_) | SocialError::Unauthorized => {
            FriendRefusal::Offline
        }
        _ => FriendRefusal::Failed,
    }
}

/// The live connection and what it shows.
struct Live {
    conn: ConnId,
    mirror: Mirror,
    panel: bool,
    /// The conversation the panel shows (its new messages count as read).
    open: Option<String>,
    /// The mod switches servers on `connect`.
    connects: bool,
    /// Its language and whether it knows CHAT2.
    listener: Listener,
    /// When the panel last said the player writes.
    typed_at: Option<Instant>,
    /// The mod hosts worlds (HOST1: `host` in its hello).
    hosts: bool,
    /// The mod draws crew tags (TEAM6-O: `tags` in its hello).
    tags: bool,
    /// The mod draws profile badges (BADGES-UI: `marks` in its hello).
    marks: bool,
    /// The mod carries the codeless linking permit (SKIN1-O: `link` in its hello).
    links: bool,
    /// When it last asked for the permit.
    link_wanted_at: Option<Instant>,
    /// The mod has the friend menu (OVL-UX: `people` in its hello): it hears `friend-result`.
    people: bool,
    /// The mod has the launcher's whole person menu (OVL-UX2: `people2` in its hello): it hears
    /// `lists` and the new `friend-result` actions.
    people2: bool,
    /// The mod has OVL-UX3's crew rows and "Yeni kategori…" (`people3` in its hello): it hears
    /// `roles` in `lists` and sends `crew-mod`, `crew-lead`, `crew-remove` and named `move`s.
    people3: bool,
    /// The mod has OVL-SOC 2's friend requests and status switcher (`people4` in its hello): it
    /// hears `requests` in `lists` and the status in `welcome` and `dnd`, and sends `request`
    /// and `status`.
    people4: bool,
    /// The mod's words follow the launcher (OVL-LANG: `lang` in its hello): its welcome names the
    /// overlay's language and the player picks it there.
    langs: bool,
    /// The mod has the chat's emoji picker (CHAT-EMOJI: `emoji` in its hello): it hears `emojis`.
    emojis: bool,
    /// The mod runs the emoji picker alone (`panel-off` in its hello): no panel, no toasts. It is
    /// not counted as connected and hears only `welcome`, `emojis` and the crew capes' frames.
    quiet: bool,
    /// The mod shows voice chat (VOICE-O: `voice` in its hello), and what it was told of it.
    voice: bool,
    /// The mod shows the crews' voice rooms in crew chat (OVL-SOC: `voice-rooms` beside `voice`).
    voice_rooms: bool,
    /// The mod shows screen sharing in voice rooms (OVL-SHARE: `share` beside `voice`).
    share: bool,
    /// The mod shows the voice room's own chat (SQOL-O: `rchat` beside `voice`).
    rchat: bool,
    /// The mod says when a text field in the game has the keyboard (SQOL-O: `text-focus`).
    text_focus: bool,
    voice_mirror: VoiceMirror,
    /// The mod draws people's pictures (OVL-AVATARS: `avatars` in its hello).
    avatars: bool,
    /// The mod draws crew capes (CREW-CAPE: `capes` in its hello), without its panel too.
    capes: bool,
    /// OVL-SOC2: the newer features it said, and the card kinds the player turned off in it.
    said: Said,
    cards_off: HashSet<String>,
    /// The mod said which card kinds it shows (its first `cards`).
    cards_known: bool,
}

impl Live {
    /// OVL-SOC2: the player did not turn this card kind off in the game.
    fn shows(&self, kind: ToastKind) -> bool {
        protocol::card_group(kind).is_none_or(|group| !self.cards_off.contains(group))
    }

    /// The launcher's notice kinds this game's cards stand in for (the page then shows no system
    /// notification of them): an older mod's four, a mod with the new cards those the player did
    /// not turn off (the older four until it said which). `voiceMissed`: its missed call card (the
    /// launcher's voice chat asks), never on "Rahatsız etmeyin" (the launcher's own notice then).
    fn kinds(&self, dnd: bool) -> Vec<&'static str> {
        if self.quiet {
            return Vec::new();
        }
        let on = |group: &str| !self.cards_off.contains(group);
        let mut kinds = vec!["afkNotice"];
        for (group, kind) in [
            ("message", "chatMessage"),
            ("call", "crewCall"),
            ("invite", "invite"),
        ] {
            if on(group) {
                kinds.push(kind);
            }
        }
        if self.said.cards2 && self.cards_known {
            for (group, more) in [
                ("invite", &["teamInvite"][..]),
                (
                    "request",
                    &["request", "friendAdded", "joinRequest", "requestAccepted"][..],
                ),
                ("online", &["friendOnline", "friendOnProjects"][..]),
                ("plan", &["crewPlan"][..]),
            ] {
                if on(group) {
                    kinds.extend_from_slice(more);
                }
            }
            if self.voice && on("missed") && !dnd {
                kinds.push("voiceMissed");
            }
        }
        kinds
    }
}

/// The codeless linking permit this session holds (SKIN1-O). It never goes to a log.
struct Permit {
    name: String,
    nonce: Secret,
    /// Unix seconds.
    expires_at: i64,
    /// The friends account it was opened with: another one makes it worthless.
    me_id: String,
}

impl Permit {
    fn offer(&self) -> ToGame {
        ToGame::LinkOffer {
            nonce: self.nonce.clone(),
            name: self.name.clone(),
            expires_at: self.expires_at,
        }
    }
}

/// What asking the service for a permit came back with.
struct PermitAnswer {
    name: String,
    me_id: String,
    intent: Option<McIntent>,
}

pub(crate) struct Session<S> {
    social: S,
    launcher: String,
    config: OverlayConfig,
    /// The newest view, and what it means for the overlay with the current choices.
    view: Arc<SocialView>,
    scene: Scene,
    control: mpsc::UnboundedSender<Control>,
    live: Option<Live>,
    sends: Sends,
    recent_sends: VecDeque<Instant>,
    recent_reacts: VecDeque<Instant>,
    /// Messages (`conv` and key) whose card this session asked for already.
    carded: HashSet<(String, String)>,
    connected: ConnectedFn,
    pending_connect: Option<PendingConnect>,
    next_connect: u64,
    /// HOST1: world sharing hears the mod here; what it shows of worlds.
    host: HostSink,
    worlds: WorldsShown,
    /// SKIN1-O: the game account this game was started with (None: not started from here).
    game: Option<String>,
    /// SKIN1-O: the friends service offers codeless linking now (read with every view).
    codeless: bool,
    permit: Option<Permit>,
    /// A permit is on its way from the service.
    permit_asking: bool,
    /// Permits this session opened (closed again when it ends).
    permits_opened: u32,
    permit_tx: mpsc::UnboundedSender<PermitAnswer>,
    permit_rx: Option<mpsc::UnboundedReceiver<PermitAnswer>>,
    /// OVL-UX: when the friend menu's last actions came, the Discord opener and its last press.
    recent_people: VecDeque<Instant>,
    discord: DiscordFn,
    last_discord: Option<(String, Instant)>,
    /// OVL-UX2: favourites and online notices changed from the game go to the launcher's page.
    people: PeopleFn,
    /// OVL-LANG: the overlay's language (the player's pick, else the launcher's), and where the
    /// player's pick from the game goes.
    lang: Lang,
    lang_picked: LangFn,
    /// CHAT-EMOJI: the server's chat emojis, and where the player's switch from the game goes.
    emojis: Arc<ChatEmojis>,
    emoji_switched: EmojiFn,
    /// Studio's sub-servers of Projects: where a call from a game of ours leads.
    subs: Arc<Vec<SubServer>>,
    /// VOICE-O: voice chat's newest state (and whether a ring rings in the game), where the game's
    /// presses go, whether the hub hears this mod shows voice chat, the presses that came lately.
    voice: Option<(Arc<VoiceState>, bool)>,
    /// Who speaks now, when that changed after the newest state (its flags are as of its change).
    voice_speaking: Option<VoiceSpeaking>,
    voice_act: VoiceActFn,
    voice_shown: ConnectedFn,
    recent_voice: VecDeque<Instant>,
    /// OVL-SHARE: the player shares and hides notifications while sharing (the hub's flag).
    share_quiet: Arc<AtomicBool>,
    /// SHARE-LIVE: where still pictures come from, and the ones asked for lately.
    voice_thumb: ThumbFn,
    recent_thumbs: VecDeque<Instant>,
    /// OVL-AVATARS: the prepared pictures every session shares, and the people this mod asked about with the
    /// version it was answered with (`-`: the letter), to tell it again when theirs changes.
    pictures: Arc<Pictures>,
    told: HashMap<String, String>,
    /// The order `told` learnt its people in (the oldest go past [`MAX_AVATARS_TOLD`]).
    told_order: VecDeque<String>,
    /// When the mod's last `avatar-want`s came (a few a minute at most are heard), and the count `avatar` carries.
    recent_avatars: VecDeque<Instant>,
    avatar_n: u64,
    /// CREW-CAPE: the launcher's switch, who it asks and what the mod has.
    capes: CapesLink,
    /// OVL-SOC2: tells the hub the notice kinds this game's cards stand in for, and what it told
    /// last; when each friend's online card last showed (the launcher's ten minutes); when the
    /// mod's last lookups came (each counts against the service's daily quota).
    kinds: KindsFn,
    kinds_told: Option<Vec<&'static str>>,
    online_told: HashMap<String, Instant>,
    recent_finds: VecDeque<Instant>,
    /// The codes this session looked up ("Bul"), the newest last: only those are acted on.
    found_codes: VecDeque<String>,
    /// When the overlay's notification switches last changed (their own limit).
    recent_switches: VecDeque<Instant>,
    /// SQOL-O: the voice room chat's newest messages, what the mod was told of them, where the
    /// game's requests go, the deletions and reports that came lately, and the wake-ups (the
    /// launcher's answers, a card's gathering time).
    room_log: RoomLog,
    room_chat: RoomChatLink,
    room_act: RoomChatActFn,
    recent_room: VecDeque<Instant>,
    room_tx: mpsc::UnboundedSender<RoomWake>,
    room_rx: Option<mpsc::UnboundedReceiver<RoomWake>>,
    /// SQOL-O: where the game's "a text field has the keyboard" goes (the hub's guard).
    typing: ConnectedFn,
}

/// OVL-SOC2: hears the notice kinds a session's game shows as cards (none: not connected).
pub(crate) type KindsFn = Arc<dyn Fn(Vec<&'static str>) + Send + Sync>;

/// OVL-SOC2: a friend's online card shows at most this often (the launcher's `FRIEND_NOTICE_GAP_MS`);
/// "Projects'e girdi" may still follow "çevrimiçi" within [`ONLINE_UPGRADE`].
const ONLINE_GAP: Duration = Duration::from_secs(10 * 60);
const ONLINE_UPGRADE: Duration = Duration::from_secs(5);
/// OVL-SOC2: lookups ("Bul") the game may ask for: a few a minute (the service keeps its own daily
/// quota).
const FIND_BURST: usize = 5;
const FIND_WINDOW: Duration = Duration::from_secs(60);
/// OVL-SOC2: the looked-up codes a session keeps for `add-code` and `crew-join`.
const FOUND_KEPT: usize = 20;
/// OVL-SOC2: the overlay's notification switches: at most this many in [`PEOPLE_WINDOW`].
const SWITCH_BURST: usize = 10;
/// OVL-SOC2: a plan's note at most (the launcher's and the service's).
const PLAN_NOTE_CHARS: usize = 80;

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
}

/// The scene of a view with what world sharing shows (HOST1): the friends who invited the player
/// to their world, and `host` among the features while the player may open theirs. With `link`
/// (SKIN1-O, K2) the launcher can vouch for the player in game now.
fn scene_of(
    view: &SocialView,
    config: &OverlayConfig,
    worlds: &WorldsShown,
    link: bool,
    subs: &[SubServer],
) -> Scene {
    let now = now_ms();
    let mut scene = Scene::from_view(view, &config.notify, now);
    scene.apply_next(view, config.next.as_ref(), now);
    scene.apply_templates(&config.plan_templates);
    scene.route_calls(view, subs);
    if scene.signed_in {
        scene.mark_worlds(&worlds.marks);
        if worlds.may_host {
            scene.features.push(FEATURE_HOST.to_owned());
        }
        if link {
            scene.features.push(FEATURE_LINK.to_owned());
        }
    }
    scene
}

/// Why `chat_send` (or a reply, or a sticker) refused at once.
fn refusal_of(error: &SocialError, listener: Listener) -> SendFailure {
    match error {
        SocialError::ChatMuted { .. } => SendFailure::Muted,
        SocialError::InvalidInput("chat off") => SendFailure::Off,
        SocialError::InvalidInput("chat text") => SendFailure::TooLong,
        SocialError::InvalidInput("chat extras" | "chat sticker") if listener.chat2 => {
            SendFailure::FeatureOff
        }
        SocialError::InvalidInput("chat extras" | "chat sticker") => SendFailure::Off,
        SocialError::InvalidInput(_) => SendFailure::NotAllowed,
        _ => SendFailure::Offline,
    }
}

/// Why a reaction did not go.
fn react_failure(error: &SocialError) -> ReactFailure {
    match error {
        SocialError::Refused {
            code: ErrorCode::ChatReactionsFull,
            detail,
            ..
        } => {
            if detail.as_deref() == Some("kinds") {
                ReactFailure::Kinds
            } else {
                ReactFailure::Full
            }
        }
        SocialError::Refused {
            code: ErrorCode::MessageNotFound,
            ..
        }
        | SocialError::InvalidInput("chat message") => ReactFailure::Old,
        SocialError::Refused {
            code: ErrorCode::ChatFeatureOff,
            ..
        }
        | SocialError::InvalidInput("chat extras" | "chat off") => ReactFailure::Off,
        SocialError::InvalidInput("reaction")
        | SocialError::ChatRejected {
            reason: ChatRejection::Words,
            ..
        } => ReactFailure::Words,
        SocialError::InvalidInput(_) => ReactFailure::NotAllowed,
        SocialError::ChatMuted { .. } => ReactFailure::Muted,
        SocialError::RateLimited { .. } | SocialError::Limited { .. } => ReactFailure::Rate,
        _ => ReactFailure::Offline,
    }
}

/// Drops the times older than `window`; whether `max` are left.
fn full(recent: &mut VecDeque<Instant>, now: Instant, window: Duration, max: usize) -> bool {
    while recent
        .front()
        .is_some_and(|at| now.duration_since(*at) >= window)
    {
        recent.pop_front();
    }
    recent.len() >= max
}

impl<S: SocialActions> Session<S> {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        social: S,
        launcher: String,
        config: OverlayConfig,
        control: mpsc::UnboundedSender<Control>,
        connected: ConnectedFn,
        host: HostSink,
        worlds: WorldsShown,
        game: Option<String>,
        discord: DiscordFn,
        people: PeopleFn,
        (lang, lang_picked): (Lang, LangFn),
        (emojis, emoji_switched): (Arc<ChatEmojis>, EmojiFn),
        voice: VoiceHooks,
        pictures: Arc<Pictures>,
        subs: Arc<Vec<SubServer>>,
    ) -> Self {
        // The friends feature as it is now; every change after comes as a message.
        let view = Arc::new(social.view());
        let codeless = social.codeless_offered();
        let scene = scene_of(&view, &config, &worlds, codeless && game.is_some(), &subs);
        let (permit_tx, permit_rx) = mpsc::unbounded_channel();
        let (room_tx, room_rx) = mpsc::unbounded_channel();
        Self {
            social,
            launcher,
            config,
            view,
            scene,
            control,
            live: None,
            sends: Sends::default(),
            recent_sends: VecDeque::new(),
            recent_reacts: VecDeque::new(),
            carded: HashSet::new(),
            connected,
            pending_connect: None,
            next_connect: 0,
            host,
            worlds,
            game,
            codeless,
            permit: None,
            permit_asking: false,
            permits_opened: 0,
            permit_tx,
            permit_rx: Some(permit_rx),
            recent_people: VecDeque::new(),
            discord,
            last_discord: None,
            people,
            lang,
            lang_picked,
            emojis,
            emoji_switched,
            subs,
            voice: voice.state,
            voice_speaking: voice.speaking,
            voice_act: voice.act,
            voice_shown: voice.shown,
            recent_voice: VecDeque::new(),
            share_quiet: voice.quiet,
            voice_thumb: voice.thumb,
            recent_thumbs: VecDeque::new(),
            pictures,
            told: HashMap::new(),
            told_order: VecDeque::new(),
            recent_avatars: VecDeque::new(),
            avatar_n: 0,
            capes: CapesLink::new(false, Arc::new(|_| None)),
            kinds: Arc::new(|_| {}),
            kinds_told: None,
            online_told: HashMap::new(),
            recent_finds: VecDeque::new(),
            found_codes: VecDeque::new(),
            recent_switches: VecDeque::new(),
            room_log: voice.room_log,
            room_chat: RoomChatLink::default(),
            room_act: voice.room_act,
            recent_room: VecDeque::new(),
            room_tx,
            room_rx: Some(room_rx),
            typing: voice.typing,
        }
    }

    /// OVL-SOC2: where the session tells which notice kinds its game shows as cards.
    pub(crate) fn with_kinds(mut self, kinds: KindsFn) -> Self {
        self.kinds = kinds;
        self
    }

    /// CREW-CAPE: the launcher's switch now, and who says what players wear.
    pub(crate) fn with_capes(mut self, on: bool, ask: CapesFn) -> Self {
        self.capes = CapesLink::new(on, ask);
        self
    }

    /// Tells the hub the kinds this game's cards stand in for, when they changed.
    fn report_kinds(&mut self) {
        let dnd = self.scene.dnd;
        let kinds = self
            .live
            .as_ref()
            .map(|live| live.kinds(dnd))
            .unwrap_or_default();
        if self.kinds_told.as_ref() != Some(&kinds) {
            self.kinds_told = Some(kinds.clone());
            (self.kinds)(kinds);
        }
    }

    pub(crate) async fn run(
        mut self,
        mut msgs: mpsc::UnboundedReceiver<Msg>,
        mut events: mpsc::UnboundedReceiver<BridgeEvent>,
    ) {
        // The session keeps a sender itself, so this never closes; it only wakes for an answer.
        let Some(mut permits) = self.permit_rx.take() else {
            return;
        };
        // SQOL-O: the same for the room chat's answers and cards.
        let Some(mut rooms) = self.room_rx.take() else {
            return;
        };
        // CREW-CAPE: and for the capes' answers.
        let Some(mut capes) = self.capes.answers_rx.take() else {
            return;
        };
        loop {
            tokio::select! {
                biased;
                msg = msgs.recv() => match msg {
                    Some(Msg::Stop { reason, done }) => {
                        self.finish(reason, done);
                        return;
                    }
                    Some(msg) => self.on_msg(msg),
                    None => {
                        self.finish(ByeReason::LauncherExit, None);
                        return;
                    }
                },
                event = events.recv() => match event {
                    Some(event) => self.on_event(event),
                    None => {
                        self.set_live(None);
                        self.close_permit();
                        return;
                    }
                },
                Some(answer) = permits.recv() => self.on_permit(answer),
                Some(wake) = rooms.recv() => self.on_room_wake(wake),
                Some(answer) = capes.recv() => self.on_capes(answer),
            }
        }
    }

    fn finish(&mut self, reason: ByeReason, done: Option<oneshot::Sender<()>>) {
        self.close_permit();
        self.set_live(None);
        if let Err(error) = self.control.send(Control::Close { reason, done })
            && let Control::Close {
                done: Some(done), ..
            } = error.0
        {
            // The bridge is gone already.
            let _ = done.send(());
        }
    }

    fn set_live(&mut self, live: Option<Live>) {
        // A mod that runs the emoji picker alone shows nothing of the friends feature: the page
        // keeps its own notifications for it (CHAT-EMOJI).
        let was = self.live.as_ref().is_some_and(|live| !live.quiet);
        let voice_was = self.live.as_ref().is_some_and(|live| live.voice);
        // SQOL-O: a connection that goes takes its text field's keyboard with it.
        if self.live.as_ref().is_some_and(|live| live.text_focus) {
            (self.typing)(false);
        }
        self.live = live;
        if self.live.is_none()
            && let Some(pending) = self.pending_connect.take()
        {
            // The mod went before it answered.
            let _ = pending
                .reply
                .send(ConnectOutcome::unavailable("no-overlay"));
        }
        let now = self.live.as_ref().is_some_and(|live| !live.quiet);
        // OVL-SOC2: the kinds go with the connection: before it comes (the hub tells them with it), after it went.
        if now {
            self.report_kinds();
        }
        if was != now {
            (self.connected)(now);
        }
        if !now {
            self.report_kinds();
        }
        let voice_now = self.live.as_ref().is_some_and(|live| live.voice);
        if voice_was != voice_now {
            (self.voice_shown)(voice_now);
        }
        if was && self.live.is_none() {
            (self.host)(HostSignal::Gone);
        }
    }

    /// Takes a new view; whether someone now wears another crew tag than before (or none), or
    /// shows other profile badges (BADGES-UI).
    fn set_view(&mut self, view: Arc<SocialView>) -> bool {
        self.codeless = self.social.codeless_offered();
        let link = self.codeless && self.game.is_some();
        let scene = scene_of(&view, &self.config, &self.worlds, link, &self.subs);
        let senders_changed = scene.wears_differ(&self.scene)
            || scene.marks_differ(&self.scene)
            || scene.next_differs(&self.scene);
        self.scene = scene;
        self.view = view;
        self.warm_pictures();
        senders_changed
    }

    /// OVL-AVATARS (REL-209): the player's and their friends' pictures are prepared as soon as a mod that draws them
    /// is connected, so the first card a friend brings has the picture, not the letter. The shared cache keeps them
    /// for every game; only ones not kept yet are fetched, and nothing while no such mod is connected.
    fn warm_pictures(&self) {
        if !self.live.as_ref().is_some_and(|live| live.avatars) || !self.scene.signed_in {
            return;
        }
        let me = std::iter::once(self.scene.me_id.as_str());
        let friends = self.scene.friends.iter().map(|friend| friend.id.as_str());
        let pictures: Vec<Picture> = me
            .chain(friends)
            .filter_map(|id| self.scene.picture(id).flatten().cloned())
            .take(crate::avatar::WARM)
            .collect();
        if !pictures.is_empty() {
            self.pictures.warm(pictures);
        }
    }

    /// Someone took off their crew tag or wears another (TEAM6-O), or their badges changed
    /// (BADGES-UI): the messages the panel shows carry the old ones, so the conversation on screen
    /// comes again (only to a mod that draws tags or badges; the next `open-conv` refreshes any
    /// other).
    fn reshow_open_conversation(&self) {
        let Some(live) = &self.live else {
            return;
        };
        // Only crew chat names its senders.
        let Some(conv) = live.open.as_deref().filter(|conv| {
            live.panel && (live.tags || live.marks || live.people4) && self.scene.is_crew_conv(conv)
        }) else {
            return;
        };
        let page = self.social.chat_page(conv);
        self.send(vec![feed::history_frame(&page, &self.scene, live.listener)]);
    }

    /// The live mod's language and features (an older one's, while none is connected).
    fn listener(&self) -> Listener {
        self.live
            .as_ref()
            .map_or_else(Listener::default, |live| live.listener)
    }

    fn send(&self, mut frames: Vec<ToGame>) {
        if let Some(live) = &self.live
            && live.quiet
        {
            // The emoji picker alone: its words (the greeting names the language) and its list; the
            // crew capes need no panel.
            frames.retain(|frame| {
                matches!(
                    frame,
                    ToGame::Welcome { .. }
                        | ToGame::Emojis { .. }
                        | ToGame::Capes { .. }
                        | ToGame::CapesNew {}
                        | ToGame::CapesOff {}
                )
            });
        }
        if let Some(live) = &self.live
            && !frames.is_empty()
        {
            let _ = self.control.send(Control::Send {
                conn: live.conn,
                frames,
            });
        }
    }

    fn refresh(&mut self) {
        let Some(live) = self.live.as_mut() else {
            return;
        };
        let frames = live
            .mirror
            .update(&self.scene, &self.launcher, self.config.reduced_motion);
        self.send(frames);
    }

    fn on_msg(&mut self, msg: Msg) {
        match msg {
            Msg::View(view) => {
                let wears_changed = self.set_view(view);
                self.refresh();
                // "Rahatsız etmeyin" may have changed whose missed call card shows (OVL-SOC2).
                self.report_kinds();
                if wears_changed {
                    // After the cards (in the refresh), so every chip it names is known.
                    self.reshow_open_conversation();
                }
                self.drop_stale_permit();
                // A name may have changed (a new friend, a renamed crew).
                self.refresh_voice();
                // SQOL-O: a friend more or less, chat on or off: which chat the room shows.
                self.refresh_room_chat();
                // Someone the mod draws chose another picture.
                self.retell_avatars();
            }
            Msg::Chat(change) => self.on_chat(&change),
            Msg::Notice(notice) => self.on_notice(&notice),
            Msg::Typing(typing) => self.on_typing(&typing),
            Msg::Config(config) => {
                // Conversation mutes and the reduced-motion choice show in the panel.
                let emoji_changed = self.config.emoji != config.emoji;
                self.config = config;
                let senders_changed = self.set_view(Arc::clone(&self.view));
                self.refresh();
                if senders_changed {
                    // OVL-SOC 2: someone ignored (or not any more), a nickname: the lines on
                    // screen come again, and voice chat's names and rings follow.
                    self.reshow_open_conversation();
                    self.refresh_voice();
                }
                if emoji_changed {
                    self.send_emojis();
                }
            }
            Msg::Connect {
                target,
                label,
                sub,
                reply,
            } => self.on_connect(&target, label, sub.as_deref(), reply),
            Msg::Stop { .. } => {}
            Msg::Host(frames) => {
                if self.live.as_ref().is_some_and(|live| live.hosts) {
                    self.send(frames);
                }
            }
            Msg::Worlds(worlds) => {
                if self.worlds != worlds {
                    self.worlds = worlds;
                    self.set_view(Arc::clone(&self.view));
                    self.refresh();
                }
            }
            Msg::Language(lang) => self.set_language(lang),
            Msg::Emojis(emojis) => {
                self.emojis = emojis;
                self.send_emojis();
            }
            Msg::SubServers(subs) => {
                self.subs = subs;
                self.set_view(Arc::clone(&self.view));
                self.refresh();
            }
            Msg::Voice(state, ring_in_game) => {
                self.voice = Some((state, ring_in_game));
                // Its own speaking flags are the newest now.
                self.voice_speaking = None;
                self.refresh_voice();
                // SQOL-O: the room's chat follows the room.
                self.refresh_room_chat();
                // A card in the room (a friend's friend) may show another picture.
                self.retell_avatars();
            }
            Msg::Speaking(speaking) => {
                self.on_speaking(&speaking);
                self.voice_speaking = Some(speaking);
            }
            Msg::VoiceNotice(notice) => self.on_voice_notice(&notice),
            Msg::ShareNotice(notice) => self.on_share_notice(&notice),
            Msg::RoomChat(event) => self.on_room_event(&event),
            Msg::Capes(on) => self.switch_capes(on),
            Msg::CapesChanged => {
                if self.shows_capes() {
                    self.capes.changed();
                    self.send(vec![ToGame::CapesNew {}]);
                }
            }
        }
    }

    // --- crew capes (CREW-CAPE) -------------------------------------------------------------------

    /// The launcher's switch is on and the mod draws capes.
    fn shows_capes(&self) -> bool {
        self.capes.on && self.live.as_ref().is_some_and(|live| live.capes)
    }

    /// The launcher's switch: the welcome says it, and a mod that had capes drops them at once.
    fn switch_capes(&mut self, on: bool) {
        if self.capes.on == on {
            return;
        }
        let had = self.shows_capes();
        self.capes.on = on;
        if let Some(live) = self.live.as_mut() {
            live.mirror.set_capes(on && live.capes);
        }
        if had {
            self.capes.forget();
            self.send(vec![ToGame::CapesOff {}]);
        }
        self.refresh();
    }

    /// The players the mod sees now: the app says who wears what ([`Self::on_capes`]).
    fn on_cape_who(&mut self, names: Vec<String>) {
        if !self.shows_capes() {
            return;
        }
        let now = Instant::now();
        if full(
            &mut self.capes.recent,
            now,
            capes::ASK_WINDOW,
            capes::MAX_ASKS,
        ) {
            tracing::debug!("the overlay asked about crew capes too often");
            return;
        }
        self.capes.recent.push_back(now);
        self.capes.ask(names);
    }

    fn on_capes(&mut self, answer: CapesAnswer) {
        if self.live.is_some() {
            let frames = self.capes.frames(answer);
            self.send(frames);
        }
    }

    // --- voice chat (VOICE-O) ----------------------------------------------------------------------

    /// `voice` to a mod that shows voice chat, when what it shows changed (the state, a name, or the
    /// overlay's language: a crew's "Oda 2" is "Room 2" in English).
    fn refresh_voice(&mut self) {
        if !self.live.as_ref().is_some_and(|live| live.voice) {
            return;
        }
        let english = self.listener().english;
        let Some((state, ring_in_game)) = &self.voice else {
            return;
        };
        let scene = &self.scene;
        let mut view = voice::view_of(
            state,
            *ring_in_game,
            self.voice_speaking.as_ref(),
            english,
            |id| scene.name_of(id).map(str::to_owned),
            |id| scene.crew_name(id).map(str::to_owned),
        );
        // SOC-NEXT §3.7 (OVL-SOC 2): someone the player ignores rings nowhere in the game (the
        // launcher's ring keeps quiet for them too).
        view.rings.retain(|ring| !scene.is_ignored(&ring.from));
        view.sound &= !view.rings.is_empty();
        // OVL-SOC (V21): the crews' rooms, worked out only for a mod that shows them.
        let crews = self
            .live
            .as_ref()
            .is_some_and(|live| live.voice_rooms)
            .then(|| {
                voice::crews_of(
                    state,
                    scene.crews.iter().map(|crew| crew.id.as_str()),
                    english,
                    |id| scene.name_of(id).map(str::to_owned),
                )
            });
        // OVL-SHARE: screen sharing, worked out only for a mod that shows it.
        let share = self
            .live
            .as_ref()
            .is_some_and(|live| live.share)
            .then(|| voice::share_of(state));
        let mut frames = Vec::new();
        if let Some(live) = self.live.as_mut() {
            frames.extend(live.voice_mirror.update(view));
            if let Some(crews) = crews {
                frames.extend(live.voice_mirror.update_crews(crews));
            }
            if let Some(share) = share {
                frames.extend(live.voice_mirror.update_share(share));
            }
        }
        if !frames.is_empty() {
            self.send(frames);
        }
    }

    /// `voice-speaking` to a mod that shows voice chat, when the speakers changed while the player
    /// is in a room.
    fn on_speaking(&mut self, speaking: &VoiceSpeaking) {
        let frame = self
            .live
            .as_mut()
            .filter(|live| live.voice)
            .and_then(|live| live.voice_mirror.speaking(speaking));
        if let Some(frame) = frame {
            self.send(vec![frame]);
        }
    }

    /// `voice-notice` to a mod that shows voice chat (the ones the game says at all).
    fn on_voice_notice(&self, notice: &VoiceNotice) {
        if !self.live.as_ref().is_some_and(|live| live.voice) {
            return;
        }
        // OVL-SOC2: a missed call is a card of its own in a mod that draws it (never on "Rahatsız
        // etmeyin", never from someone ignored); the launcher's notification then stays quiet.
        if let VoiceNotice::Missed { from, room } = notice {
            let shows = self
                .live
                .as_ref()
                .is_some_and(|live| live.said.cards2 && live.shows(ToastKind::Missed));
            // OVL-SHARE: not while the game is in the player's share (the launcher's list keeps it).
            if shows && !self.scene.dnd && !self.scene.is_ignored(from) && !self.private() {
                let title = self
                    .scene
                    .nickname_of(from)
                    .or_else(|| self.scene.name_of(from))
                    .unwrap_or_default()
                    .to_owned();
                self.send(vec![ToGame::Toast(ToastView {
                    kind: ToastKind::Missed,
                    key: format!("missed:{room}"),
                    title,
                    body: String::new(),
                    conv: None,
                    crew: None,
                    sticker: None,
                    badge: None,
                    marks: self.scene.marks_of(from).to_vec(),
                    by: (!from.is_empty()).then(|| from.clone()),
                    at: None,
                    mode: None,
                })]);
            }
            return;
        }
        let scene = &self.scene;
        if let Some(view) = voice::notice_of(notice, |id| scene.name_of(id).map(str::to_owned)) {
            self.send(vec![ToGame::VoiceNotice(view)]);
        }
    }

    /// OVL-SHARE: `voice-notice` (`share-*`) to a mod that shows screen sharing.
    fn on_share_notice(&self, notice: &ShareNotice) {
        if !self
            .live
            .as_ref()
            .is_some_and(|live| live.voice && live.share)
        {
            return;
        }
        if let Some(view) = voice::share_notice_of(notice) {
            self.send(vec![ToGame::VoiceNotice(view)]);
        }
    }

    /// OVL-SHARE: cards keep their words to themselves: the game is in the player's share and
    /// they hide notifications while sharing ([`voice::private`]).
    fn private(&self) -> bool {
        voice::private(
            self.voice.as_ref().map(|(state, _)| state.as_ref()),
            self.share_quiet.load(Ordering::SeqCst),
        )
    }

    /// A press in the game's voice chat: checked against the newest state, at most
    /// [`VOICE_BURST`] in [`VOICE_WINDOW`], then the launcher's voice chat carries it out; the mod
    /// hears how one with a result of its own went (`voice-result`). Only from a mod that shows
    /// voice chat.
    fn on_voice_press(&mut self, frame: &FromGame) {
        let Some(conn) = self
            .live
            .as_ref()
            .filter(|live| live.voice)
            .map(|live| live.conn)
        else {
            return;
        };
        let scene = &self.scene;
        let state = self.voice.as_ref().map(|(state, _)| state.as_ref());
        // OVL-SOC: a crew room's "Katıl" only from a mod that shows the crews' rooms.
        if matches!(frame, FromGame::VoiceJoin { .. })
            && !self.live.as_ref().is_some_and(|live| live.voice_rooms)
        {
            return;
        }
        // OVL-SHARE: sharing's presses only from a mod that shows it (SQOL-O's "Duraklat" too).
        if matches!(
            frame,
            FromGame::VoiceShareGame {}
                | FromGame::VoiceShareStop { .. }
                | FromGame::VoiceShareHold { .. }
        ) && !self.live.as_ref().is_some_and(|live| live.share)
        {
            return;
        }
        let Some(checked) = voice::check(
            frame,
            state,
            |id| scene.friend(id).is_some(),
            |id| scene.crews.iter().any(|crew| crew.id == id),
        ) else {
            return;
        };
        let act = match checked {
            Ok(act) => act,
            Err(refused) => {
                tracing::debug!(act = ?refused.act, why = ?refused.why, "a voice press from the game names nothing now");
                if let Some(frame) = voice::refused_result(&refused) {
                    self.send(vec![frame]);
                }
                return;
            }
        };
        let now = Instant::now();
        // A press that only closes (the microphone off, deafened, leaving, a decline) is never held
        // back: a flood of them can do no harm, and the player must always be able to go quiet
        // (SQOL-O: "Duraklat" hides the stream at once too).
        let closes = matches!(
            act,
            VoiceAct::Mute(true)
                | VoiceAct::Deaf(true)
                | VoiceAct::Leave
                | VoiceAct::Decline { .. }
                | VoiceAct::ShareStop { .. }
                | VoiceAct::ShareHold { on: true, .. }
        );
        let doing = if !closes && full(&mut self.recent_voice, now, VOICE_WINDOW, VOICE_BURST) {
            Err(VoiceRefusal::RateLimited)
        } else {
            if !closes {
                self.recent_voice.push_back(now);
            }
            (self.voice_act)(act.clone()).ok_or(VoiceRefusal::Off)
        };
        let doing = match doing {
            Ok(doing) => doing,
            Err(why) => {
                tracing::debug!(?why, "a voice press from the game did not go");
                if let Some(frame) = voice::result_of(&act, &VoiceAnswer::refused(why)) {
                    self.send(vec![frame]);
                }
                return;
            }
        };
        tracing::debug!(act = ?act.result_name(), "a voice press from the in-game overlay");
        let control = self.control.clone();
        tokio::spawn(async move {
            let answer = doing.await;
            if let Some(frame) = voice::result_of(&act, &answer) {
                let _ = control.send(Control::Send {
                    conn,
                    frames: vec![frame],
                });
            }
        });
    }

    /// SHARE-LIVE: the hover card's still picture of share `n` of `u` in `room`, from a mod that
    /// shows sharing. Only for a share the state shows (the player's room, or someone live in a
    /// crew room the mod was shown) and a few a minute; anything else is answered `none` without
    /// asking. The picture is made a PNG off the session's task.
    fn on_voice_thumb(&mut self, room: String, u: String, n: u8) {
        let Some(conn) = self
            .live
            .as_ref()
            .filter(|live| live.voice && live.share)
            .map(|live| live.conn)
        else {
            return;
        };
        let allowed = self
            .voice
            .as_ref()
            .is_some_and(|(state, _)| voice::thumb_allowed(state, &room, &u, n));
        let now = Instant::now();
        let asking = if allowed && !full(&mut self.recent_thumbs, now, THUMB_WINDOW, THUMB_BURST) {
            (self.voice_thumb)(room.clone(), u.clone(), n)
        } else {
            None
        };
        let Some(asking) = asking else {
            self.send(vec![voice::thumb_frame(
                room,
                u,
                n,
                &pl_social::VoiceThumb::None,
            )]);
            return;
        };
        self.recent_thumbs.push_back(now);
        let control = self.control.clone();
        tokio::spawn(async move {
            let answer = asking.await;
            let frame =
                tokio::task::spawn_blocking(move || voice::thumb_frame(room, u, n, &answer)).await;
            if let Ok(frame) = frame {
                let _ = control.send(Control::Send {
                    conn,
                    frames: vec![frame],
                });
            }
        });
    }

    /// CHAT-EMOJI (E3): the emoji picker's switch and the server's emojis, to a mod that has the
    /// picker.
    fn send_emojis(&self) {
        if self.live.as_ref().is_some_and(|live| live.emojis) {
            self.send(vec![self.emojis_frame()]);
        }
    }

    fn emojis_frame(&self) -> ToGame {
        ToGame::Emojis {
            on: self.config.emoji,
            hosts: self.emojis.hosts.clone(),
            emojis: self.emojis.emojis.clone(),
        }
    }

    /// CHAT-EMOJI (E4): the player switched the emoji picker in the overlay's settings. It holds at
    /// once (the answer is `emojis` with the switch) and the launcher keeps it. Only from a mod that
    /// has the picker.
    fn on_emoji_switch(&mut self, on: bool) {
        if !self.live.as_ref().is_some_and(|live| live.emojis) {
            return;
        }
        if self.config.emoji != on {
            tracing::info!(on, "the chat's emoji picker was switched in the game");
            self.config.emoji = on;
            (self.emoji_switched)(on);
        }
        self.send_emojis();
    }

    /// OVL-LANG: the overlay speaks `lang` from now on. A mod whose words follow the launcher is
    /// greeted again in it (its panel builds itself anew and asks for the open conversation again);
    /// an older mod keeps the language its hello named.
    fn set_language(&mut self, lang: Lang) {
        if self.lang == lang {
            return;
        }
        self.lang = lang;
        let Some(live) = self.live.as_mut().filter(|live| live.langs) else {
            return;
        };
        tracing::info!(lang = lang.code(), "the in-game overlay's language changed");
        live.listener.english = lang == Lang::En;
        live.mirror.set_lang(Some(lang));
        self.refresh();
        // A crew's "Oda 2" is "Room 2" in English: the room's title and the crews' rooms follow.
        self.refresh_voice();
    }

    /// SKIN1-O: a Projects server asked the game whether its launcher vouches for the player
    /// (`projects:link`), and the mod needs the permit for its account `name`. Answered with the
    /// permit held for that account, a new one from the service, or `link-clear`: not signed in to
    /// friends, codeless linking off, or another account than the one this game was started with.
    fn on_link_want(&mut self, name: &str) {
        let Some(live) = self.live.as_mut().filter(|live| live.links) else {
            return;
        };
        let now = Instant::now();
        if live
            .link_wanted_at
            .is_some_and(|at| now.duration_since(at) < LINK_WANT_GAP)
        {
            // A stuck mod: the answer to the last one is on its way.
            return;
        }
        live.link_wanted_at = Some(now);
        // The account the game was started with, as the launcher spells it.
        let game = self
            .game
            .clone()
            .filter(|game| !name.is_empty() && game.eq_ignore_ascii_case(name));
        let Some(name) = game.filter(|_| self.scene.signed_in && self.codeless) else {
            self.send(vec![ToGame::LinkClear]);
            return;
        };
        let held = self.permit.as_ref().filter(|permit| {
            permit.me_id == self.scene.me_id
                && permit.name == name
                && permit.expires_at - now_ms() / 1000 > PERMIT_MARGIN_SECS
        });
        if let Some(permit) = held {
            self.send(vec![permit.offer()]);
            return;
        }
        if self.permit_asking {
            return;
        }
        if self.permits_opened >= MAX_PERMITS {
            tracing::info!("no more codeless linking permits for this game");
            self.send(vec![ToGame::LinkClear]);
            return;
        }
        self.permit_asking = true;
        self.permits_opened += 1;
        let asking = self.social.codeless_permit(&name);
        let answers = self.permit_tx.clone();
        let me_id = self.scene.me_id.clone();
        tokio::spawn(async move {
            let intent = asking.await;
            let _ = answers.send(PermitAnswer {
                name,
                me_id,
                intent,
            });
        });
    }

    /// The service answered: the mod gets the permit, or hears there is none. A permit that came
    /// back for a friends account signed out meanwhile is dropped.
    fn on_permit(&mut self, answer: PermitAnswer) {
        self.permit_asking = false;
        let current = self.scene.signed_in && self.codeless && answer.me_id == self.scene.me_id;
        let links = self.live.as_ref().is_some_and(|live| live.links);
        match answer.intent {
            Some(intent) if current => {
                let permit = Permit {
                    name: answer.name,
                    nonce: Secret::new(intent.nonce),
                    expires_at: intent.expires_at,
                    me_id: answer.me_id,
                };
                if links {
                    self.send(vec![permit.offer()]);
                }
                self.permit = Some(permit);
            }
            _ => {
                if links {
                    self.send(vec![ToGame::LinkClear]);
                }
            }
        }
    }

    /// A permit of another friends account, or held while codeless linking went off, is worth
    /// nothing: the mod forgets it too.
    fn drop_stale_permit(&mut self) {
        let stale = self.permit.as_ref().is_some_and(|permit| {
            !self.scene.signed_in || !self.codeless || permit.me_id != self.scene.me_id
        });
        if !stale {
            return;
        }
        self.permit = None;
        if self.live.as_ref().is_some_and(|live| live.links) {
            self.send(vec![ToGame::LinkClear]);
        }
    }

    /// The game this session served is gone: a permit it opened stops working (spent or not).
    fn close_permit(&mut self) {
        self.permit = None;
        if self.permits_opened == 0 {
            return;
        }
        self.permits_opened = 0;
        tokio::spawn(self.social.codeless_close());
    }

    /// "Bağlan", which the player chose and confirmed in the launcher: the game joins the server
    /// itself instead of restarting. Only Projects or an address shared now, one at a time, and
    /// only to a mod that can.
    fn on_connect(
        &mut self,
        target: &str,
        label: Option<String>,
        sub: Option<&str>,
        reply: oneshot::Sender<ConnectOutcome>,
    ) {
        // One at a time: an earlier one still counts until it is answered, given up by its caller
        // or older than the wait (checked here: nothing ticks meanwhile).
        if let Some(pending) = &self.pending_connect
            && !pending.reply.is_closed()
            && pending.asked.elapsed() < CONNECT_WAIT
        {
            let _ = reply.send(ConnectOutcome::unavailable("busy"));
            return;
        }
        self.pending_connect = None;
        let refused = match &self.live {
            None => Some("no-overlay"),
            Some(live) if !live.connects => Some("unsupported"),
            // A friend's world needs a mod that shows its label instead of the address (HOST1).
            Some(live) if label.is_some() && !live.hosts => Some("unsupported"),
            Some(_) => None,
        };
        if let Some(reason) = refused {
            let _ = reply.send(ConnectOutcome::unavailable(reason));
            return;
        }
        let target = match &label {
            // The launcher's own way to a friend's world: `127.0.0.1` and nothing else (H12).
            Some(_) => feed::server_address(target).filter(|(host, _)| host == "127.0.0.1"),
            None => self.scene.connect_target(target),
        };
        let Some((host, port)) = target else {
            tracing::info!("the launcher did not send the game to a server nobody shares");
            let _ = reply.send(ConnectOutcome::unavailable("not-allowed"));
            return;
        };
        // Where the call waits behind the lobby; one Studio does not list leads to the lobby.
        let route = sub
            .filter(|_| label.is_none() && pl_social::is_projects_host(&host))
            .and_then(|id| feed::route_in(&self.subs, id));
        self.next_connect += 1;
        let id = self.next_connect.to_string();
        if label.is_some() {
            tracing::info!("the game joins a friend's world the player chose");
        } else {
            tracing::info!(%host, port, "the game joins a server the player chose in the launcher");
        }
        self.send(vec![ToGame::Connect {
            id: id.clone(),
            host,
            port,
            label,
            route,
        }]);
        self.pending_connect = Some(PendingConnect {
            id,
            asked: Instant::now(),
            reply,
        });
    }

    fn on_chat(&mut self, change: &ChatChangeView) {
        let listener = self.listener();
        let out = feed::chat_frames(change, &self.scene, &mut self.sends, listener);
        for key in &out.discard {
            self.social.chat_discard(key);
        }
        let open_here = self
            .live
            .as_ref()
            .is_some_and(|live| live.panel && live.open.as_deref() == Some(change.conv.as_str()));
        if out.arrived && open_here {
            // The panel shows it: it is read, as it would be on the launcher's chat page.
            self.social.chat_read(&change.conv);
        }
        self.send(out.frames);
        if open_here {
            // A message that came onto the panel's screen with a link gets its card, once.
            self.ask_cards(&change.conv, change.upsert.iter().rev(), usize::MAX);
        }
    }

    /// Asks for the cards of messages the panel shows (CHAT2 §9.3: each device once, only for what
    /// comes on screen): one task asks them in turn; each message comes back with its card.
    fn ask_cards<'a>(
        &mut self,
        conv: &str,
        messages: impl Iterator<Item = &'a ChatMessageView>,
        max: usize,
    ) {
        if !self.listener().chat2 {
            return;
        }
        let now = now_ms();
        let mut asks = Vec::new();
        for message in messages {
            if asks.len() >= max || self.carded.len() >= CARDS_PER_SESSION {
                break;
            }
            if feed::wants_card(message, &self.scene, now)
                && self.carded.insert((conv.to_owned(), message.key.clone()))
            {
                asks.push(self.social.chat_unfurl(conv, &message.key));
            }
        }
        if asks.is_empty() {
            return;
        }
        tokio::spawn(async move {
            for ask in asks {
                if let Err(error) = ask.await {
                    tracing::debug!(%error, "no card for a link in the in-game overlay");
                }
            }
        });
    }

    fn on_notice(&mut self, notice: &SocialNotice) {
        let Some(toast) = feed::toast_of(
            notice,
            &self.scene,
            &self.config.notify,
            now_ms(),
            self.listener(),
        ) else {
            return;
        };
        // OVL-SOC2: a kind the player turned off in the game says nothing there (the launcher's own
        // notification takes it), and a friend's online card shows once in ten minutes.
        if !self
            .live
            .as_ref()
            .is_some_and(|live| live.shows(toast.kind))
            || !self.online_due(&toast)
        {
            return;
        }
        // The conversation the panel shows says it in place.
        let shown = self.live.as_ref().is_some_and(|live| {
            live.panel && toast.conv.is_some() && live.open.as_deref() == toast.conv.as_deref()
        });
        if !shown {
            // OVL-SHARE: while the game is in the player's share, a card shows the stream nothing
            // private, or does not come (any mod: an older one draws the same neutral card).
            let toast = if self.private() {
                voice::keep_private(toast)
            } else {
                Some(toast)
            };
            let Some(toast) = toast else {
                return;
            };
            self.send(vec![ToGame::Toast(toast)]);
        }
        // An AFK notice the game showed was seen: the phone stays quiet (AFKPLUS).
        if let SocialNotice::AfkNotice { notice } = notice
            && self.live.is_some()
        {
            self.social.afk_seen(&notice.id);
        }
    }

    /// OVL-SOC2: whether a friend's online card may show now: once in [`ONLINE_GAP`] per friend
    /// (the launcher's throttle), "Projects'e girdi" right after "çevrimiçi" taking its place. Any
    /// other card always.
    fn online_due(&mut self, toast: &ToastView) -> bool {
        if !matches!(toast.kind, ToastKind::Online | ToastKind::Projects) {
            return true;
        }
        let Some(id) = toast.by.as_deref() else {
            return true;
        };
        let now = Instant::now();
        self.online_told
            .retain(|_, at| now.duration_since(*at) < ONLINE_GAP);
        match self.online_told.get(id) {
            Some(at) => {
                toast.kind == ToastKind::Projects && now.duration_since(*at) < ONLINE_UPGRADE
            }
            None => {
                self.online_told.insert(id.to_owned(), now);
                true
            }
        }
    }

    /// "Yazıyor…" reaches the game only while its panel is open (nothing to show otherwise) and
    /// only a mod that knows it.
    fn on_typing(&mut self, typing: &ChatTypingView) {
        let Some(live) = &self.live else {
            return;
        };
        if !live.listener.chat2
            || !live.panel
            || !self.scene.offers(|extras| extras.typing)
            || typing.by == self.scene.me_id
            || self.scene.is_blocked(&typing.by)
        {
            return;
        }
        let name = self
            .scene
            .sender(&typing.conv, &typing.by, self.listener().english);
        self.send(vec![ToGame::Typing {
            conv: typing.conv.clone(),
            by: typing.by.clone(),
            name,
        }]);
    }

    fn on_event(&mut self, event: BridgeEvent) {
        match event {
            BridgeEvent::Connected {
                conn,
                mod_version,
                minecraft,
                language,
                features,
            } => {
                tracing::info!(
                    conn,
                    mod_version,
                    minecraft,
                    language,
                    ?features,
                    "the in-game overlay connected"
                );
                let tags = features.iter().any(|f| f == FEATURE_TAGS);
                let people2 = features.iter().any(|f| f == FEATURE_PEOPLE2);
                // The crew rows build on the whole person menu.
                let people3 = people2 && features.iter().any(|f| f == FEATURE_PEOPLE3);
                // OVL-SOC 2's requests and status switcher build on it too.
                let people4 = people3 && features.iter().any(|f| f == FEATURE_PEOPLE4);
                let langs = features.iter().any(|f| f == FEATURE_LANG);
                let marks = features.iter().any(|f| f == FEATURE_MARKS);
                // OVL-SOC2: the management builds on OVL-SOC 2's people (an older mod says none).
                let said = if people4 {
                    Said::from_hello(&features)
                } else {
                    Said {
                        chat3: features.iter().any(|f| f == protocol::FEATURE_CHAT3),
                        cards2: features.iter().any(|f| f == protocol::FEATURE_CARDS2),
                        ..Said::default()
                    }
                };
                let mut mirror = Mirror::for_mod(tags, people2)
                    .with_people3(people3)
                    .with_people4(people4)
                    .with_marks(marks)
                    .with_said(said);
                mirror.set_lang(langs.then_some(self.lang));
                let capes = features.iter().any(|f| f == FEATURE_CAPES);
                mirror.set_capes(capes && self.capes.on);
                let frames = mirror.greet(&self.scene, &self.launcher, self.config.reduced_motion);
                // A reconnect forgets a "Bağlan" the earlier connection never answered.
                if let Some(pending) = self.pending_connect.take() {
                    let _ = pending
                        .reply
                        .send(ConnectOutcome::unavailable("no-overlay"));
                }
                let hosts = features.iter().any(|f| f == FEATURE_HOST);
                let emojis = features.iter().any(|f| f == FEATURE_EMOJI);
                let quiet = features.iter().any(|f| f == FEATURE_PANEL_OFF);
                self.set_live(Some(Live {
                    conn,
                    mirror,
                    panel: false,
                    open: None,
                    connects: features.iter().any(|f| f == FEATURE_CONNECT),
                    listener: Listener::from_hello(&language, &features, self.lang),
                    typed_at: None,
                    hosts,
                    tags,
                    marks,
                    links: features.iter().any(|f| f == FEATURE_LINK),
                    link_wanted_at: None,
                    people: features.iter().any(|f| f == FEATURE_PEOPLE),
                    people2,
                    people3,
                    people4,
                    langs,
                    emojis,
                    quiet,
                    // A mod with the emoji picker alone shows nothing of voice chat.
                    voice: !quiet && features.iter().any(|f| f == FEATURE_VOICE),
                    voice_rooms: !quiet
                        && features.iter().any(|f| f == FEATURE_VOICE)
                        && features.iter().any(|f| f == FEATURE_VOICE_ROOMS),
                    share: !quiet
                        && features.iter().any(|f| f == FEATURE_VOICE)
                        && features.iter().any(|f| f == protocol::FEATURE_SHARE),
                    rchat: !quiet
                        && features.iter().any(|f| f == FEATURE_VOICE)
                        && features.iter().any(|f| f == FEATURE_RCHAT),
                    text_focus: !quiet && features.iter().any(|f| f == FEATURE_TEXT_FOCUS),
                    voice_mirror: VoiceMirror::default(),
                    avatars: !quiet && features.iter().any(|f| f == FEATURE_AVATARS),
                    capes,
                    said,
                    cards_off: HashSet::new(),
                    cards_known: false,
                }));
                // A new connection keeps no pictures: it asks again (the launcher has them ready).
                self.told.clear();
                self.told_order.clear();
                self.warm_pictures();
                self.capes.forget();
                self.send(frames);
                self.send_emojis();
                self.refresh_voice();
                // SQOL-O: the room's chip, when the room's chat shows as one.
                self.greet_room_chat();
                // SQOL-O: a mod that can say when a text field has the keyboard is asked to.
                if self.live.as_ref().is_some_and(|live| live.text_focus) {
                    self.send(vec![ToGame::KeysGuard {}]);
                }
                (self.host)(HostSignal::Connected { hosts });
            }
            BridgeEvent::Frame { conn, frame } => {
                if self.live.as_ref().is_some_and(|live| live.conn == conn) {
                    self.on_frame(frame);
                }
            }
            BridgeEvent::Disconnected { conn } => {
                if self.live.as_ref().is_some_and(|live| live.conn == conn) {
                    tracing::info!(conn, "the in-game overlay went away");
                    self.set_live(None);
                }
            }
        }
    }

    fn on_frame(&mut self, frame: FromGame) {
        match frame {
            FromGame::Panel { open } => {
                if let Some(live) = self.live.as_mut() {
                    live.panel = open;
                    if !open {
                        live.open = None;
                    }
                }
            }
            // SQOL-O: the voice room's chat is the launcher's voice chat's, never the friends'.
            FromGame::OpenConv { conv } if crate::rchat::room_of(&conv).is_some() => {
                self.on_room_open(conv);
            }
            FromGame::Send {
                cid,
                conv,
                text,
                sticker,
                ..
            } if crate::rchat::room_of(&conv).is_some() => {
                self.on_room_send(cid, &conv, &text, sticker.as_deref());
            }
            FromGame::React { conv, .. }
            | FromGame::Typing { conv }
            | FromGame::Edit { conv, .. }
            | FromGame::Delete { conv, .. }
                if crate::rchat::room_of(&conv).is_some() =>
            {
                tracing::debug!("the overlay asked for something the room's chat does not have");
            }
            FromGame::RoomDelete { conv, id } => self.on_room_delete(&conv, id),
            // SQOL-O: a text field in the game has the keyboard (only from a mod that said so).
            FromGame::TextFocus { on } => {
                if self.live.as_ref().is_some_and(|live| live.text_focus) {
                    (self.typing)(on);
                }
            }
            FromGame::RoomReport {
                conv,
                id,
                reason,
                note,
            } => self.on_room_report(&conv, id, &reason, &note),
            FromGame::OpenConv { conv } => {
                let page = self.social.chat_page(&conv);
                self.send(vec![feed::history_frame(
                    &page,
                    &self.scene,
                    self.listener(),
                )]);
                self.social.chat_read(&conv);
                if let Some(live) = self.live.as_mut() {
                    live.panel = true;
                    live.open = Some(conv.clone());
                }
                // The newest messages with links get their cards.
                self.ask_cards(&conv, page.messages.iter().rev(), CARDS_PER_OPEN);
            }
            FromGame::Send {
                cid,
                conv,
                text,
                reply,
                sticker,
            } => self.on_send(cid, &conv, &text, reply, sticker.as_deref()),
            FromGame::React { conv, sid, e, on } => self.on_react(conv, sid, e, on),
            FromGame::Typing { conv } => {
                let now = Instant::now();
                if let Some(live) = self.live.as_mut() {
                    if live
                        .typed_at
                        .is_some_and(|at| now.duration_since(at) < TYPING_GAP)
                    {
                        return;
                    }
                    live.typed_at = Some(now);
                }
                self.social.chat_typing(&conv);
            }
            FromGame::Answer { call, answer } => {
                let answer = match answer {
                    CallAnswer::Coming => SocialAnswer::Yes,
                    CallAnswer::Soon => SocialAnswer::Soon,
                    CallAnswer::Cant => SocialAnswer::No,
                };
                // The new counts come back in the next view.
                let answering = self.social.answer_call(&call, answer);
                tokio::spawn(async move {
                    if let Err(error) = answering.await {
                        tracing::info!(%error, "the overlay's call answer did not go");
                    }
                });
            }
            // HOST1: the player's world, to the launcher's world sharing (a mod that hosts only).
            frame @ (FromGame::HostWorld { .. }
            | FromGame::HostRequest { .. }
            | FromGame::HostPublished { .. }
            | FromGame::HostGuest { .. }
            | FromGame::HostInvite { .. }
            | FromGame::HostRemove { .. }
            | FromGame::HostStop { .. }
            | FromGame::HostMeet { .. }) => {
                if self.live.as_ref().is_some_and(|live| live.hosts) {
                    (self.host)(HostSignal::Frame(frame));
                }
            }
            // A friend who invited the player to their world: the launcher joins it (H15).
            FromGame::Join { friend }
                if self
                    .scene
                    .friend(&friend)
                    .is_some_and(|f| f.world.is_some()) =>
            {
                tracing::info!("the player joins a friend's world from the in-game overlay");
                (self.host)(HostSignal::Join { friend });
            }
            FromGame::Join { friend } => {
                if self.scene.friend(&friend).is_some_and(|f| f.joinable) {
                    // The game connects itself after its own question; an invite from that
                    // friend is answered by it.
                    for invite in self.scene.invites_from(&friend).to_vec() {
                        self.social.dismiss_invite(&invite);
                    }
                    tracing::info!("the player joins a friend from the in-game overlay");
                } else {
                    tracing::debug!("the overlay asked to join a friend who cannot be joined");
                }
            }
            FromGame::ConnectResult { id, ok, reason } => {
                let Some(pending) = self.pending_connect.take_if(|pending| pending.id == id) else {
                    return;
                };
                let outcome = if ok {
                    ConnectOutcome::Done
                } else if reason.is_empty() {
                    ConnectOutcome::unavailable("refused")
                } else {
                    ConnectOutcome::Unavailable { reason }
                };
                tracing::info!(?outcome, "the game answered the launcher's server switch");
                let _ = pending.reply.send(outcome);
            }
            FromGame::LinkWant { name } => self.on_link_want(&name),
            // OVL-UX: the friend menu (the player's own presses, after the mod's question where one
            // is asked).
            FromGame::Invite { friend } => self.on_invite(friend),
            FromGame::Discord { friend } => self.on_discord(friend),
            FromGame::Unfriend { friend } => {
                if self.person_allowed(&friend, FriendAction::Unfriend, Who::Friend, true) {
                    let doing = self.social.remove_friend(&friend);
                    self.settle(friend, FriendAction::Unfriend, doing);
                }
            }
            FromGame::Block { friend } => {
                // A friend, or a crewmate from crew chat (OVL-UX2): never anyone else.
                if self.person_allowed(&friend, FriendAction::Block, Who::FriendOrCrewmate, true) {
                    let doing = self.social.block(&friend);
                    self.settle(friend, FriendAction::Block, doing);
                }
            }
            FromGame::Report {
                friend,
                reason,
                note,
                block,
            } => self.on_report(friend, &reason, &note, block),
            // OVL-UX2: the rest of the launcher's person menu.
            FromGame::Favorite { friend, on } => self.on_mark(friend, on, FriendAction::Favorite),
            FromGame::Alert { friend, on } => self.on_mark(friend, on, FriendAction::Alert),
            FromGame::Move {
                friend,
                group,
                name,
            } => {
                if name.is_empty() {
                    self.on_move(friend, &group);
                } else {
                    self.on_move_new(friend, &group, &name);
                }
            }
            FromGame::CrewInvite { friend, crew } => self.on_crew_invite(friend, &crew),
            FromGame::AddFriend { friend } => self.on_add_friend(friend),
            FromGame::CrewMod { crew, friend, on } => {
                self.on_crew_row(&crew, friend, CrewRow::Moderator(on));
            }
            FromGame::CrewLead { crew, friend } => self.on_crew_row(&crew, friend, CrewRow::Lead),
            FromGame::CrewRemove { crew, friend } => {
                self.on_crew_row(&crew, friend, CrewRow::Remove);
            }
            FromGame::Lang { lang } => self.on_lang_pick(&lang),
            FromGame::Emoji { on } => self.on_emoji_switch(on),
            // VOICE-O: the player's presses in the game's voice chat.
            frame @ (FromGame::VoiceSet { .. }
            | FromGame::VoiceLeave {}
            | FromGame::VoiceAnswer { .. }
            | FromGame::VoiceVol { .. }
            | FromGame::VoiceLmute { .. }
            | FromGame::VoiceMod { .. }
            | FromGame::VoiceCall { .. }
            | FromGame::VoiceInvite { .. }
            // OVL-SOC: "Katıl" and "Yeni oda" in crew chat's "Sesli".
            | FromGame::VoiceJoin { .. }
            | FromGame::VoiceShareGame {}
            | FromGame::VoiceShareStop { .. }
            // SQOL-O: "Duraklat" / "Sürdür" on the player's share.
            | FromGame::VoiceShareHold { .. }) => self.on_voice_press(&frame),
            // SHARE-LIVE: a share's still picture for the hover card.
            FromGame::VoiceThumb { room, u, n } => self.on_voice_thumb(room, u, n),
            // OVL-SOC 2: the status switcher and the friend requests.
            FromGame::Status { status, preset } => self.on_status(&status, preset.as_deref()),
            FromGame::Request { id, accept } => self.on_request(id, accept),
            FromGame::AvatarWant { ids } => self.on_avatar_want(ids),
            FromGame::CapeWho { names } => self.on_cape_who(names),
            // OVL-SOC2: the friends page's, crews', plans' and own messages' management.
            FromGame::CancelRequest { id } => self.on_cancel_request(id),
            FromGame::Unblock { id } => self.on_unblock(id),
            FromGame::Find { code } => self.on_find(code),
            FromGame::AddCode { code } => self.on_add_code(code),
            FromGame::CrewAnswer { crew, accept } => self.on_crew_answer(crew, accept),
            FromGame::CrewAsk { crew, id, accept } => self.on_crew_ask(crew, id, accept),
            FromGame::CrewJoin { code } => self.on_crew_join(code),
            FromGame::CrewCall { crew } => self.on_crew_call(crew),
            FromGame::PlanAnswer { plan, answer } => self.on_plan_answer(plan, &answer),
            FromGame::PlanMake { crew, at, note } => self.on_plan_make(crew, at, &note),
            FromGame::Edit { conv, sid, text } => self.on_edit(conv, sid, &text),
            FromGame::Delete { conv, sid } => self.on_delete(conv, sid),
            FromGame::Cards { off } => self.on_cards(off),
            FromGame::NotifySet { key, on } => self.on_notify_set(&key, on),
            FromGame::Hello { .. } | FromGame::Unknown => {}
        }
    }

    /// OVL-AVATARS: the people whose faces the mod draws now and holds no picture for. Each is answered (their
    /// picture, or the letter), from the shared cache after the first time; a change is told by itself afterwards
    /// ([`Self::retell_avatars`]).
    fn on_avatar_want(&mut self, ids: Vec<String>) {
        if !self.live.as_ref().is_some_and(|live| live.avatars) {
            return;
        }
        // The mod asks only about faces it holds no picture for: a few frames a minute (a flood is not heard).
        let now = Instant::now();
        while self
            .recent_avatars
            .front()
            .is_some_and(|at| now.duration_since(*at) >= AVATAR_WANT_WINDOW)
        {
            self.recent_avatars.pop_front();
        }
        if self.recent_avatars.len() >= MAX_AVATAR_WANTS {
            return;
        }
        self.recent_avatars.push_back(now);
        for id in ids.into_iter().take(MAX_AVATAR_WANT) {
            if id.is_empty() || id.len() > 64 {
                continue;
            }
            self.tell_avatar(id);
        }
    }

    /// The pictures of the people the mod asked about that changed since (a new picture, none any more).
    fn retell_avatars(&mut self) {
        if self.told.is_empty() || !self.live.as_ref().is_some_and(|live| live.avatars) {
            return;
        }
        let changed: Vec<String> = self
            .told
            .iter()
            .filter(|(id, told)| avatar_version(self.picture_of(id).as_ref()) != **told)
            .map(|(id, _)| id.clone())
            .collect();
        for id in changed {
            self.tell_avatar(id);
        }
    }

    /// `id`'s picture by the launcher's rule: from the friend lists (their word wins, a letter too), else from
    /// voice chat's cards (a friend's friend in the player's room). [`AVATAR_ME`] is the player.
    fn picture_of(&self, id: &str) -> Option<Picture> {
        let id = if id == AVATAR_ME {
            self.scene.me_id.as_str()
        } else {
            id
        };
        if id.is_empty() {
            return None;
        }
        if let Some(known) = self.scene.picture(id) {
            return known.cloned();
        }
        let (state, _) = self.voice.as_ref()?;
        let card = state.profiles.iter().find(|card| card.id == id)?;
        crate::avatar::picture_of(&card.avatar, card.avatar_url.as_deref())
    }

    /// Tells the mod `id`'s picture now: the letter at once, a picture once it is prepared (fetched only from the
    /// launcher's picture hosts, once for every game).
    fn tell_avatar(&mut self, id: String) {
        let picture = self.picture_of(&id);
        let version = avatar_version(picture.as_ref());
        if self.told.insert(id.clone(), version.clone()).is_none() {
            self.told_order.push_back(id.clone());
            while self.told_order.len() > MAX_AVATARS_TOLD {
                if let Some(old) = self.told_order.pop_front() {
                    self.told.remove(&old);
                }
            }
        }
        self.avatar_n += 1;
        let n = self.avatar_n;
        let Some(conn) = self.live.as_ref().map(|live| live.conn) else {
            return;
        };
        let Some(picture) = picture else {
            self.send(vec![ToGame::Avatar {
                id,
                v: version,
                n,
                png: None,
            }]);
            return;
        };
        let pictures = Arc::clone(&self.pictures);
        let control = self.control.clone();
        tokio::spawn(async move {
            use base64::Engine;
            let png = pictures
                .prepared(&picture)
                .await
                .map(|png| base64::engine::general_purpose::STANDARD.encode(png.as_slice()));
            let _ = control.send(Control::Send {
                conn,
                frames: vec![ToGame::Avatar {
                    id,
                    v: version,
                    n,
                    png,
                }],
            });
        });
    }

    /// The status switcher in the game's panel (OVL-SOC 2): the launcher's page changes it as its
    /// own menu does (and keeps SOC-NEXT's timer); the next view tells the mod how it stands.
    /// SOC-NEXT's durations only while it is on, only for the two statuses that end.
    fn on_status(&mut self, status: &str, preset: Option<&str>) {
        if !self.live.as_ref().is_some_and(|live| live.people4) || !self.scene.signed_in {
            return;
        }
        if !matches!(status, "online" | "dnd" | "invisible") {
            return;
        }
        let preset = preset
            .filter(|_| self.config.next.is_some() && status != "online")
            .filter(|preset| matches!(*preset, "hour" | "eightHours" | "morning" | "forever"));
        let now = Instant::now();
        if full(&mut self.recent_people, now, PEOPLE_WINDOW, PEOPLE_BURST) {
            tracing::debug!("the overlay's status switch came too often");
            return;
        }
        self.recent_people.push_back(now);
        tracing::info!(
            status,
            ?preset,
            "the player's status from the in-game overlay"
        );
        (self.people)(PeopleChange::Status {
            status: status.to_owned(),
            preset: preset.map(str::to_owned),
        });
    }

    /// "Kabul et" or "Reddet" on a friend request in the game's list (OVL-SOC 2): only one the
    /// last `lists` named, while the friends service is connected.
    fn on_request(&mut self, id: String, accept: bool) {
        if !self.live.as_ref().is_some_and(|live| live.people4) {
            return;
        }
        let action = if accept {
            FriendAction::Accept
        } else {
            FriendAction::Decline
        };
        let now = Instant::now();
        let refused = if full(&mut self.recent_people, now, PEOPLE_WINDOW, PEOPLE_BURST) {
            Some(FriendRefusal::Rate)
        } else if !self
            .scene
            .lists
            .requests
            .iter()
            .any(|request| request.id == id)
        {
            Some(FriendRefusal::Failed)
        } else if !self.scene.online {
            Some(FriendRefusal::Offline)
        } else {
            None
        };
        if let Some(reason) = refused {
            self.friend_result(&id, action, false, Some(reason));
            return;
        }
        self.recent_people.push_back(now);
        tracing::info!(accept, "a friend request answered from the in-game overlay");
        if accept {
            let doing = self.social.accept(&id);
            self.settle(id, action, doing);
        } else {
            let doing = self.social.decline(&id);
            self.settle(id, action, doing);
        }
    }

    // --- OVL-SOC2: management from the game ---------------------------------------------------------

    /// The mod's newer features (none while no mod is connected).
    fn said(&self) -> Said {
        self.live.as_ref().map(|live| live.said).unwrap_or_default()
    }

    /// `done` to the live mod.
    fn done(&self, act: &'static str, id: &str, reason: Option<&'static str>) {
        self.send(vec![ToGame::Done {
            act,
            id: id.to_owned(),
            ok: reason.is_none(),
            reason,
            queued: false,
            wait: None,
        }]);
    }

    /// Whether a management press may go: the game has not sent too many (the person menu's ten
    /// seconds), it is about something the last lists named (`known`) and the friends service is
    /// connected. Otherwise the mod hears why at once.
    fn press_allowed(&mut self, act: &'static str, id: &str, known: bool) -> bool {
        let now = Instant::now();
        let refused = if full(&mut self.recent_people, now, PEOPLE_WINDOW, PEOPLE_BURST) {
            Some("rate")
        } else if !known {
            Some("gone")
        } else if !self.scene.online {
            Some("offline")
        } else {
            None
        };
        if let Some(reason) = refused {
            tracing::debug!(act, reason, "a management press from the game did not go");
            self.done(act, id, Some(reason));
            return false;
        }
        self.recent_people.push_back(now);
        true
    }

    /// Carries a press out in a task of its own; the mod hears how it went (`done`).
    fn settle_done(&self, act: &'static str, id: String, press: Manage) {
        let Some(conn) = self.live.as_ref().map(|live| live.conn) else {
            return;
        };
        let control = self.control.clone();
        let doing = self.social.manage(press);
        tracing::info!(act, "a management press from the in-game overlay");
        tokio::spawn(async move {
            let (reason, queued, wait) = match doing.await {
                Ok(Managed::Queued) => (None, true, None),
                Ok(Managed::Gone) => (Some("gone"), false, None),
                Ok(Managed::Call(outcome)) => match outcome {
                    pl_social::CallOutcome::Called => (None, false, None),
                    pl_social::CallOutcome::Wait { seconds } => {
                        (Some("wait"), false, Some(seconds))
                    }
                    pl_social::CallOutcome::Active => (Some("active"), false, None),
                    pl_social::CallOutcome::NeedsServer => (Some("needs-server"), false, None),
                    pl_social::CallOutcome::ServerHidden => (Some("server-hidden"), false, None),
                },
                Ok(_) => (None, false, None),
                Err(error) => {
                    tracing::info!(%error, act, "the overlay's management press did not go");
                    (Some(done_reason(&error)), false, None)
                }
            };
            let _ = control.send(Control::Send {
                conn,
                frames: vec![ToGame::Done {
                    act,
                    id,
                    ok: reason.is_none(),
                    reason,
                    queued,
                    wait,
                }],
            });
        });
    }

    /// "İsteği geri çek" on a request the player sent (`people5`).
    fn on_cancel_request(&mut self, id: String) {
        if !self.said().people5 {
            return;
        }
        let known = self.scene.lists.extra.outgoing.iter().any(|r| r.id == id);
        if self.press_allowed("cancel-request", &id, known) {
            self.settle_done("cancel-request", id.clone(), Manage::CancelRequest(id));
        }
    }

    /// "Engeli kaldır" (`people5`).
    fn on_unblock(&mut self, id: String) {
        if !self.said().people5 {
            return;
        }
        let known = self.scene.lists.extra.blocked.iter().any(|r| r.id == id);
        if self.press_allowed("unblock", &id, known) {
            self.settle_done("unblock", id.clone(), Manage::Unblock(id));
        }
    }

    /// "Bul" in "Ekle" (`people5` or `crews2`): what the code leads to, by the code as the mod sent
    /// it. A few lookups a minute (each counts against the service's daily quota); a code of a kind
    /// the mod cannot act on is no code.
    fn on_find(&mut self, code: String) {
        let said = self.said();
        if !(said.people5 || said.crews2) {
            return;
        }
        let none = |reason| {
            ToGame::Found(Box::new(FoundView {
                code: code.clone(),
                kind: "none",
                reason: Some(reason),
                ..FoundView::default()
            }))
        };
        // The limits first: a stream of codes that are none is not answered either.
        let now = Instant::now();
        if full(&mut self.recent_finds, now, FIND_WINDOW, FIND_BURST) {
            self.send(vec![none("rate")]);
            return;
        }
        self.recent_finds.push_back(now);
        let press = match code_of(&code) {
            Some(Code::Friend(friend)) if said.people5 => Manage::Lookup(friend),
            Some(Code::Crew(crew)) if said.crews2 && self.scene.has_crews() => {
                Manage::LookupCrew(crew)
            }
            Some(Code::Link(link)) if said.crews2 && self.scene.has_crews() => {
                Manage::LookupLink(link)
            }
            _ => {
                self.send(vec![none("invalid")]);
                return;
            }
        };
        if !self.scene.online {
            self.send(vec![none("offline")]);
            return;
        }
        // Only a code looked up here may be acted on (`add-code`, `crew-join`).
        self.found_codes.push_back(code.clone());
        while self.found_codes.len() > FOUND_KEPT {
            self.found_codes.pop_front();
        }
        let Some(conn) = self.live.as_ref().map(|live| live.conn) else {
            return;
        };
        let control = self.control.clone();
        let doing = self.social.manage(press);
        // A friend's nickname, as everywhere in the game.
        let nicknames: HashMap<String, String> = self
            .scene
            .friends
            .iter()
            .map(|friend| (friend.id.clone(), friend.name.clone()))
            .collect();
        tokio::spawn(async move {
            let found = match doing.await {
                Ok(Managed::Friend(lookup)) => FoundView {
                    code,
                    kind: "friend",
                    name: nicknames
                        .get(&lookup.profile.id)
                        .cloned()
                        .unwrap_or_else(|| lookup.profile.name.clone()),
                    id: lookup.profile.id,
                    relation: Some(match lookup.relation {
                        pl_social::Relation::None => "none",
                        pl_social::Relation::Friend => "friend",
                        pl_social::Relation::Outgoing => "outgoing",
                        pl_social::Relation::Incoming => "incoming",
                        pl_social::Relation::Blocked => "blocked",
                        pl_social::Relation::Myself => "self",
                    }),
                    ..FoundView::default()
                },
                Ok(Managed::Crew(crew)) => FoundView {
                    code,
                    kind: "crew",
                    id: crew.team_id,
                    name: crew.name,
                    relation: Some(match crew.relation {
                        pl_social::TeamRelation::None => "none",
                        pl_social::TeamRelation::Member => "member",
                        pl_social::TeamRelation::Elsewhere => "elsewhere",
                        pl_social::TeamRelation::Blocked => "blocked",
                        pl_social::TeamRelation::Full => "full",
                        pl_social::TeamRelation::Limit => "limit",
                    }),
                    members: Some(crew.members),
                    tag: crew.tag,
                    approval: crew.join == pl_social::JoinMode::Approval,
                    requested: crew.requested_at.is_some(),
                    ..FoundView::default()
                },
                Ok(_) => FoundView {
                    code,
                    kind: "none",
                    reason: Some("failed"),
                    ..FoundView::default()
                },
                Err(error) => FoundView {
                    code,
                    kind: "none",
                    reason: Some(match done_reason(&error) {
                        reason @ ("not-found" | "rate" | "offline") => reason,
                        _ => "failed",
                    }),
                    ..FoundView::default()
                },
            };
            let _ = control.send(Control::Send {
                conn,
                frames: vec![ToGame::Found(Box::new(found))],
            });
        });
    }

    /// "İstek gönder" to a friend code a `found` named (`people5`).
    fn on_add_code(&mut self, code: String) {
        if !self.said().people5 {
            return;
        }
        let friend = match code_of(&code) {
            Some(Code::Friend(friend)) if self.found_codes.contains(&code) => Some(friend),
            _ => None,
        };
        if self.press_allowed("add-code", &code, friend.is_some())
            && let Some(friend) = friend
        {
            self.settle_done("add-code", code, Manage::SendRequest(friend));
        }
    }

    /// "Katıl" or "Reddet" on a crew invite (`crews2`).
    fn on_crew_answer(&mut self, crew: String, accept: bool) {
        if !self.said().crews2 {
            return;
        }
        let known = self
            .scene
            .lists
            .extra
            .invites
            .iter()
            .any(|i| i.crew == crew);
        if self.press_allowed("crew-answer", &crew, known) {
            self.settle_done(
                "crew-answer",
                crew.clone(),
                Manage::CrewInvite { crew, accept },
            );
        }
    }

    /// "Kabul et" or "Reddet" on a request to join one of the player's crews (`crews2`).
    fn on_crew_ask(&mut self, crew: String, id: String, accept: bool) {
        if !self.said().crews2 {
            return;
        }
        let known = self
            .scene
            .lists
            .extra
            .asks
            .iter()
            .any(|ask| ask.crew == crew && ask.id == id);
        let key = format!("{crew}:{id}");
        if self.press_allowed("crew-ask", &key, known) {
            self.settle_done(
                "crew-ask",
                key,
                Manage::CrewAsk {
                    crew,
                    user: id,
                    accept,
                },
            );
        }
    }

    /// "Ekibe katıl" or "Katılma isteği gönder" with a crew code or an invite link (`crews2`).
    fn on_crew_join(&mut self, code: String) {
        if !self.said().crews2 {
            return;
        }
        let press = match code_of(&code) {
            Some(Code::Crew(crew)) => Some(Manage::JoinCrew(crew)),
            Some(Code::Link(link)) => Some(Manage::JoinLink(link)),
            _ => None,
        };
        let known = press.is_some() && self.scene.has_crews() && self.found_codes.contains(&code);
        if self.press_allowed("crew-join", &code, known)
            && let Some(press) = press
        {
            self.settle_done("crew-join", code, press);
        }
    }

    /// "Ekibi çağır" (`crews2`): only a crew the player may call, only from where a call may start
    /// (the launcher's CALL1 says why without asking the service); the service keeps its five
    /// minutes and ten a day.
    fn on_crew_call(&mut self, crew: String) {
        if !self.said().crews2 {
            return;
        }
        let extra = &self.scene.lists.extra;
        let known = extra.callers.contains(&crew);
        let place = extra.call;
        if !self.press_allowed("crew-call", &crew, known) {
            return;
        }
        match place {
            Some("ok") => self.settle_done("crew-call", crew.clone(), Manage::CallCrew(crew)),
            Some(other) => self.done("crew-call", &crew, Some(other)),
            None => self.done("crew-call", &crew, Some("failed")),
        }
    }

    /// "Geliyorum", "Belki" or "Gelemem" to a plan (`plans`).
    fn on_plan_answer(&mut self, plan: String, answer: &str) {
        if !self.said().plans {
            return;
        }
        let answer = match answer {
            "yes" => pl_social::PlanAnswer::Yes,
            "maybe" => pl_social::PlanAnswer::Maybe,
            "no" => pl_social::PlanAnswer::No,
            _ => return,
        };
        let known = self.scene.lists.extra.plans.iter().any(|p| p.id == plan);
        if self.press_allowed("plan-answer", &plan, known) {
            self.settle_done(
                "plan-answer",
                plan.clone(),
                Manage::AnswerPlan { plan, answer },
            );
        }
    }

    /// A new plan (`plans`): a crew the player may plan in, a whole quarter of an hour from 5
    /// minutes to 7 days ahead, at most three ahead in the crew, its note cleaned (only while
    /// notes are on). The service checks it all again.
    fn on_plan_make(&mut self, crew: String, at: i64, note: &str) {
        if !self.said().plans {
            return;
        }
        let extra = &self.scene.lists.extra;
        let known = extra.planners.contains(&crew);
        let now = now_ms() / 1000;
        let ahead = extra
            .plans
            .iter()
            .filter(|plan| plan.crew == crew && plan.start > now * 1000)
            .count();
        let note = plan_note(note).filter(|_| extra.notes);
        if !self.press_allowed("plan-make", &crew, known) {
            return;
        }
        if at % 900 != 0 || at < now + 300 || at > now + 7 * 86_400 - 300 {
            self.done("plan-make", &crew, Some("time"));
        } else if ahead >= 3 {
            self.done("plan-make", &crew, Some("full"));
        } else {
            self.settle_done(
                "plan-make",
                crew.clone(),
                Manage::MakePlan { crew, at, note },
            );
        }
    }

    /// The player's own message edited (`chat3`): one the panel shows, within the service's 15
    /// minutes (it decides; the words are checked as a message's).
    fn on_edit(&mut self, conv: String, sid: i64, text: &str) {
        if !self.said().chat3 {
            return;
        }
        let text = text.trim();
        let id = sid.to_string();
        let known = sid > 0
            && !text.is_empty()
            && text.chars().count() <= MAX_MESSAGE_CHARS
            && self.scene.convs.iter().any(|c| c.id == conv && c.writable);
        if self.press_allowed("edit", &id, known) {
            self.settle_done(
                "edit",
                id,
                Manage::Edit {
                    conv,
                    sid,
                    text: text.to_owned(),
                },
            );
        }
    }

    /// The player's own message deleted for everyone (`chat3`; the service's 7 days).
    fn on_delete(&mut self, conv: String, sid: i64) {
        if !self.said().chat3 {
            return;
        }
        let id = sid.to_string();
        let known = sid > 0 && self.scene.convs.iter().any(|c| c.id == conv);
        if self.press_allowed("delete", &id, known) {
            self.settle_done("delete", id, Manage::Delete { conv, sid });
        }
    }

    /// The card kinds the player turned off in the game (`cards2`): only the groups there are.
    fn on_cards(&mut self, off: Vec<String>) {
        let Some(live) = self.live.as_mut().filter(|live| live.said.cards2) else {
            return;
        };
        live.cards_off = off
            .into_iter()
            .filter(|group| protocol::CARD_GROUPS.iter().any(|(name, _)| name == group))
            .collect();
        live.cards_known = true;
        self.report_kinds();
    }

    /// One of the launcher's notification switches changed in the overlay's settings (`cards2`):
    /// this session's choices follow at once (the `prefs` the mod hears), the page keeps it as its
    /// own switch would (and pushes its choices back).
    fn on_notify_set(&mut self, key: &str, on: bool) {
        if !self.said().cards2 {
            return;
        }
        let now = Instant::now();
        if full(&mut self.recent_switches, now, PEOPLE_WINDOW, SWITCH_BURST) {
            // The mod moved its switch already: it hears how they stand.
            self.send(vec![ToGame::Prefs(self.scene.prefs)]);
            return;
        }
        let notify = &mut self.config.notify;
        match key {
            "favoritesOnline" => notify.favorites_online = on,
            "favoritesProjects" => notify.favorites_projects = on,
            "crewCalls" => notify.crew_calls = on,
            "crewChat" => notify.crew_chat = on,
            "joinRequests" => notify.join_requests = on,
            _ => return,
        }
        self.recent_switches.push_back(now);
        tracing::info!(key, on, "a notification switch from the in-game overlay");
        (self.people)(PeopleChange::Notify {
            key: key.to_owned(),
            on,
        });
        let view = Arc::clone(&self.view);
        self.set_view(view);
        self.refresh();
    }

    /// OVL-LANG (G4): the player picked the overlay's language in its settings. It speaks it at
    /// once (the answer is the new greeting) and the launcher keeps the pick for every game after.
    /// Only from a mod whose words follow the launcher; a value that is no language is ignored.
    fn on_lang_pick(&mut self, lang: &str) {
        if !self.live.as_ref().is_some_and(|live| live.langs) {
            return;
        }
        let lang = match lang {
            "tr" => Lang::Tr,
            "en" => Lang::En,
            _ => return,
        };
        tracing::info!(
            lang = lang.code(),
            "the player picked the overlay's language in game"
        );
        self.set_language(lang);
        (self.lang_picked)(lang);
    }

    // --- the friend menu (OVL-UX) ------------------------------------------------------------------

    /// How a friend menu action went, to a mod that hears it (`people` in its hello).
    fn friend_result(
        &self,
        friend: &str,
        action: FriendAction,
        queued: bool,
        reason: Option<FriendRefusal>,
    ) {
        if self.live.as_ref().is_some_and(|live| live.people) {
            self.send(vec![ToGame::FriendResult {
                friend: friend.to_owned(),
                action,
                ok: reason.is_none(),
                queued,
                reason,
            }]);
        }
    }

    /// Whether a friend menu frame may go on: the game has not sent too many, they are someone
    /// the row may be about (`who`: on the friend list, or a crewmate), and (`service`) the
    /// friends service is connected. Otherwise the mod hears why at once.
    fn person_allowed(
        &mut self,
        friend: &str,
        action: FriendAction,
        who: Who,
        service: bool,
    ) -> bool {
        let now = Instant::now();
        let is_friend = self.scene.friend(friend).is_some();
        let known = match who {
            Who::Friend => is_friend,
            Who::FriendOrCrewmate => is_friend || self.scene.is_crewmate(friend),
            Who::Crewmate => !is_friend && self.scene.is_crewmate(friend),
        };
        let refused = if full(&mut self.recent_people, now, PEOPLE_WINDOW, PEOPLE_BURST) {
            Some(FriendRefusal::Rate)
        } else if !known {
            Some(FriendRefusal::Failed)
        } else if service && !self.scene.online {
            Some(FriendRefusal::Offline)
        } else {
            None
        };
        if let Some(reason) = refused {
            tracing::debug!(
                ?action,
                ?reason,
                "a friend menu action from the game did not go"
            );
            self.friend_result(friend, action, false, Some(reason));
            return false;
        }
        self.recent_people.push_back(now);
        true
    }

    /// Runs an action against the friends service in a task of its own; the mod hears how it went.
    fn settle(
        &self,
        friend: String,
        action: FriendAction,
        doing: impl Future<Output = pl_social::Result<()>> + Send + 'static,
    ) {
        let reply = self
            .live
            .as_ref()
            .filter(|live| live.people)
            .map(|live| live.conn);
        let control = self.control.clone();
        tracing::info!(?action, "a friend menu action from the in-game overlay");
        tokio::spawn(async move {
            let reason = match doing.await {
                Ok(()) => None,
                Err(error) => {
                    tracing::info!(%error, ?action, "the overlay's friend menu action did not go");
                    Some(friend_refusal(&error))
                }
            };
            if let Some(conn) = reply {
                let _ = control.send(Control::Send {
                    conn,
                    frames: vec![ToGame::FriendResult {
                        friend,
                        action,
                        ok: reason.is_none(),
                        queued: false,
                        reason,
                    }],
                });
            }
        });
    }

    /// "Birlikte oyna" from the game: only while it can go (the player is on Projects or shows
    /// their server); the service keeps its own five minutes per friend.
    fn on_invite(&mut self, friend: String) {
        if !self.person_allowed(&friend, FriendAction::Invite, Who::Friend, true) {
            return;
        }
        if !self.scene.may_invite() {
            self.friend_result(
                &friend,
                FriendAction::Invite,
                false,
                Some(FriendRefusal::Failed),
            );
            return;
        }
        let reply = self
            .live
            .as_ref()
            .filter(|live| live.people)
            .map(|live| live.conn);
        let control = self.control.clone();
        let inviting = self.social.invite(&friend);
        tracing::info!("the player invites a friend from the in-game overlay");
        tokio::spawn(async move {
            let (queued, reason) = match inviting.await {
                Ok(InviteResult::Delivered) => (false, None),
                Ok(InviteResult::Queued) => (true, None),
                Err(error) => {
                    tracing::info!(%error, "the overlay's invite did not go");
                    (false, Some(friend_refusal(&error)))
                }
            };
            if let Some(conn) = reply {
                let _ = control.send(Control::Send {
                    conn,
                    frames: vec![ToGame::FriendResult {
                        friend,
                        action: FriendAction::Invite,
                        ok: reason.is_none(),
                        queued,
                        reason,
                    }],
                });
            }
        });
    }

    /// "Discord'dan mesaj at" from the game: the launcher opens the profile its own way (the
    /// Discord app when installed, else the web profile). A second press for the same friend right
    /// after opens nothing more.
    fn on_discord(&mut self, friend: String) {
        let now = Instant::now();
        if self
            .last_discord
            .as_ref()
            .is_some_and(|(last, at)| *last == friend && now.duration_since(*at) < DISCORD_REPEAT)
        {
            return;
        }
        // A friend, or a crewmate from crew chat (OVL-UX2, Q15).
        if !self.person_allowed(&friend, FriendAction::Discord, Who::FriendOrCrewmate, false) {
            return;
        }
        let Some(url) = self.scene.discord_url(&friend).map(str::to_owned) else {
            self.friend_result(
                &friend,
                FriendAction::Discord,
                false,
                Some(FriendRefusal::Failed),
            );
            return;
        };
        self.last_discord = Some((friend.clone(), now));
        tracing::info!("the player opens a friend's Discord profile from the in-game overlay");
        if !(self.discord)(&friend, &url) {
            self.friend_result(
                &friend,
                FriendAction::Discord,
                false,
                Some(FriendRefusal::Failed),
            );
        }
    }

    /// "Rapor et" from the game: one of a player's reasons, the note as it goes, maybe a block.
    fn on_report(&mut self, friend: String, reason: &str, note: &str, block: bool) {
        let Some(reason) = player_reason(reason) else {
            self.friend_result(
                &friend,
                FriendAction::Report,
                false,
                Some(FriendRefusal::Failed),
            );
            return;
        };
        if self.person_allowed(&friend, FriendAction::Report, Who::FriendOrCrewmate, true) {
            // VOICE-O: someone in the player's voice room is reported with the room (its evidence).
            let room = self
                .voice
                .as_ref()
                .and_then(|(state, _)| state.room.as_ref())
                .filter(|room| room.people.iter().any(|p| p.id == friend))
                .map(|room| room.id.clone());
            let doing = self
                .social
                .report_player(&friend, reason, report_note(note), block, room);
            self.settle(friend, FriendAction::Report, doing);
        }
    }

    // --- the rest of the launcher's person menu (OVL-UX2) ----------------------------------------

    /// "Favorilere ekle" / "Çevrimiçi olunca bildir" from the game: the marks the launcher's page
    /// keeps. This session shows the change at once (the friend's frame), the page hears it and
    /// keeps it as its own buttons would.
    fn on_mark(&mut self, friend: String, on: bool, action: FriendAction) {
        if !self.live.as_ref().is_some_and(|live| live.people2)
            || !self.person_allowed(&friend, action, Who::Friend, false)
        {
            return;
        }
        let change = if action == FriendAction::Favorite {
            self.config.notify.set_favorite(&friend, on);
            PeopleChange::Favorite {
                friend: friend.clone(),
                on,
            }
        } else {
            self.config.notify.online_alerts.insert(friend.clone(), on);
            PeopleChange::Alert {
                friend: friend.clone(),
                on,
            }
        };
        tracing::info!(
            ?action,
            on,
            "a friend's mark changed from the in-game overlay"
        );
        (self.people)(change);
        self.set_view(Arc::clone(&self.view));
        self.refresh();
    }

    /// "Kategoriye taşı" from the game: the categories saved whole, as the launcher's list saves
    /// them (its `moveFriend`): an unknown category or "" puts them in "Arkadaşlar".
    fn on_move(&mut self, friend: String, group: &str) {
        if !self.live.as_ref().is_some_and(|live| live.people2)
            || !self.person_allowed(&friend, FriendAction::Move, Who::Friend, true)
        {
            return;
        }
        let Some(doc) = self.view.groups.clone() else {
            self.friend_result(
                &friend,
                FriendAction::Move,
                false,
                Some(FriendRefusal::Failed),
            );
            return;
        };
        let known = doc.groups.iter().any(|g| g.id == group);
        if !group.is_empty() && !known {
            self.friend_result(
                &friend,
                FriendAction::Move,
                false,
                Some(FriendRefusal::Failed),
            );
            return;
        }
        let now = doc
            .members
            .iter()
            .find(|member| member.friend == friend)
            .map(|member| member.group.as_str());
        if now.unwrap_or_default() == group {
            // Already there: nothing to save, and nothing went wrong (the mod says no failure).
            self.friend_result(&friend, FriendAction::Move, true, None);
            return;
        }
        let mut members: Vec<GroupMember> = doc
            .members
            .into_iter()
            .filter(|member| member.friend != friend)
            .collect();
        if known {
            members.push(GroupMember {
                friend: friend.clone(),
                group: group.to_owned(),
            });
        }
        let doing = self.social.save_groups(doc.groups, members);
        self.settle(friend, FriendAction::Move, doing);
    }

    /// "Ekibe davet et" from the game: only to a crew the player may invite to, with room, that
    /// the friend is not in or invited to already.
    fn on_crew_invite(&mut self, friend: String, crew: &str) {
        if !self.live.as_ref().is_some_and(|live| live.people2)
            || !self.person_allowed(&friend, FriendAction::CrewInvite, Who::Friend, true)
        {
            return;
        }
        let open = self
            .scene
            .lists
            .crews
            .iter()
            .any(|item| item.id == crew && !item.full);
        let placed = self
            .scene
            .friend(&friend)
            .is_some_and(|f| f.crews.contains_key(crew));
        if !open || placed {
            self.friend_result(
                &friend,
                FriendAction::CrewInvite,
                false,
                Some(FriendRefusal::Failed),
            );
            return;
        }
        let doing = self.social.invite_to_team(crew, &friend);
        self.settle(friend, FriendAction::CrewInvite, doing);
    }

    /// "Yeni kategori…" from the game (OVL-UX3, U5): a new category of that name at the end of the
    /// list, with the friend in it, saved whole as "Kategoriye taşı" saves; the launcher's own
    /// `addGroup` ([`clean_group_name`], [`new_group_id`], at most [`MAX_GROUPS`]). A named move
    /// to a category that exists is no new one.
    fn on_move_new(&mut self, friend: String, group: &str, name: &str) {
        if !self.live.as_ref().is_some_and(|live| live.people3)
            || !self.person_allowed(&friend, FriendAction::Move, Who::Friend, true)
        {
            return;
        }
        let clean = clean_group_name(name);
        let doc =
            self.view.groups.clone().filter(|doc| {
                group.is_empty() && !clean.is_empty() && doc.groups.len() < MAX_GROUPS
            });
        let Some(doc) = doc else {
            self.friend_result(
                &friend,
                FriendAction::Move,
                false,
                Some(FriendRefusal::Failed),
            );
            return;
        };
        let id = new_group_id(&doc.groups);
        let mut groups = doc.groups;
        groups.push(FriendGroup {
            id: id.clone(),
            name: clean,
        });
        let mut members: Vec<GroupMember> = doc
            .members
            .into_iter()
            .filter(|member| member.friend != friend)
            .collect();
        members.push(GroupMember {
            friend: friend.clone(),
            group: id,
        });
        tracing::info!("a new friend category from the in-game overlay");
        let doing = self.social.save_groups(groups, members);
        self.settle(friend, FriendAction::Move, doing);
    }

    /// A crew row from the game (OVL-UX3, U2–U4), checked again against the view as it is now
    /// (the mod's rows came from `lists.roles`, which may be a little older), by the launcher's own
    /// rules: "Moderatör yap" / "Moderatörlükten al" and "Liderliği devret" only in a crew the
    /// player leads (moderators only while the service offers roles, as many as the leader likes),
    /// "Ekipten çıkar" as [`feed::may_remove`] says. Never the leader
    /// nor the player. A moderator row that asks for what already is answers that it went.
    fn on_crew_row(&mut self, crew: &str, friend: String, row: CrewRow) {
        let action = row.action();
        if !self.live.as_ref().is_some_and(|live| live.people3)
            || !self.person_allowed(&friend, action, Who::FriendOrCrewmate, true)
        {
            return;
        }
        let view = Arc::clone(&self.view);
        let roles = view.team_features.iter().any(|f| f == TEAM_FEATURE_ROLES);
        let target = view
            .teams
            .then(|| view.crews.iter().find(|team| team.id == crew))
            .flatten()
            .and_then(|team| {
                team.members
                    .iter()
                    .find(|member| member.id == friend && !member.me)
                    .map(|member| (team, member))
            });
        let verdict = target.map(|(team, member)| {
            let lead = team.role == TeamRole::Founder && member.role != TeamRole::Founder;
            match row {
                CrewRow::Moderator(on) if member.moderator == on => (lead && roles, true),
                CrewRow::Moderator(_) => (lead && roles, false),
                CrewRow::Lead => (lead, false),
                CrewRow::Remove => (feed::may_remove(team, member, roles), false),
            }
        });
        match verdict {
            Some((true, true)) => self.friend_result(&friend, action, false, None),
            Some((true, false)) => {
                let doing: std::pin::Pin<Box<dyn Future<Output = pl_social::Result<()>> + Send>> =
                    match row {
                        CrewRow::Moderator(on) => {
                            Box::pin(self.social.set_team_moderator(crew, &friend, on))
                        }
                        CrewRow::Lead => Box::pin(self.social.transfer_team_founder(crew, &friend)),
                        CrewRow::Remove => Box::pin(self.social.remove_team_member(crew, &friend)),
                    };
                self.settle(friend, action, doing);
            }
            _ => self.friend_result(&friend, action, false, Some(FriendRefusal::Failed)),
        }
    }

    /// "Arkadaş ekle" (or "İsteği kabul et") on a crewmate from crew chat: only while the service
    /// lets crewmates ask each other. `queued`: the request waits for them; without it they are
    /// friends now.
    fn on_add_friend(&mut self, friend: String) {
        if !self.live.as_ref().is_some_and(|live| live.people2)
            || !self.person_allowed(&friend, FriendAction::AddFriend, Who::Crewmate, true)
        {
            return;
        }
        let lists = &self.scene.lists;
        if !lists.crewmates || lists.asking.contains(&friend) {
            self.friend_result(
                &friend,
                FriendAction::AddFriend,
                false,
                Some(FriendRefusal::Failed),
            );
            return;
        }
        let reply = self
            .live
            .as_ref()
            .filter(|live| live.people2)
            .map(|live| live.conn);
        let control = self.control.clone();
        let answering = lists.asked.contains(&friend);
        let accepting = answering.then(|| self.social.accept(&friend));
        let asking = (!answering).then(|| self.social.request_crewmate(&friend));
        tracing::info!(
            answering,
            "a crewmate's friend request from the in-game overlay"
        );
        tokio::spawn(async move {
            let outcome = match (accepting, asking) {
                (Some(accepting), _) => accepting.await.map(|()| SendOutcome::Friends),
                (None, Some(asking)) => asking.await,
                (None, None) => return,
            };
            let (queued, reason) = match outcome {
                Ok(SendOutcome::Friends) => (false, None),
                Ok(SendOutcome::Requested) => (true, None),
                Err(error) => {
                    tracing::info!(%error, "the overlay's friend request did not go");
                    (false, Some(friend_refusal(&error)))
                }
            };
            if let Some(conn) = reply {
                let _ = control.send(Control::Send {
                    conn,
                    frames: vec![ToGame::FriendResult {
                        friend,
                        action: FriendAction::AddFriend,
                        ok: reason.is_none(),
                        queued,
                        reason,
                    }],
                });
            }
        });
    }

    fn on_send(
        &mut self,
        cid: String,
        conv: &str,
        text: &str,
        reply: Option<i64>,
        sticker: Option<&str>,
    ) {
        let listener = self.listener();
        let now = Instant::now();
        let refused = if full(&mut self.recent_sends, now, SEND_WINDOW, SEND_BURST) {
            Some(SendFailure::Rate)
        } else if sticker.is_none() && text.chars().count() > MAX_MESSAGE_CHARS {
            Some(SendFailure::TooLong)
        } else if sticker.is_some_and(|sticker| !sticker_ref_ok(sticker)) {
            Some(if listener.chat2 {
                SendFailure::FeatureOff
            } else {
                SendFailure::Off
            })
        } else if !self.scene.online {
            // Told at once instead of waiting for the friends service to come back.
            Some(SendFailure::Offline)
        } else {
            None
        };
        if let Some(reason) = refused {
            self.send(vec![ToGame::SendFailed {
                cid,
                reason,
                rule: None,
            }]);
            return;
        }
        self.recent_sends.push_back(now);
        let sent = match (sticker, reply) {
            (Some(sticker), reply) => self.social.chat_sticker(conv, sticker, reply),
            (None, Some(reply)) => match self.social.chat_reply(conv, text, reply) {
                // The message it answers is not held here any more, or Studio switched replies
                // off meanwhile: it goes as a plain message (the player does not lose it).
                Err(SocialError::InvalidInput("chat message" | "chat extras")) => {
                    self.social.chat_send(conv, text)
                }
                other => other,
            },
            (None, None) => self.social.chat_send(conv, text),
        };
        match sent {
            // Its progress (on its way, sent, refused) arrives as chat changes.
            Ok(key) => self.sends.insert(key, cid),
            Err(error) => self.send(vec![ToGame::SendFailed {
                cid,
                reason: refusal_of(&error, listener),
                rule: None,
            }]),
        }
    }

    /// The panel gives or takes back a reaction: shown at once by the friends feature (the message
    /// comes back with it), settled by the service; a refusal is told to the panel.
    fn on_react(&mut self, conv: String, sid: i64, e: String, on: bool) {
        let Some(conn) = self.live.as_ref().map(|live| live.conn) else {
            return;
        };
        let refused = if full(
            &mut self.recent_reacts,
            Instant::now(),
            SEND_WINDOW,
            REACT_BURST,
        ) {
            Some(ReactFailure::Rate)
        } else if !self.scene.online {
            Some(ReactFailure::Offline)
        } else if !self.scene.offers(|extras| extras.reactions) {
            Some(ReactFailure::Off)
        } else {
            None
        };
        if let Some(reason) = refused {
            self.send(vec![ToGame::ReactFailed {
                conv,
                sid,
                e,
                reason,
            }]);
            return;
        }
        self.recent_reacts.push_back(Instant::now());
        let reacting = self.social.chat_react(&conv, sid, &e, on);
        let control = self.control.clone();
        tokio::spawn(async move {
            if let Err(error) = reacting.await {
                tracing::debug!(%error, "the overlay's reaction did not go");
                let _ = control.send(Control::Send {
                    conn,
                    frames: vec![ToGame::ReactFailed {
                        conv,
                        sid,
                        e,
                        reason: react_failure(&error),
                    }],
                });
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_plain_sticker_reference_goes() {
        assert!(sticker_ref_ok("pl1/gg"));
        assert!(sticker_ref_ok("pl1/come-on"));
        assert!(!sticker_ref_ok("pl1/../gg"));
        assert!(!sticker_ref_ok("PL1/gg"));
        assert!(!sticker_ref_ok("pl1gg"));
        assert!(!sticker_ref_ok("verylongset/gg"));
        assert!(!sticker_ref_ok("pl1/"));
    }

    #[test]
    fn a_report_from_the_game_takes_a_players_reasons_and_a_clean_note() {
        assert_eq!(player_reason("harassment"), Some(ReportReason::Harassment));
        assert_eq!(player_reason("other"), Some(ReportReason::Other));
        // A message's reason is not a player's, and nothing else is either.
        assert_eq!(player_reason("inappropriate"), None);
        assert_eq!(player_reason(""), None);
        assert_eq!(report_note("  "), None);
        assert_eq!(
            report_note("  sürekli \n küfür\tediyor "),
            Some("sürekli küfür ediyor".into())
        );
        let long = "a".repeat(250);
        assert_eq!(report_note(&long).map(|n| n.chars().count()), Some(200));
        assert_eq!(
            friend_refusal(&SocialError::RateLimited {
                retry_after: None,
                item: None
            }),
            FriendRefusal::Wait
        );
        assert_eq!(
            friend_refusal(&SocialError::Unavailable { retry_after: None }),
            FriendRefusal::Offline
        );
        assert_eq!(
            friend_refusal(&SocialError::InvalidInput("x")),
            FriendRefusal::Failed
        );
    }

    #[test]
    fn refusals_name_what_the_panel_can_say() {
        let chat2 = Listener {
            english: false,
            chat2: true,
            slow: false,
            cards2: false,
        };
        assert_eq!(
            refusal_of(&SocialError::InvalidInput("chat sticker"), chat2),
            SendFailure::FeatureOff
        );
        assert_eq!(
            refusal_of(
                &SocialError::InvalidInput("chat sticker"),
                Listener::default()
            ),
            SendFailure::Off
        );
        let full = |detail: &str| SocialError::Refused {
            status: 409,
            code: ErrorCode::ChatReactionsFull,
            message: String::new(),
            detail: Some(detail.to_owned()),
        };
        assert_eq!(react_failure(&full("mine")), ReactFailure::Full);
        assert_eq!(react_failure(&full("kinds")), ReactFailure::Kinds);
        assert_eq!(
            react_failure(&SocialError::InvalidInput("chat message")),
            ReactFailure::Old
        );
        assert_eq!(
            react_failure(&SocialError::ChatRejected {
                reason: ChatRejection::Words,
                rule: None
            }),
            ReactFailure::Words
        );
        assert_eq!(
            react_failure(&SocialError::ChatMuted { until: None }),
            ReactFailure::Muted
        );
        assert_eq!(
            react_failure(&SocialError::Unavailable { retry_after: None }),
            ReactFailure::Offline
        );
    }
}
