//! Typed errors. The launcher maps [`ErrorCode`]s and variants to Turkish messages; none of the
//! codes or messages here are meant to be shown to players as they are.

use std::fmt;
use std::time::Duration;

use serde::Deserialize;

use crate::identity::{LimitedReason, MergeOffer, merge_offer_of};
use crate::model::{ChatQuota, ChatRejection, LimitedKey, LinkRule, SettingsMeta};

/// Stable error codes of the service (`{"error": {"code": …}}`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorCode {
    BadRequest,
    InvalidCode,
    Unauthorized,
    NotFound,
    MethodNotAllowed,
    AuthPendingNotFound,
    CodeNotFound,
    UserNotFound,
    RequestNotFound,
    FriendNotFound,
    BlockNotFound,
    SessionNotFound,
    SettingsNotFound,
    /// Your own code, or blocking yourself.
    SelfTarget,
    AlreadyFriends,
    AlreadyRequested,
    /// You blocked this user; unblock first.
    Blocked,
    PreconditionFailed,
    PreconditionRequired,
    PayloadTooLarge,
    UnsupportedMediaType,
    LimitFriends,
    LimitFriendsTarget,
    LimitOutgoingRequests,
    LimitIncomingRequests,
    SettingsSecretKey,
    /// The friend categories document does not add up.
    InvalidGroups,
    InvalidTeamName,
    InvalidTeamTag,
    /// The team name or tag is on the service's word list.
    TeamNameRejected,
    /// Unknown team code, or a team you are not in (also when someone in it blocked you).
    TeamNotFound,
    TeamInviteNotFound,
    /// Not a member of this team (removing, handing on the founder role).
    MemberNotFound,
    /// You are in a team already; leave it first.
    AlreadyInTeam,
    /// The friend you invited is in this team already.
    AlreadyMember,
    /// Only the founder can do this.
    TeamFounderOnly,
    /// A founder with members hands the role on before leaving.
    FounderMustTransfer,
    /// You blocked someone in this team.
    BlockedMember,
    LimitTeamMembers,
    LimitTeamInvites,
    /// The motto does not follow the rules (40 characters, the name's characters plus `,` `?`).
    InvalidTeamMotto,
    /// The motto is on the service's word list.
    TeamMottoRejected,
    /// A crew call is open already (the player's own, or one of a teammate they see).
    CallActive,
    /// The call is gone (ended, ran out, hidden), or it is the player's own when answering.
    CallNotFound,
    /// The crew's permissions do not let the player's role do this.
    TeamNotPermitted,
    /// A crew has at most 4 moderators.
    LimitTeamModerators,
    /// A crew call starts only while the player plays on a multiplayer server (CALL1).
    CallNeedsServer,
    /// On another server a crew call needs its address shared with friends (CALL1).
    CallServerHidden,
    /// The player is in as many crews as the service allows (`crewLimit`).
    LimitCrews,
    /// A new crew order did not name exactly the player's crews: read the list again.
    CrewsChanged,
    /// The account is suspended or banned from the social features (MOD1).
    AccountRestricted,
    /// A limited account ("Sınırlı hesap") may not do this, or not more today (SPAM1).
    AccountLimited,
    /// No new accounts are made right now (the daily cap, or storage protection).
    SignupsClosed,
    /// Moderators reset the crew's name, tag and motto; they stay locked for a while.
    TeamTextLocked,
    /// Nothing the player may report there (or it does not exist).
    TargetNotFound,
    /// At most 1,000 blocks.
    LimitBlocks,
    /// Chat is switched off, or not offered (CHAT1).
    ChatOff,
    /// A moderator muted the player in chat.
    ChatMuted,
    /// BAN-TYPES: Projects' moderators restricted the player's voice chat.
    VoiceMuted,
    /// A link, a phone number or a listed word.
    ChatRejected,
    /// The message does not check out, or it was deleted.
    MessageNotFound,
    /// Not the player's message (and not their crew's to moderate).
    ChatNotPermitted,
    /// Too late to edit (15 minutes) or delete (7 days).
    ChatTooOld,
    /// The crew approves newcomers: ask with a request (what launchers from before join requests
    /// hear; TEAM5).
    TeamApprovalRequired,
    /// No join request waits (any more) from that player, or to that crew.
    TeamRequestNotFound,
    /// The crew has 20 join requests waiting.
    LimitTeamRequests,
    /// The player has 3 join requests waiting.
    LimitOutgoingTeamRequests,
    /// A plan's time is not a quarter of an hour, is past, or is more than 7 days ahead.
    PlanTime,
    /// A crew has at most 3 upcoming plans.
    LimitTeamPlans,
    /// The crew has a plan at that time already.
    PlanExists,
    /// The plan is gone (cancelled, over, or no longer seen).
    PlanNotFound,
    /// A plan's note is not one line of at most 80 characters, or chat's checks turned it away
    /// (FIX2).
    InvalidPlanNote,
    /// Studio switched this chat extra off (CHAT2; the refusal's `detail` names it: `replies`,
    /// `stickers`, `reactions` or `links`).
    ChatFeatureOff,
    /// The player has 5 different reactions on the message (`detail` `mine`), or the message has 10
    /// kinds (`kinds`; CHAT2).
    ChatReactionsFull,
    /// SOC-NOTE: a status note is not one line of at most 40 characters, or chat's checks turned
    /// it away.
    InvalidNote,
    /// SOC-NOTE: Studio switched status notes off.
    NoteOff,
    /// SOC-NOTE: Studio switched pinned messages off.
    PinsOff,
    /// SOC-NOTE: a crew chat has 3 pins already.
    PinsFull,
    /// Nothing to show for a link (CHAT2; `detail`: the link rule, when the link leads somewhere
    /// the rules refuse).
    UnfurlFailed,
    /// The hub is fetching too much right now: ask again later (CHAT2).
    UnfurlBusy,
    /// The crew's leader hid it: its tag cannot be worn (TEAM6).
    TeamHidden,
    /// Studio switched crew tags off: none can be put on now (TEAM6; taking one off still works).
    BadgesOff,
    /// No join request from that tag now (TEAM6): the card was stale (the tag came off, the crew
    /// was hidden or stopped taking them, the wearer is no longer a friend, a Studio switch).
    BadgeRequestClosed,
    /// The crew took its 10 join requests from its tag today (TEAM6; Turkey days).
    LimitBadgeRequests,
    /// SOC-ID: this Microsoft account is no Projects account's, and new ones are not made with
    /// Microsoft now (the sign-in's claim).
    IdentityNotLinked,
    /// SOC-ID: that way into accounts is switched off right now.
    ProviderOff,
    /// SOC-ID: the way is linked already.
    IdentityExists,
    /// SOC-ID: the way is not linked.
    IdentityNotFound,
    /// SOC-ID: the account's only way in cannot go.
    LastIdentity,
    /// SOC-ID: that account belongs to another Projects account.
    IdentityTaken,
    /// SOC-ID: the proof with a linked account did not hold.
    ProofFailed,
    /// SOC-ID: that account cannot be linked now.
    IdentityUnavailable,
    /// SOC-ID: not a profile name (3–16 letters, digits, spaces or `_`).
    InvalidName,
    /// SOC-ID: the service's filter turned the name away.
    NameRejected,
    /// SOC-ID: SKIN1 and 7/24 Bulut work only for accounts opened with Discord for now.
    DiscordRequired,
    /// HESAP-KURTARMA: something changed since the merge offer (the other account, its ways in, or
    /// this account got the way meanwhile).
    MergeStale,
    /// HESAP-KURTARMA: the merge is not the player's to make (its `why` in the refusal's detail).
    MergeRefused,
    UpgradeRequired,
    RateLimited,
    Internal,
    Unavailable,
    /// A code this version of the client does not know.
    Other(String),
}

const CODES: &[(&str, ErrorCode)] = &[
    ("bad_request", ErrorCode::BadRequest),
    ("invalid_code", ErrorCode::InvalidCode),
    ("unauthorized", ErrorCode::Unauthorized),
    ("not_found", ErrorCode::NotFound),
    ("method_not_allowed", ErrorCode::MethodNotAllowed),
    ("auth_pending_not_found", ErrorCode::AuthPendingNotFound),
    ("code_not_found", ErrorCode::CodeNotFound),
    ("user_not_found", ErrorCode::UserNotFound),
    ("request_not_found", ErrorCode::RequestNotFound),
    ("friend_not_found", ErrorCode::FriendNotFound),
    ("block_not_found", ErrorCode::BlockNotFound),
    ("session_not_found", ErrorCode::SessionNotFound),
    ("settings_not_found", ErrorCode::SettingsNotFound),
    ("self", ErrorCode::SelfTarget),
    ("already_friends", ErrorCode::AlreadyFriends),
    ("already_requested", ErrorCode::AlreadyRequested),
    ("blocked", ErrorCode::Blocked),
    ("precondition_failed", ErrorCode::PreconditionFailed),
    ("precondition_required", ErrorCode::PreconditionRequired),
    ("payload_too_large", ErrorCode::PayloadTooLarge),
    ("unsupported_media_type", ErrorCode::UnsupportedMediaType),
    ("limit_friends", ErrorCode::LimitFriends),
    ("limit_friends_target", ErrorCode::LimitFriendsTarget),
    ("limit_outgoing_requests", ErrorCode::LimitOutgoingRequests),
    ("limit_incoming_requests", ErrorCode::LimitIncomingRequests),
    ("settings_secret_key", ErrorCode::SettingsSecretKey),
    ("invalid_groups", ErrorCode::InvalidGroups),
    ("invalid_team_name", ErrorCode::InvalidTeamName),
    ("invalid_team_tag", ErrorCode::InvalidTeamTag),
    ("team_name_rejected", ErrorCode::TeamNameRejected),
    ("team_not_found", ErrorCode::TeamNotFound),
    ("team_invite_not_found", ErrorCode::TeamInviteNotFound),
    ("member_not_found", ErrorCode::MemberNotFound),
    ("already_in_team", ErrorCode::AlreadyInTeam),
    ("already_member", ErrorCode::AlreadyMember),
    ("team_founder_only", ErrorCode::TeamFounderOnly),
    ("founder_must_transfer", ErrorCode::FounderMustTransfer),
    ("blocked_member", ErrorCode::BlockedMember),
    ("limit_team_members", ErrorCode::LimitTeamMembers),
    ("limit_team_invites", ErrorCode::LimitTeamInvites),
    ("invalid_team_motto", ErrorCode::InvalidTeamMotto),
    ("team_motto_rejected", ErrorCode::TeamMottoRejected),
    ("call_active", ErrorCode::CallActive),
    ("call_not_found", ErrorCode::CallNotFound),
    ("team_not_permitted", ErrorCode::TeamNotPermitted),
    ("limit_team_moderators", ErrorCode::LimitTeamModerators),
    ("call_needs_server", ErrorCode::CallNeedsServer),
    ("call_server_hidden", ErrorCode::CallServerHidden),
    ("limit_crews", ErrorCode::LimitCrews),
    ("crews_changed", ErrorCode::CrewsChanged),
    ("account_restricted", ErrorCode::AccountRestricted),
    ("account_limited", ErrorCode::AccountLimited),
    ("signups_closed", ErrorCode::SignupsClosed),
    ("team_text_locked", ErrorCode::TeamTextLocked),
    ("target_not_found", ErrorCode::TargetNotFound),
    ("limit_blocks", ErrorCode::LimitBlocks),
    ("chat_off", ErrorCode::ChatOff),
    ("chat_muted", ErrorCode::ChatMuted),
    ("voice_muted", ErrorCode::VoiceMuted),
    ("chat_rejected", ErrorCode::ChatRejected),
    ("message_not_found", ErrorCode::MessageNotFound),
    ("chat_not_permitted", ErrorCode::ChatNotPermitted),
    ("chat_too_old", ErrorCode::ChatTooOld),
    ("team_approval_required", ErrorCode::TeamApprovalRequired),
    ("team_request_not_found", ErrorCode::TeamRequestNotFound),
    ("limit_team_requests", ErrorCode::LimitTeamRequests),
    (
        "limit_outgoing_team_requests",
        ErrorCode::LimitOutgoingTeamRequests,
    ),
    ("plan_time", ErrorCode::PlanTime),
    ("limit_team_plans", ErrorCode::LimitTeamPlans),
    ("plan_exists", ErrorCode::PlanExists),
    ("plan_not_found", ErrorCode::PlanNotFound),
    ("invalid_plan_note", ErrorCode::InvalidPlanNote),
    ("chat_feature_off", ErrorCode::ChatFeatureOff),
    ("chat_reactions_full", ErrorCode::ChatReactionsFull),
    ("invalid_note", ErrorCode::InvalidNote),
    ("note_off", ErrorCode::NoteOff),
    ("pins_off", ErrorCode::PinsOff),
    ("pins_full", ErrorCode::PinsFull),
    ("unfurl_failed", ErrorCode::UnfurlFailed),
    ("unfurl_busy", ErrorCode::UnfurlBusy),
    ("team_hidden", ErrorCode::TeamHidden),
    ("badges_off", ErrorCode::BadgesOff),
    ("badge_request_closed", ErrorCode::BadgeRequestClosed),
    ("limit_badge_requests", ErrorCode::LimitBadgeRequests),
    ("identity_not_linked", ErrorCode::IdentityNotLinked),
    ("provider_off", ErrorCode::ProviderOff),
    ("identity_exists", ErrorCode::IdentityExists),
    ("identity_not_found", ErrorCode::IdentityNotFound),
    ("last_identity", ErrorCode::LastIdentity),
    ("identity_taken", ErrorCode::IdentityTaken),
    ("proof_failed", ErrorCode::ProofFailed),
    ("identity_unavailable", ErrorCode::IdentityUnavailable),
    ("invalid_name", ErrorCode::InvalidName),
    ("name_rejected", ErrorCode::NameRejected),
    ("discord_required", ErrorCode::DiscordRequired),
    ("merge_stale", ErrorCode::MergeStale),
    ("merge_refused", ErrorCode::MergeRefused),
    ("upgrade_required", ErrorCode::UpgradeRequired),
    ("rate_limited", ErrorCode::RateLimited),
    ("internal", ErrorCode::Internal),
    ("unavailable", ErrorCode::Unavailable),
];

impl ErrorCode {
    pub fn parse(code: &str) -> Self {
        CODES
            .iter()
            .find(|(name, _)| *name == code)
            .map(|(_, value)| value.clone())
            .unwrap_or_else(|| Self::Other(code.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        match self {
            Self::Other(code) => code,
            known => CODES
                .iter()
                .find(|(_, value)| value == known)
                .map_or("unknown", |(name, _)| name),
        }
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SocialError {
    /// No valid session (HTTP 401, or the presence socket closed with 4001): sign in again.
    #[error("not signed in, or the session has ended")]
    Unauthorized,
    /// Too many requests, or a daily quota is used up. Wait `retry_after` before trying again.
    /// `item`: a chat quota of its own ran out (CHAT2: stickers, reactions, links, cards).
    #[error("rate limited")]
    RateLimited {
        retry_after: Option<Duration>,
        item: Option<ChatQuota>,
    },
    /// The service is down or a free-plan daily limit was reached. Wait `retry_after` (often
    /// until 00:00 UTC) or back off; keep the launcher working without social features.
    #[error("the friends service is unavailable")]
    Unavailable { retry_after: Option<Duration> },
    /// The settings backup changed on another device since the version you sent.
    #[error("settings changed on another device")]
    SettingsConflict { current: Option<SettingsMeta> },
    /// The service understood the request and refused it (validation, limits, not found…).
    /// `detail`: what a socket refusal is about, where the service says (CHAT2: the extra of
    /// `chat_feature_off`, `mine` or `kinds` of `chat_reactions_full`, the rule of `unfurl_failed`),
    /// and the `why` of an HTTP refusal that has one (`merge_refused`).
    #[error("request refused: {code} (HTTP {status})")]
    Refused {
        status: u16,
        code: ErrorCode,
        message: String,
        detail: Option<String>,
    },
    /// SOC-ID: the way in belongs to another Projects account (`identity_taken`). `merge`
    /// (HESAP-KURTARMA): that account and the service's offer to merge it into this one, when the
    /// service made one this version can read; none: the plain refusal, as before.
    #[error("request refused: identity_taken")]
    IdentityTaken { merge: Option<Box<MergeOffer>> },
    #[error("network error: {0}")]
    Network(String),
    #[error("unexpected response: {0}")]
    Protocol(String),
    #[error("invalid input: {0}")]
    InvalidInput(&'static str),
    /// The account is suspended (until `until`, Unix seconds) or banned (`None`) from the social
    /// features: every session ended (MOD1).
    #[error("the account is restricted")]
    Restricted { until: Option<i64> },
    /// A limited account may not do this (`item`), or not more today (`retry_after` until the
    /// next day). The limits end at `until` (Unix seconds; SPAM1). `reason` (SOC-ID): its Discord
    /// account is new, or the account itself, as the profile says.
    #[error("a limited account cannot do this: {item:?}")]
    Limited {
        item: LimitedKey,
        until: Option<i64>,
        retry_after: Option<Duration>,
        reason: LimitedReason,
    },
    /// No new accounts are made right now; existing ones sign in as usual.
    #[error("no new accounts right now")]
    SignupsClosed { retry_after: Option<Duration> },
    /// Moderators reset the crew's name, tag and motto; they stay locked until `until`.
    #[error("the crew's texts are locked")]
    TextLocked { until: Option<i64> },
    /// The service turned a chat text away: a link, a phone number or a listed word. `rule`: why
    /// a link was refused (CHAT2), when the service said.
    #[error("chat text refused: {reason:?}")]
    ChatRejected {
        reason: ChatRejection,
        rule: Option<LinkRule>,
    },
    /// A moderator muted the player in chat until `until` (Unix seconds, the hub's clock).
    #[error("muted in chat")]
    ChatMuted { until: Option<i64> },
    /// BAN-TYPES: the voice routes' `403 voice_muted`: a voice chat ban until `until` (Unix
    /// seconds).
    #[error("voice chat restricted")]
    VoiceMuted { until: Option<i64> },
    /// The service turned a plan's note away (FIX2): chat's `reason` (a link, a phone number, a
    /// listed word), or None for its form (a line break, more than 80 characters).
    #[error("plan note refused: {reason:?}")]
    PlanNoteRejected { reason: Option<ChatRejection> },
    /// The service turned a status note away (SOC-NOTE): chat's `reason`, or None for its form (a
    /// line break, more than 40 characters).
    #[error("status note refused: {reason:?}")]
    NoteRejected { reason: Option<ChatRejection> },
}

impl SocialError {
    /// The service's error code, when there is one.
    pub fn code(&self) -> Option<&ErrorCode> {
        match self {
            Self::Refused { code, .. } => Some(code),
            Self::IdentityTaken { .. } => Some(&ErrorCode::IdentityTaken),
            Self::Restricted { .. } => Some(&ErrorCode::AccountRestricted),
            Self::Limited { .. } => Some(&ErrorCode::AccountLimited),
            Self::SignupsClosed { .. } => Some(&ErrorCode::SignupsClosed),
            Self::TextLocked { .. } => Some(&ErrorCode::TeamTextLocked),
            Self::ChatRejected { .. } => Some(&ErrorCode::ChatRejected),
            Self::ChatMuted { .. } => Some(&ErrorCode::ChatMuted),
            Self::VoiceMuted { .. } => Some(&ErrorCode::VoiceMuted),
            Self::PlanNoteRejected { .. } => Some(&ErrorCode::InvalidPlanNote),
            Self::NoteRejected { .. } => Some(&ErrorCode::InvalidNote),
            _ => None,
        }
    }

    pub fn retry_after(&self) -> Option<Duration> {
        match self {
            Self::RateLimited { retry_after, .. }
            | Self::Unavailable { retry_after }
            | Self::SignupsClosed { retry_after }
            | Self::Limited { retry_after, .. } => *retry_after,
            _ => None,
        }
    }

    /// What a socket refusal is about, where the service said (CHAT2; see `Refused`).
    pub fn detail(&self) -> Option<&str> {
        match self {
            Self::Refused { detail, .. } => detail.as_deref(),
            _ => None,
        }
    }

    /// The chat quota of its own that ran out for the day (CHAT2), for a rate limit that says.
    pub fn quota(&self) -> Option<ChatQuota> {
        match self {
            Self::RateLimited { item, .. } => *item,
            _ => None,
        }
    }

    /// True when the same request can succeed later without any change (network trouble,
    /// rate limits, outages). Retry these with backoff, never in a tight loop.
    pub fn is_transient(&self) -> bool {
        matches!(
            self,
            Self::RateLimited { .. } | Self::Unavailable { .. } | Self::Network(_)
        )
    }
}

pub type Result<T, E = SocialError> = std::result::Result<T, E>;

/// Longest wait we honour from a `Retry-After` (the daily limits reset within 24 hours).
const MAX_RETRY_AFTER: Duration = Duration::from_secs(24 * 3600);

pub(crate) fn parse_retry_after(value: Option<&str>) -> Option<Duration> {
    let seconds: u64 = value?.trim().parse().ok()?;
    Some(Duration::from_secs(seconds).min(MAX_RETRY_AFTER))
}

#[derive(Deserialize)]
struct Envelope {
    error: ErrorBody,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ErrorBody {
    code: String,
    #[serde(default)]
    message: String,
    #[serde(default)]
    retry_after: Option<u64>,
    #[serde(default)]
    current: Option<SettingsMeta>,
    /// Unix seconds, or null (a ban): `account_restricted`, `account_limited`, `team_text_locked`,
    /// `voice_muted` (BAN-TYPES).
    #[serde(default)]
    until: Option<i64>,
    /// `account_limited`: what is limited.
    #[serde(default)]
    item: Option<String>,
    /// `account_limited` (SOC-ID): why, when the service says (`discord` or `account`).
    #[serde(default)]
    reason: Option<String>,
    /// `identity_taken` (HESAP-KURTARMA): the other account and the merge offer, read leniently.
    #[serde(default)]
    merge: Option<serde_json::Value>,
    /// `merge_refused`: why (`other_ways`, `restricted`, `protected`).
    #[serde(default)]
    why: Option<String>,
}

/// Maps a non-success response. Bodies that are not the service's JSON envelope (for example a
/// Cloudflare error page once a daily limit is exhausted) are mapped by status alone.
pub(crate) fn from_response(status: u16, retry_after: Option<&str>, body: &[u8]) -> SocialError {
    let header = parse_retry_after(retry_after);
    let envelope = serde_json::from_slice::<Envelope>(body)
        .ok()
        .map(|e| e.error);
    let retry_after = header.or_else(|| {
        envelope
            .as_ref()
            .and_then(|e| e.retry_after)
            .map(|seconds| Duration::from_secs(seconds).min(MAX_RETRY_AFTER))
    });
    match (status, envelope) {
        (401, _) => SocialError::Unauthorized,
        (429, body) => SocialError::RateLimited {
            retry_after,
            // SOC-ID's daily quotas name themselves; a minute's flood limit answers 429 too, and
            // every other answer keeps no item, as before.
            item: match body.and_then(|body| body.item).as_deref() {
                Some("name_changes") => Some(ChatQuota::NameChanges),
                Some("identity_changes") => Some(ChatQuota::IdentityChanges),
                _ => None,
            },
        },
        (412, Some(body)) => SocialError::SettingsConflict {
            current: body.current,
        },
        (500..=599, _) => SocialError::Unavailable { retry_after },
        (403, Some(body)) if body.code == "account_restricted" => {
            SocialError::Restricted { until: body.until }
        }
        (403, Some(body)) if body.code == "account_limited" => SocialError::Limited {
            item: LimitedKey::parse(body.item.as_deref().unwrap_or_default()),
            until: body.until,
            retry_after,
            reason: LimitedReason::parse(body.reason.as_deref().unwrap_or_default()),
        },
        (403, Some(body)) if body.code == "signups_closed" => {
            SocialError::SignupsClosed { retry_after }
        }
        (403, Some(body)) if body.code == "team_text_locked" => {
            SocialError::TextLocked { until: body.until }
        }
        (403, Some(body)) if body.code == "voice_muted" => {
            SocialError::VoiceMuted { until: body.until }
        }
        (_, Some(body)) if body.code == "identity_taken" => SocialError::IdentityTaken {
            merge: body.merge.as_ref().and_then(merge_offer_of).map(Box::new),
        },
        (_, Some(body)) => SocialError::Refused {
            status,
            code: ErrorCode::parse(&body.code),
            message: body.message,
            // A refused merge says why; no other HTTP refusal carries one.
            detail: body.why,
        },
        (_, None) => SocialError::Protocol(format!("HTTP {status} without an error body")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::Provider;

    #[test]
    fn identity_taken_carries_a_readable_merge_offer() {
        let body = br#"{"error":{"code":"identity_taken","message":"Linked to another account",
            "merge":{"offer":"sealed.ticket","allowed":true,"why":null,"provider":"microsoft",
            "account":{"name":"Elder_07","username":"elder07","avatar":null,"createdOn":"2026-11-02",
            "lastSeenOn":"2026-12-01","ways":["microsoft","pigeon"]},
            "brings":{"friends":3,"crews":1,"badges":0,"minecraft":true}}}}"#;
        let error = from_response(409, None, body);
        assert_eq!(error.code(), Some(&ErrorCode::IdentityTaken));
        let SocialError::IdentityTaken { merge: Some(merge) } = &error else {
            panic!("{error:?}");
        };
        assert_eq!(merge.offer.as_deref(), Some("sealed.ticket"));
        assert_eq!(merge.account.ways, [Provider::Microsoft]);
        assert_eq!(
            merge.brings.map(|b| (b.friends, b.minecraft)),
            Some((3, true))
        );
        // The sealed offer is never printed.
        assert!(!format!("{error:?} {error}").contains("sealed.ticket"));

        // An older service, and a merge object this version cannot use: the plain refusal.
        for body in [
            br#"{"error":{"code":"identity_taken","message":"x"}}"#.as_slice(),
            br#"{"error":{"code":"identity_taken","message":"x","merge":null}}"#,
            br#"{"error":{"code":"identity_taken","message":"x","merge":"yes"}}"#,
            br#"{"error":{"code":"identity_taken","message":"x","merge":{"allowed":true,"account":{"name":"a"}}}}"#,
            br#"{"error":{"code":"identity_taken","message":"x","merge":{"offer":"t","account":{"name":"a"}}}}"#,
            br#"{"error":{"code":"identity_taken","message":"x","merge":{"offer":"t","allowed":true,"account":{}}}}"#,
        ] {
            let error = from_response(409, None, body);
            assert!(
                matches!(error, SocialError::IdentityTaken { merge: None }),
                "{error:?}"
            );
            assert_eq!(error.code(), Some(&ErrorCode::IdentityTaken));
        }

        let body = br#"{"error":{"code":"merge_refused","message":"x","why":"other_ways"}}"#;
        let error = from_response(403, None, body);
        assert_eq!(error.code(), Some(&ErrorCode::MergeRefused));
        assert_eq!(error.detail(), Some("other_ways"));
        let body = br#"{"error":{"code":"merge_stale","message":"x"}}"#;
        assert_eq!(
            from_response(409, None, body).code(),
            Some(&ErrorCode::MergeStale)
        );
    }

    #[test]
    fn codes_round_trip() {
        for (name, code) in CODES {
            assert_eq!(&ErrorCode::parse(name), code);
            assert_eq!(code.as_str(), *name);
        }
        assert_eq!(
            ErrorCode::parse("brand_new"),
            ErrorCode::Other("brand_new".into())
        );
        assert_eq!(ErrorCode::Other("x".into()).to_string(), "x");
    }

    #[test]
    fn maps_statuses_and_envelopes() {
        let body = br#"{"error":{"code":"rate_limited","message":"Daily limit","retryAfter":120}}"#;
        let error = from_response(429, None, body);
        assert!(
            matches!(error, SocialError::RateLimited { retry_after: Some(d), item: None } if d.as_secs() == 120)
        );
        assert!(error.is_transient());

        let error = from_response(429, Some("30"), b"<html>Cloudflare</html>");
        assert_eq!(error.retry_after(), Some(Duration::from_secs(30)));

        assert!(matches!(
            from_response(401, None, b"{}"),
            SocialError::Unauthorized
        ));
        assert!(matches!(
            from_response(503, Some("999999"), b""),
            SocialError::Unavailable { retry_after: Some(d) } if d == MAX_RETRY_AFTER
        ));

        let body = br#"{"error":{"code":"code_not_found","message":"No user has this code"}}"#;
        let error = from_response(404, None, body);
        assert_eq!(error.code(), Some(&ErrorCode::CodeNotFound));
        assert!(!error.is_transient());

        let body = br#"{"error":{"code":"precondition_failed","message":"x","current":{"version":3,"updatedAt":1,"device":"PC","size":10}}}"#;
        match from_response(412, None, body) {
            SocialError::SettingsConflict {
                current: Some(meta),
            } => assert_eq!(meta.version, 3),
            other => panic!("unexpected {other:?}"),
        }

        let body = br#"{"error":{"code":"internal","message":"Internal error"}}"#;
        assert!(matches!(
            from_response(500, None, body),
            SocialError::Unavailable { retry_after: None }
        ));
        assert!(matches!(
            from_response(418, None, b"teapot"),
            SocialError::Protocol(_)
        ));
    }

    #[test]
    fn restrictions_limits_and_closed_sign_ups_keep_their_details() {
        let banned = br#"{"error":{"code":"account_restricted","message":"x","until":null}}"#;
        assert!(matches!(
            from_response(403, None, banned),
            SocialError::Restricted { until: None }
        ));
        let suspended =
            br#"{"error":{"code":"account_restricted","message":"x","until":1792600000}}"#;
        let error = from_response(403, None, suspended);
        assert!(matches!(
            error,
            SocialError::Restricted {
                until: Some(1_792_600_000)
            }
        ));
        assert_eq!(error.code(), Some(&ErrorCode::AccountRestricted));

        let limited = br#"{"error":{"code":"account_limited","message":"x","item":"crew_invites",
            "until":1792600000,"retryAfter":3600}}"#;
        match from_response(403, None, limited) {
            SocialError::Limited {
                item,
                until,
                retry_after,
                reason,
            } => {
                assert_eq!(item, LimitedKey::CrewInvites);
                assert_eq!(until, Some(1_792_600_000));
                assert_eq!(retry_after, Some(Duration::from_secs(3_600)));
                // No `reason` (an older service): its Discord account is new.
                assert_eq!(reason, LimitedReason::Discord);
            }
            other => panic!("unexpected {other:?}"),
        }
        let unknown = br#"{"error":{"code":"account_limited","message":"x","item":"rockets"}}"#;
        assert!(matches!(
            from_response(403, None, unknown),
            SocialError::Limited {
                item: LimitedKey::Other,
                ..
            }
        ));
        let closed = br#"{"error":{"code":"signups_closed","message":"x","retryAfter":7200}}"#;
        assert_eq!(
            from_response(403, None, closed).retry_after(),
            Some(Duration::from_secs(7_200))
        );
        let locked = br#"{"error":{"code":"team_text_locked","message":"x","until":1792600000}}"#;
        assert!(matches!(
            from_response(403, None, locked),
            SocialError::TextLocked {
                until: Some(1_792_600_000)
            }
        ));
        // BAN-TYPES: a voice chat ban keeps its end.
        let voice = br#"{"error":{"code":"voice_muted","message":"x","until":1792600000}}"#;
        let error = from_response(403, None, voice);
        assert_eq!(error.code(), Some(&ErrorCode::VoiceMuted));
        assert!(matches!(
            error,
            SocialError::VoiceMuted {
                until: Some(1_792_600_000)
            }
        ));
        // Any other 403 stays a refusal with its code.
        let founder = br#"{"error":{"code":"team_founder_only","message":"x"}}"#;
        assert_eq!(
            from_response(403, None, founder).code(),
            Some(&ErrorCode::TeamFounderOnly)
        );
        let target = br#"{"error":{"code":"target_not_found","message":"x"}}"#;
        assert_eq!(
            from_response(404, None, target).code(),
            Some(&ErrorCode::TargetNotFound)
        );
    }
}
