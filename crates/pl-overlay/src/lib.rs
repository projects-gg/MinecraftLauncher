//! Local bridge between Projects Launcher and the in-game overlay mod (`mods/projects-overlay`).
//!
//! For every game launch the launcher binds `127.0.0.1` on a port the OS picks and makes a fresh random
//! token ([`Overlay::start`], [`Bridge::bind`]). Both reach the game as JVM system properties
//! ([`Endpoint::jvm_args`]); the token's value must be masked wherever launch commands are logged
//! ([`Endpoint::secret`], [`is_secret_jvm_arg`]). The mod connects, proves it knows the token, and
//! then both sides exchange newline-delimited JSON frames ([`protocol`]).
//!
//! Nothing here can make the game do anything: the launcher only sends things to show, and the mod
//! only sends what the player did in its panel. The two exceptions the owner approved are a
//! confirmed "Bağlan" ([`Overlay::connect_in_game`]) and, at the game's start, the Projects
//! sub-server the player picked ([`route_pick`], [`route_jvm_arg`]), whose command the mod sends
//! once after the lobby's login. What the mod hears is made from the friends
//! feature's views (`feed`); which social events become in-game toasts is decided by [`policy`], in
//! Rust, because the launcher's web view may rest while the window is hidden.
//!
//! Costs nothing while idle: between games every update is dropped at once, during a game the
//! tasks wait on their channels and sockets (no timers, no polling).
//!
//! The mod itself ships with the launcher, one jar per Minecraft version; [`install`] keeps the
//! right one in the instance a game starts from (OVL-B). Its client tweaks ([`tweaks`],
//! DIALOG-FOCUS) need no bridge: one launch property names the ones on.

mod afk;
pub mod avatar;
pub mod capes;
pub mod fabric_wait;
mod fast_packs;
mod feed;
mod host;
mod hub;
pub mod install;
pub mod links;
pub mod mention;
pub mod policy;
pub mod protocol;
pub mod rchat;
mod route;
mod server;
mod session;
#[cfg(test)]
mod tests;
mod token;
pub mod tweaks;
mod typing;
pub mod voice;

pub use capes::{Cape, CapesFuture};
pub use fast_packs::{FastPacksWork, fast_packs_work};
pub use feed::{MAX_CONVS, MAX_FRIENDS};
pub use host::{HostSignal, HostSink, WorldsShown};
pub use hub::{
    LANGUAGE_FILE, Overlay, OverlayConfig, OverlayStatus, SocNextPrefs, read_language_pick,
    write_language_pick,
};
pub use route::{RouteLaunch, route_pick};
pub use server::{
    BYE_TIMEOUT, Bridge, BridgeEvent, ConnId, Control, EMOJI_ARG, Endpoint, FAST_PACKS_ARG,
    LANG_ARG, PACK_MEMORY_ARG, PANEL_ARG, PORT_ARG, ROUTE_ARG, TOKEN_ARG, WORLD_ARG,
    fast_packs_jvm_arg, is_secret_jvm_arg, pack_memory_jvm_arg, route_jvm_arg, world_jvm_arg,
};
pub use session::{CONNECT_WAIT, ConnectOutcome, Manage, Managed, PeopleChange, SocialActions};
pub use token::SessionToken;
pub use tweaks::{ClientTweaks, TWEAKS_ARG};
pub use voice::{ThumbFuture, VoiceAct, VoiceFuture};
