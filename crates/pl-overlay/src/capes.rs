//! CREW-CAPE: the crew capes players wear, for the game (`docs/tasks/crew-cape.md`, "Sözleşme 2").
//!
//! The mod names the players it sees, on any server, on LAN and in singleplayer (`cape-who`,
//! [`MAX_ASKED`] a frame). The app answers who of them wears a cape now, with its picture ready to
//! draw ([`crate::Overlay::on_capes`]), from the list it holds: the names stay on this computer. The
//! session tells the mod (`capes`), each picture once a connection. The app says when its list
//! changed ([`crate::Overlay::capes_changed`]): the mod asks again about the players it sees. The
//! launcher's own switch is [`crate::Overlay::set_capes`], off until the app says otherwise.
//!
//! Nothing here knows where the list comes from, whose capes count or how a picture is made.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::Engine;
use tokio::sync::mpsc;

use crate::protocol::{MAX_LAUNCHER_FRAME, ToGame};

/// Players one `cape-who` names at most; the rest are not read.
pub const MAX_ASKED: usize = 100;
/// A cape's picture at most, in bytes (64 × 32 PNG; the service takes up to 4 KB).
pub const MAX_PNG: usize = 8 * 1024;
/// A game name at most.
const MAX_NAME: usize = 16;
/// `cape-who`s heard in [`ASK_WINDOW`] at most: the mod sends one a second at most.
pub(crate) const MAX_ASKS: usize = 90;
pub(crate) const ASK_WINDOW: Duration = Duration::from_secs(60);
/// Pictures a connection remembers it sent: an older one goes again with the next player who wears
/// it. The mod keeps more than these, so it has every picture counted as sent.
const MAX_SENT: usize = 256;
/// One `capes` frame at most, roughly (the mod drops the connection over [`MAX_LAUNCHER_FRAME`]).
const FRAME_BUDGET: usize = MAX_LAUNCHER_FRAME / 2;

/// The cape a player wears, as the launcher draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cape {
    /// The picture's name: 16 lowercase hex digits, the same for the same picture (a whole crew's).
    pub sha: String,
    /// The finished 64 × 32 PNG, at most [`MAX_PNG`] bytes.
    pub png: Arc<[u8]>,
}

impl Cape {
    fn sendable(&self) -> bool {
        self.sha.len() == 16
            && self
                .sha
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            && !self.png.is_empty()
            && self.png.len() <= MAX_PNG
    }
}

/// Who wears a cape among the players asked about, by the name as it was asked; anyone missing
/// wears none.
pub type CapesFuture = Pin<Box<dyn Future<Output = HashMap<String, Cape>> + Send>>;

/// Asks the app who wears what (none: the app did not wire it).
pub(crate) type CapesFn = Arc<dyn Fn(Vec<String>) -> Option<CapesFuture> + Send + Sync>;

/// The app's answer on its way back to the session.
pub(crate) struct CapesAnswer {
    turn: u64,
    names: Vec<String>,
    capes: HashMap<String, Cape>,
}

/// One session's side of the capes.
pub(crate) struct CapesLink {
    /// The launcher's switch.
    pub(crate) on: bool,
    ask: CapesFn,
    /// When the mod's last asks came.
    pub(crate) recent: VecDeque<Instant>,
    /// Counts what makes an answer on its way worthless: a new connection, a changed list, the
    /// switch.
    turn: u64,
    /// The pictures this connection has, oldest first.
    sent: HashSet<String>,
    sent_order: VecDeque<String>,
    answers: mpsc::UnboundedSender<CapesAnswer>,
    pub(crate) answers_rx: Option<mpsc::UnboundedReceiver<CapesAnswer>>,
}

impl CapesLink {
    pub(crate) fn new(on: bool, ask: CapesFn) -> Self {
        let (answers, answers_rx) = mpsc::unbounded_channel();
        Self {
            on,
            ask,
            recent: VecDeque::new(),
            turn: 0,
            sent: HashSet::new(),
            sent_order: VecDeque::new(),
            answers,
            answers_rx: Some(answers_rx),
        }
    }

    /// The mod starts with nothing: a new connection, or the switch went off.
    pub(crate) fn forget(&mut self) {
        self.turn += 1;
        self.sent.clear();
        self.sent_order.clear();
    }

    /// The list changed: what is on its way is from the old one.
    pub(crate) fn changed(&mut self) {
        self.turn += 1;
    }

    /// Hands the players on to the app, outside the session's task.
    pub(crate) fn ask(&self, names: Vec<String>) {
        let names = asked(names);
        if names.is_empty() {
            return;
        }
        let Some(asking) = (self.ask)(names.clone()) else {
            return;
        };
        let turn = self.turn;
        let answers = self.answers.clone();
        tokio::spawn(async move {
            let capes = asking.await;
            let _ = answers.send(CapesAnswer { turn, names, capes });
        });
    }

    /// The frames of an answer; none for one that came too late.
    pub(crate) fn frames(&mut self, answer: CapesAnswer) -> Vec<ToGame> {
        if answer.turn != self.turn || !self.on {
            return Vec::new();
        }
        let mut frames = Vec::new();
        let mut who = BTreeMap::new();
        let mut art = BTreeMap::new();
        let mut size = 0;
        for name in answer.names {
            let cape = answer.capes.get(&name).filter(|cape| {
                let sendable = cape.sendable();
                if !sendable {
                    tracing::warn!(
                        sha = cape.sha,
                        "a crew cape's picture cannot go to the game"
                    );
                }
                sendable
            });
            let picture = cape
                .filter(|cape| !self.sent.contains(&cape.sha))
                .map(|cape| base64::engine::general_purpose::STANDARD.encode(&cape.png));
            // The quotes, colons and commas with them.
            let more = name.len() + 32 + picture.as_ref().map_or(0, |png| png.len() + 32);
            if size + more > FRAME_BUDGET {
                frames.push(ToGame::Capes {
                    who: std::mem::take(&mut who),
                    art: std::mem::take(&mut art),
                });
                size = 0;
            }
            size += more;
            if let (Some(cape), Some(picture)) = (cape, picture) {
                self.remember(&cape.sha);
                art.insert(cape.sha.clone(), picture);
            }
            who.insert(name, cape.map(|cape| cape.sha.clone()));
        }
        if !who.is_empty() {
            frames.push(ToGame::Capes { who, art });
        }
        frames
    }

    fn remember(&mut self, sha: &str) {
        self.sent.insert(sha.to_owned());
        self.sent_order.push_back(sha.to_owned());
        while self.sent_order.len() > MAX_SENT {
            if let Some(old) = self.sent_order.pop_front() {
                self.sent.remove(&old);
            }
        }
    }
}

/// The names of an ask worth answering: game names, each once, [`MAX_ASKED`] at most.
fn asked(names: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    names
        .into_iter()
        .take(MAX_ASKED)
        .filter(|name| {
            (1..=MAX_NAME).contains(&name.len())
                && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        })
        .filter(|name| seen.insert(name.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link() -> CapesLink {
        CapesLink::new(true, Arc::new(|_| None))
    }

    fn cape(n: usize, bytes: usize) -> Cape {
        Cape {
            sha: format!("{n:016x}"),
            png: vec![7; bytes].into(),
        }
    }

    fn answer(link: &CapesLink, capes: &[(&str, Option<Cape>)]) -> CapesAnswer {
        CapesAnswer {
            turn: link.turn,
            names: capes.iter().map(|(name, _)| (*name).to_owned()).collect(),
            capes: capes
                .iter()
                .filter_map(|(name, cape)| Some(((*name).to_owned(), cape.clone()?)))
                .collect(),
        }
    }

    fn json(frames: &[ToGame]) -> Vec<serde_json::Value> {
        frames
            .iter()
            .map(|frame| serde_json::to_value(frame).unwrap())
            .collect()
    }

    #[test]
    fn a_picture_goes_once_for_a_whole_crew() {
        let mut link = link();
        let answer_a = answer(
            &link,
            &[
                ("Ayse", Some(cape(1, 3))),
                ("Can", None),
                ("Ece_", Some(cape(1, 3))),
            ],
        );
        assert_eq!(
            json(&link.frames(answer_a)),
            [serde_json::json!({
                "t":"capes",
                "who":{"Ayse":"0000000000000001","Can":null,"Ece_":"0000000000000001"},
                "art":{"0000000000000001":"BwcH"}
            })]
        );
        let later = answer(&link, &[("Mert", Some(cape(1, 3)))]);
        assert_eq!(
            json(&link.frames(later)),
            [serde_json::json!({"t":"capes","who":{"Mert":"0000000000000001"},"art":{}})]
        );
        // The mod dropped everything (the switch went off and on): the picture goes again.
        link.forget();
        let again = answer(&link, &[("Mert", Some(cape(1, 3)))]);
        assert_eq!(
            json(&link.frames(again))[0]["art"],
            serde_json::json!({"0000000000000001":"BwcH"})
        );
    }

    #[test]
    fn an_answer_from_before_a_change_is_dropped() {
        let mut link = link();
        let old = answer(&link, &[("Ayse", Some(cape(1, 3)))]);
        link.changed();
        assert!(link.frames(old).is_empty());
        let off = answer(&link, &[("Ayse", Some(cape(1, 3)))]);
        link.on = false;
        assert!(link.frames(off).is_empty());
    }

    #[test]
    fn a_full_answer_is_split_under_the_longest_frame() {
        let mut link = link();
        let names: Vec<String> = (0..MAX_ASKED).map(|n| format!("Oyuncu_{n}")).collect();
        let all = CapesAnswer {
            turn: link.turn,
            capes: names
                .iter()
                .enumerate()
                .map(|(n, name)| (name.clone(), cape(n, MAX_PNG)))
                .collect(),
            names: names.clone(),
        };
        let frames = link.frames(all);
        assert!(frames.len() > 1);
        let mut told = Vec::new();
        for frame in &frames {
            let text = serde_json::to_string(frame).unwrap();
            assert!(text.len() < MAX_LAUNCHER_FRAME, "{}", text.len());
            let ToGame::Capes { who, art } = frame else {
                panic!("{frame:?}");
            };
            // A player's picture comes with them, never later.
            for (name, sha) in who {
                assert!(art.contains_key(sha.as_ref().unwrap()));
                told.push(name.clone());
            }
        }
        told.sort();
        let mut names = names;
        names.sort();
        assert_eq!(told, names);
    }

    #[test]
    fn a_picture_the_mod_would_refuse_never_goes() {
        let mut link = link();
        let broken = Cape {
            sha: "../secret".into(),
            png: vec![7; 3].into(),
        };
        let bad = answer(
            &link,
            &[
                ("Ayse", Some(cape(1, MAX_PNG + 1))),
                ("Can", Some(cape(2, 0))),
                ("Ece_", Some(broken)),
            ],
        );
        assert_eq!(
            json(&link.frames(bad)),
            [serde_json::json!({"t":"capes","who":{"Ayse":null,"Can":null,"Ece_":null},"art":{}})]
        );
    }

    #[test]
    fn the_oldest_pictures_are_forgotten_and_go_again() {
        let mut link = link();
        for n in 0..=MAX_SENT {
            let one = answer(&link, &[("Ayse", Some(cape(n, 3)))]);
            assert_eq!(link.frames(one).len(), 1);
        }
        assert_eq!(link.sent.len(), MAX_SENT);
        for (n, goes_again) in [(0, true), (MAX_SENT, false)] {
            let one = answer(&link, &[("Ayse", Some(cape(n, 3)))]);
            let ToGame::Capes { art, .. } = &link.frames(one)[0] else {
                panic!("capes");
            };
            assert_eq!(!art.is_empty(), goes_again, "{n}");
        }
    }

    #[test]
    fn only_game_names_are_asked_about() {
        let names = ["Ayse", "", "Ayse", ".BedrockAli", "Ece Su", "ça", "a_b"];
        let mut asked_for: Vec<String> = names.map(str::to_owned).to_vec();
        asked_for.push("x".repeat(MAX_NAME + 1));
        assert_eq!(asked(asked_for), ["Ayse", "a_b"]);
        let many = (0..MAX_ASKED + 5).map(|n| format!("p{n}")).collect();
        assert_eq!(asked(many).len(), MAX_ASKED);
    }
}
