//! Crew capes (CREW-CAPE; the service's README "Crew capes") and the sale of Premium Club ("Premium
//! Club"). A crew whose leader or a moderator holds the badge Studio named may choose a cape; its
//! members put it on for themselves, and players with the in-game overlay see it.
//!
//! The service keeps plain textures: the crew's colour and emblem are put on by the app (the
//! `pl-cape` crate). The game's list ([`CapeFeed`]) needs no session and names players by a digest
//! of their game name.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// The service offers crew capes (Studio's switch is on): `teamFeatures` lists it.
pub const TEAM_FEATURE_CAPES: &str = "capes";

/// How long the game's list is good when the service does not say, and the bounds of what it says.
const FEED_TTL: (u64, u64, u64) = (300, 1_800, 86_400);

/// What a crew wears.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum CapeChoice {
    /// A design of Studio's catalogue.
    Design { id: u32 },
    /// The crew's own approved design.
    Own,
}

/// How the design a crew sent last stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum OwnCapeState {
    Waiting,
    Approved,
    Refused,
}

/// The design a crew sent last.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OwnCape {
    pub state: OwnCapeState,
    /// Base64 of its 64x32 PNG.
    pub png: String,
    /// Refused: why, in the staff's words.
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub at: i64,
}

/// A crew's cape as one of its members sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CrewCape {
    #[serde(default)]
    pub cape: Option<CapeChoice>,
    /// The design it wears, also one that can no longer be chosen.
    #[serde(default)]
    pub design: Option<CapeDesign>,
    /// The player chooses it (the leader, a moderator).
    #[serde(default)]
    pub may: bool,
    /// The crew has the right: its leader or a moderator holds the badge.
    #[serde(default)]
    pub entitled: bool,
    /// The player wears it.
    #[serde(default)]
    pub worn: bool,
    /// The player's proven game name; none: no game account is linked yet.
    #[serde(default)]
    pub name: Option<String>,
    /// Crews may send a design of their own.
    #[serde(default)]
    pub custom: bool,
    /// Base64 of the crew's own approved design.
    #[serde(default)]
    pub own_png: Option<String>,
    /// What was sent last; only for those who choose.
    #[serde(default)]
    pub own: Option<OwnCape>,
}

/// A name in both languages.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct CapeName {
    pub tr: String,
    pub en: String,
}

/// A design a crew may choose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct CapeDesign {
    pub id: u32,
    #[serde(default)]
    pub name: CapeName,
    /// Its grey pixels take the crew's colour.
    #[serde(default)]
    pub tint: bool,
    /// Where the crew's emblem goes: `none`, `top`, `center` or `low`.
    #[serde(default)]
    pub emblem: String,
    /// Base64 of its 64x32 PNG.
    pub png: String,
}

/// A design in the game's list.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct FeedDesign {
    #[serde(default)]
    pub tint: bool,
    #[serde(default)]
    pub emblem: String,
    pub png: String,
}

/// A crew in the game's list.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct FeedCrew {
    /// The design it wears, by its number; none: its own.
    #[serde(default, rename = "d")]
    pub design: Option<u32>,
    /// Its own design, a key of [`CapeFeed::own`].
    #[serde(default, rename = "o")]
    pub own: Option<String>,
    #[serde(default, rename = "c")]
    pub color: String,
    #[serde(default, rename = "e")]
    pub emblem: String,
    /// Who wears it: digests of their game names (`pl_cape::name_key`).
    #[serde(default)]
    pub who: Vec<String>,
}

/// Who wears what (`GET /v1/capes`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct CapeFeed {
    /// How long a copy is good (seconds); read it with [`CapeFeed::ttl`].
    #[serde(default, rename = "ttl")]
    ttl_seconds: u64,
    #[serde(default)]
    pub designs: HashMap<u32, FeedDesign>,
    #[serde(default)]
    pub own: HashMap<String, String>,
    #[serde(default)]
    pub crews: Vec<FeedCrew>,
}

impl CapeFeed {
    /// How long this copy is good, in seconds.
    pub fn ttl(&self) -> u64 {
        let (least, usual, most) = FEED_TTL;
        match self.ttl_seconds {
            0 => usual,
            said => said.clamp(least, most),
        }
    }
}

/// The offer: what Premium Club costs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ClubSale {
    pub price_kurus: u32,
}

/// An open card page on mc.projects.gg.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ClubOrder {
    pub id: String,
    pub url: String,
    /// Unix seconds.
    pub until: i64,
}

/// Premium Club for this player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Club {
    #[serde(default)]
    pub member: bool,
    /// None: not on sale.
    #[serde(default)]
    pub sale: Option<ClubSale>,
    /// The account has the Discord account the role goes to.
    #[serde(default)]
    pub discord: bool,
    #[serde(default)]
    pub order: Option<ClubOrder>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_games_list() {
        let feed: CapeFeed = serde_json::from_str(
            r#"{"v":1,"ttl":1800,"designs":{"3":{"tint":true,"emblem":"center","png":"QQ=="}},
                "own":{"00112233aabbccdd":"Qg=="},"crews":[
                {"d":3,"o":null,"c":"gold","e":"sword","who":["3872de917eac8ca4"]},
                {"d":null,"o":"00112233aabbccdd","c":"teal","e":"wolf","who":[],"later":1}]}"#,
        )
        .unwrap();
        assert_eq!(feed.ttl(), 1_800);
        assert_eq!(feed.designs[&3].emblem, "center");
        assert_eq!(feed.crews[0].design, Some(3));
        assert_eq!(feed.crews[1].own.as_deref(), Some("00112233aabbccdd"));
        // Off, or a service that says nothing of it.
        let empty: CapeFeed = serde_json::from_str("{}").unwrap();
        assert!(empty.crews.is_empty());
        assert_eq!(empty.ttl(), 1_800);
        let hasty: CapeFeed = serde_json::from_str(r#"{"ttl":1}"#).unwrap();
        assert_eq!(hasty.ttl(), 300);
    }

    #[test]
    fn reads_a_crews_cape() {
        let cape: CrewCape = serde_json::from_str(
            r#"{"cape":{"kind":"design","id":7},"may":true,"entitled":true,"worn":false,
                "name":"Tilki_42","custom":true,"ownPng":null,
                "own":{"state":"refused","png":"QQ==","reason":"Okunmuyor","at":5}}"#,
        )
        .unwrap();
        assert_eq!(cape.cape, Some(CapeChoice::Design { id: 7 }));
        assert_eq!(cape.own.unwrap().state, OwnCapeState::Refused);
        assert_eq!(
            serde_json::to_string(&CapeChoice::Own).unwrap(),
            r#"{"kind":"own"}"#
        );
    }
}
