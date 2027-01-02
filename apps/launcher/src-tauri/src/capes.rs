//! Crew capes for the running game (CREW-CAPE): who of the players the game sees wears which cape.
//!
//! The friends service's list (`GET /v1/capes`, no session) is read when the game first asks and again
//! once it is old while a game runs ([`agent::Keeper`]): without one nothing is asked. A list that cannot be
//! read leaves the last one, and is tried again after [`RETRY`]. The crew's colour, its emblem and what
//! it changed on the design are drawn here (`pl-cape`), each crew's cape once.

pub mod agent;

use std::collections::HashMap;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use pl_overlay::Overlay;
use pl_social::{CapeFeed, SocialService};
use tokio::sync::Mutex;

/// After a list that could not be read.
const RETRY: Duration = Duration::from_secs(300);

/// A cape as the service keeps it, made the crew's. `spot` and `tint` are a design's, `custom` what the
/// crew changed on it; a crew's own design has none of them.
pub fn dressed(
    png: &str,
    color: &str,
    emblem: &str,
    tint: bool,
    spot: &str,
    custom: Option<&pl_cape::Custom>,
) -> Option<pl_cape::Cape> {
    let bytes = STANDARD.decode(png).ok()?;
    let cape = pl_cape::Cape::from_png(&bytes).ok()?;
    let spot = pl_cape::Spot::from_key(spot);
    if !tint && spot == pl_cape::Spot::None {
        return Some(cape);
    }
    Some(cape.dressed(pl_cape::Look {
        color,
        emblem,
        tint,
        spot,
        custom,
    }))
}

/// The list as this launcher holds it.
#[derive(Default)]
struct Book {
    feed: CapeFeed,
    etag: Option<String>,
    /// When it is read again; none: now.
    due: Option<Instant>,
    /// A player's digest → their crew's place in the list.
    who: HashMap<String, usize>,
    /// A crew's place → its finished cape (none: a picture that cannot be drawn).
    drawn: HashMap<usize, Option<pl_overlay::Cape>>,
}

impl Book {
    fn old(&self, now: Instant) -> bool {
        self.due.is_none_or(|due| due <= now)
    }

    fn take(&mut self, feed: CapeFeed, etag: Option<String>) {
        self.who = feed
            .crews
            .iter()
            .enumerate()
            .flat_map(|(crew, entry)| entry.who.iter().map(move |who| (who.clone(), crew)))
            .collect();
        self.feed = feed;
        self.etag = etag;
        self.drawn.clear();
    }

    fn cape(&mut self, name: &str) -> Option<pl_overlay::Cape> {
        let crew = *self.who.get(&pl_cape::name_key(name))?;
        self.crew(crew)
    }

    fn crew(&mut self, crew: usize) -> Option<pl_overlay::Cape> {
        if let Some(drawn) = self.drawn.get(&crew) {
            return drawn.clone();
        }
        let drawn = self.draw(crew);
        if drawn.is_none() {
            tracing::warn!("a crew's cape in the list cannot be drawn");
        }
        self.drawn.insert(crew, drawn.clone());
        drawn
    }

    fn draw(&self, crew: usize) -> Option<pl_overlay::Cape> {
        let crew = self.feed.crews.get(crew)?;
        let cape = match (&crew.own, crew.design) {
            (Some(own), _) => dressed(
                self.feed.own.get(own)?,
                &crew.color,
                &crew.emblem,
                false,
                "none",
                None,
            ),
            (None, Some(design)) => {
                let design = self.feed.designs.get(&design)?;
                dressed(
                    &design.png,
                    &crew.color,
                    &crew.emblem,
                    design.tint,
                    &design.emblem,
                    crew.custom.as_ref(),
                )
            }
            (None, None) => None,
        }?;
        Some(pl_overlay::Cape {
            sha: cape.id(),
            png: cape.to_png().into(),
        })
    }
}

static BOOK: std::sync::LazyLock<Mutex<Book>> = std::sync::LazyLock::new(Mutex::default);

/// Answers the running game's questions from the list.
pub fn attach(overlay: &Overlay, social: &SocialService) {
    overlay.set_capes(overlay.config().capes);
    let social = social.clone();
    let hub = overlay.clone();
    overlay.on_capes(move |names| {
        let social = social.clone();
        let hub = hub.clone();
        async move { who_wears(&hub, &social, names).await }
    });
}

async fn who_wears(
    overlay: &Overlay,
    social: &SocialService,
    names: Vec<String>,
) -> HashMap<String, pl_overlay::Cape> {
    // Held while the list is read: several games ask once.
    let mut book = BOOK.lock().await;
    if book.old(Instant::now()) {
        refresh(&mut book, overlay, social).await;
    }
    names
        .into_iter()
        .filter_map(|name| book.cape(&name).map(|cape| (name, cape)))
        .collect()
}

async fn refresh(book: &mut Book, overlay: &Overlay, social: &SocialService) {
    let Some(client) = social.open_client() else {
        book.due = Some(Instant::now() + RETRY);
        return;
    };
    // The game's own first question is answered from what is read now; any other time it asked
    // before, or was told that nobody wears a cape.
    let told = book.etag.is_some() || book.due.is_some();
    book.due = Some(
        Instant::now()
            + match client.cape_feed(book.etag.as_deref()).await {
                Ok(Some((feed, etag))) => {
                    let ttl = feed.ttl();
                    book.take(feed, etag);
                    if told {
                        overlay.capes_changed();
                    }
                    Duration::from_secs(ttl)
                }
                Ok(None) => Duration::from_secs(book.feed.ttl()),
                Err(error) => {
                    tracing::info!(%error, "the crew capes could not be read now");
                    RETRY
                }
            },
    );
}

/// The player changed their crew's cape or what they wear: the running game shows it at once.
pub async fn changed(overlay: &Overlay) {
    BOOK.lock().await.due = None;
    overlay.capes_changed();
    agent::touch();
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn feed(name: &str) -> CapeFeed {
        let back = [[[128, 128, 128, 255]; 10]; 16];
        let png = STANDARD.encode(pl_cape::Cape::from_back(&back).to_png());
        serde_json::from_value(serde_json::json!({
            "ttl": 600,
            "designs": {"3": {"tint": true, "emblem": "center", "png": png}},
            "own": {"00112233aabbccdd": png},
            "crews": [
                {"d": 3, "o": null, "c": "crimson", "e": "wolf", "who": [pl_cape::name_key(name)]},
                {"d": null, "o": "00112233aabbccdd", "c": "teal", "e": "star",
                 "who": [pl_cape::name_key("KorAtesi")]},
                {"d": 9, "o": null, "c": "teal", "e": "star", "who": [pl_cape::name_key("Mavi_")]}
            ]
        }))
        .unwrap()
    }

    #[test]
    fn a_player_wears_their_crews_cape_by_any_case_of_the_name() {
        let mut book = Book::default();
        book.take(feed("Tilki_42"), None);
        let cape = book.cape("TILKI_42").unwrap();
        assert_eq!(cape.sha.len(), 16);
        // In the crew's colour, with its emblem: not the grey design itself.
        assert_ne!(cape.sha, book.cape("KorAtesi").unwrap().sha);
        assert_eq!(book.cape("tilki_42"), Some(cape));
        // Nobody's, and a design the list does not have.
        assert_eq!(book.cape("Baskasi"), None);
        assert_eq!(book.cape("Mavi_"), None);
    }

    #[test]
    fn a_new_list_forgets_the_old_capes() {
        let mut book = Book::default();
        book.take(feed("Tilki_42"), None);
        assert!(book.cape("Tilki_42").is_some());
        book.take(CapeFeed::default(), None);
        assert_eq!(book.cape("Tilki_42"), None);
        assert!(book.old(Instant::now()));
    }
}
