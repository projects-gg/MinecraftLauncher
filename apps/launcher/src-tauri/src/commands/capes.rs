//! Crew capes on the crew page and the sale of Premium Club (CREW-CAPE). The interface shows any of it
//! only while the service lists `capes` in `teamFeatures` (Studio's switch). Pictures reach the page
//! finished (`crate::capes::dressed`), so what a crew picks is what the game draws.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use pl_cape::{Cape, CapeError, Custom};
use pl_lang::{Lang, pick};
use pl_social::{CapeChoice, CapeDesign, CapeName, Club, CrewCape, OwnCape, SocialError};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};
use tokio::sync::Mutex;

use crate::capes::dressed;
use crate::error::{CmdError, CmdResult};
use crate::state::AppState;

/// The crew's colour and emblem, as its card has them.
#[derive(Debug, Clone, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CapeLook {
    pub color: String,
    pub emblem: String,
}

/// A crew's cape on its page. Pictures are base64 of 64x32 PNGs.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CrewCapePage {
    pub cape: Option<CapeChoice>,
    /// What the crew wears, finished; none: no cape.
    pub picture: Option<String>,
    /// The design's name; none for the crew's own.
    pub name: Option<CapeName>,
    /// The player chooses it (the leader, a moderator).
    pub may: bool,
    /// The leader or a moderator holds the badge capes need.
    pub entitled: bool,
    /// The player wears it.
    pub worn: bool,
    /// The player's linked game account.
    pub game_name: Option<String>,
    /// Crews may send a design of their own.
    pub custom: bool,
    /// The crew's own approved design.
    pub own: Option<String>,
    /// The design sent last, while it waits or after it was refused.
    pub sent: Option<OwnCape>,
}

/// A design the crew may pick, in its colours.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CapeOption {
    pub id: u32,
    pub name: CapeName,
    pub picture: String,
    /// The crew may change it (the cape editor).
    pub editable: bool,
    /// It has a light part for a second colour, and a trim.
    pub two_tone: bool,
    pub trimmed: bool,
    /// What its cloth and its light part look like in the crew's colour, as `#rrggbb`.
    pub cloth: String,
    pub light: String,
    /// Where its emblem goes: `none`, `top`, `center` or `low`.
    pub spot: String,
}

fn option(design: &CapeDesign, look: &CapeLook) -> Option<CapeOption> {
    let texture = Cape::from_png(&STANDARD.decode(&design.png).ok()?).ok()?;
    let [cloth, light] = texture
        .cloths(&look.color)
        .map(|[r, g, b, _]| format!("#{r:02x}{g:02x}{b:02x}"));
    Some(CapeOption {
        id: design.id,
        name: design.name.clone(),
        picture: finished(design, look, None)?,
        editable: design.tint,
        two_tone: texture.two_tone(),
        trimmed: texture.trimmed(),
        cloth,
        light,
        spot: pl_cape::Spot::from_key(&design.emblem).key().to_owned(),
    })
}

fn finished(design: &CapeDesign, look: &CapeLook, custom: Option<&Custom>) -> Option<String> {
    let cape = dressed(
        &design.png,
        &look.color,
        &look.emblem,
        design.tint,
        &design.emblem,
        custom,
    )?;
    Some(STANDARD.encode(cape.to_png()))
}

fn page(cape: CrewCape, look: &CapeLook) -> CrewCapePage {
    let picture = match &cape.cape {
        Some(CapeChoice::Own) => cape.own_png.clone(),
        Some(CapeChoice::Design { custom, .. }) => cape
            .design
            .as_ref()
            .and_then(|design| finished(design, look, custom.as_deref())),
        None => None,
    };
    CrewCapePage {
        cape: cape.cape,
        picture,
        name: cape.design.map(|design| design.name),
        may: cape.may,
        entitled: cape.entitled,
        worn: cape.worn,
        game_name: cape.name,
        custom: cape.custom,
        own: cape.own_png,
        sent: cape
            .own
            .filter(|own| own.state != pl_social::OwnCapeState::Approved),
    }
}

/// What the player is told when a cape or Premium Club is refused.
fn told(error: SocialError) -> CmdError {
    let code = match &error {
        SocialError::InvalidInput("crew capes") => "capes_off",
        other => other.code().map_or("", |code| code.as_str()),
    };
    let (shown, message) = match code {
        "capes_off" => (
            "SOSYAL-PELERIN-KAPALI",
            pick(
                "Ekip pelerinleri şu an kapalı.",
                "Crew capes are off right now.",
            ),
        ),
        "cape_not_entitled" => (
            "SOSYAL-PELERIN-PREMIUM",
            pick(
                "Ekip liderinin ya da bir moderatörün Premium Club üyesi olması gerekir.",
                "The crew's leader or a moderator has to be in Premium Club.",
            ),
        ),
        "cape_fixed" => (
            "SOSYAL-PELERIN-SABIT",
            pick(
                "Bu tasarım özelleştirilemiyor. Başka bir tasarım seçin.",
                "This design cannot be changed. Pick another one.",
            ),
        ),
        "cape_custom_off" => (
            "SOSYAL-PELERIN-OZEL",
            pick(
                "Ekibin kendi tasarımı şu an kapalı.",
                "Crews' own designs are off right now.",
            ),
        ),
        "cape_not_found" | "cape_not_approved" => (
            "SOSYAL-PELERIN-YOK",
            pick(
                "Bu tasarım artık seçilemiyor. Başka bir tasarım seçin.",
                "This design can no longer be chosen. Pick another one.",
            ),
        ),
        "cape_no_name" => (
            "SOSYAL-PELERIN-HESAP",
            pick(
                "Önce oyun hesabınızı bağlayın.",
                "Link your game account first.",
            ),
        ),
        "club_off" => (
            "SOSYAL-KULUP-KAPALI",
            pick(
                "Premium Club şu an satışta değil.",
                "Premium Club is not on sale right now.",
            ),
        ),
        "club_member" => (
            "SOSYAL-KULUP-UYE",
            pick(
                "Premium Club üyesisiniz.",
                "You are in Premium Club already.",
            ),
        ),
        "discord_required" => (
            "SOSYAL-KULUP-DISCORD",
            pick(
                "Önce Discord hesabınızı bağlayın.",
                "Link your Discord account first.",
            ),
        ),
        _ => return error.into(),
    };
    CmdError::new(shown, message, error.to_string())
}

fn unreadable(error: CapeError) -> CmdError {
    let message = match error {
        CapeError::NotPng => pick("Bir PNG görseli seçin.", "Pick a PNG picture."),
        CapeError::TooLarge => pick(
            "Görsel en çok 2 MB olabilir.",
            "The picture can be at most 2 MB.",
        ),
        CapeError::Size => pick(
            "Görsel 10:16 oranında ya da 64x32 pelerin dokusu olmalı.",
            "The picture has to be 10:16, or a 64x32 cape texture.",
        ),
        CapeError::SeeThrough => pick(
            "Görselde saydam yer olmamalı.",
            "The picture cannot have see-through parts.",
        ),
    };
    CmdError::new("SOSYAL-PELERIN-GORSEL", message, error.to_string())
}

/// The crew's cape, as its page shows it.
#[tauri::command]
#[specta::specta]
pub async fn crew_cape(
    state: State<'_, AppState>,
    team: String,
    look: CapeLook,
) -> CmdResult<CrewCapePage> {
    let cape = state.social.crew_cape(&team).await.map_err(told)?;
    Ok(page(cape, &look))
}

/// The catalogue as read last, with its `ETag`: asked again each time the picker opens.
static DESIGNS: Mutex<Option<(Vec<CapeDesign>, Option<String>)>> = Mutex::const_new(None);

/// The designs the crew may pick, in its colours.
#[tauri::command]
#[specta::specta]
pub async fn crew_cape_designs(
    state: State<'_, AppState>,
    look: CapeLook,
) -> CmdResult<Vec<CapeOption>> {
    let Some(client) = state.social.open_client() else {
        return Ok(Vec::new());
    };
    let mut kept = DESIGNS.lock().await;
    let etag = kept.as_ref().and_then(|(_, etag)| etag.clone());
    if let Some(newer) = client.cape_designs(etag.as_deref()).await.map_err(told)? {
        *kept = Some(newer);
    }
    let designs = kept.as_ref().map(|(designs, _)| designs.as_slice());
    Ok(designs
        .unwrap_or_default()
        .iter()
        .filter_map(|design| option(design, &look))
        .collect())
}

/// The most pictures one look at the editor asks for.
const MAX_DRAWN: usize = 32;

/// A design with each of these changes, as the editor shows them; none: a design that is gone.
#[tauri::command]
#[specta::specta]
pub async fn crew_cape_draw(
    design: u32,
    look: CapeLook,
    customs: Vec<Custom>,
) -> CmdResult<Vec<Option<String>>> {
    let kept = DESIGNS.lock().await;
    let known = kept
        .as_ref()
        .and_then(|(designs, _)| designs.iter().find(|known| known.id == design));
    let customs = customs.iter().take(MAX_DRAWN);
    Ok(customs
        .map(|custom| finished(known?, &look, Some(custom)))
        .collect())
}

/// Chooses the crew's cape; none takes it off for everyone.
#[tauri::command]
#[specta::specta]
pub async fn crew_cape_choose(
    state: State<'_, AppState>,
    team: String,
    look: CapeLook,
    cape: Option<CapeChoice>,
) -> CmdResult<CrewCapePage> {
    let answer = state.social.choose_cape(&team, cape).await.map_err(told)?;
    crate::capes::changed(&state.overlay).await;
    Ok(page(answer, &look))
}

/// The player puts the crew's cape on or takes it off.
#[tauri::command]
#[specta::specta]
pub async fn crew_cape_wear(
    state: State<'_, AppState>,
    team: String,
    look: CapeLook,
    on: bool,
) -> CmdResult<CrewCapePage> {
    let answer = state.social.wear_cape(&team, on).await.map_err(told)?;
    crate::capes::changed(&state.overlay).await;
    Ok(page(answer, &look))
}

/// A picture the player picked (base64 of the file), as the cape it makes; nothing is sent.
#[tauri::command]
#[specta::specta]
pub async fn crew_cape_read(file: String) -> CmdResult<String> {
    let bytes = STANDARD
        .decode(file)
        .map_err(|_| unreadable(CapeError::NotPng))?;
    let cape = Cape::from_picture(&bytes).map_err(unreadable)?;
    Ok(STANDARD.encode(cape.to_png()))
}

/// Sends the crew's own design (`crew_cape_read`'s answer) to the staff.
#[tauri::command]
#[specta::specta]
pub async fn crew_cape_send(
    state: State<'_, AppState>,
    team: String,
    look: CapeLook,
    png: String,
) -> CmdResult<CrewCapePage> {
    let answer = state.social.send_own_cape(&team, png).await.map_err(told)?;
    Ok(page(answer, &look))
}

/// Takes back the design sent last, else the approved one.
#[tauri::command]
#[specta::specta]
pub async fn crew_cape_drop(
    state: State<'_, AppState>,
    team: String,
    look: CapeLook,
) -> CmdResult<CrewCapePage> {
    let answer = state.social.drop_own_cape(&team).await.map_err(told)?;
    crate::capes::changed(&state.overlay).await;
    Ok(page(answer, &look))
}

/// Premium Club for this player: a member, its price, whether their account has Discord.
#[tauri::command]
#[specta::specta]
pub async fn premium_club(state: State<'_, AppState>) -> CmdResult<Club> {
    state.social.club().await.map_err(told)
}

/// Whether an address is a card page of ours: nothing else is opened.
fn card_page(url: &str) -> bool {
    tauri::Url::parse(url)
        .is_ok_and(|url| url.scheme() == "https" && url.host_str() == Some("mc.projects.gg"))
}

/// "Premium Club Al": opens the card page on mc.projects.gg in the browser. The badge arrives on its own
/// once the payment is confirmed.
#[tauri::command]
#[specta::specta]
pub async fn premium_club_buy(app: AppHandle, state: State<'_, AppState>) -> CmdResult<()> {
    let lang = match Lang::current() {
        Lang::En => "en",
        Lang::Tr => "tr",
    };
    let order = state.social.club_checkout(lang).await.map_err(told)?;
    if !card_page(&order.url) {
        return Err(CmdError::new(
            "SOSYAL-KULUP-SAYFA",
            pick(
                "Ödeme sayfası şu an açılamadı. Biraz sonra yeniden deneyin.",
                "The payment page did not open. Try again in a while.",
            ),
            "the card page is not mc.projects.gg's",
        ));
    }
    super::social::open_in_browser(&app, &order.url);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_our_card_page_opens() {
        assert!(card_page(
            "https://mc.projects.gg/payment/callback/projects-card?odeme=x"
        ));
        for other in [
            "http://mc.projects.gg/",
            "https://mc.projects.gg.example.com/",
            "https://example.com/?https://mc.projects.gg",
            "file:///C:/x",
            "",
        ] {
            assert!(!card_page(other), "{other}");
        }
    }

    #[test]
    fn a_page_carries_the_finished_cape() {
        let back = [[[128, 128, 128, 255]; 10]; 16];
        let png = STANDARD.encode(Cape::from_back(&back).to_png());
        let look = CapeLook {
            color: "crimson".into(),
            emblem: "wolf".into(),
        };
        let mut cape: CrewCape = serde_json::from_value(serde_json::json!({
            "cape": {"kind": "design", "id": 3},
            "design": {"id": 3, "name": {"tr": "Sancak", "en": "Banner"}, "tint": true,
                       "emblem": "center", "png": png},
            "may": true, "entitled": true, "ownPng": png,
            "own": {"state": "approved", "png": png}
        }))
        .unwrap();
        let shown = page(cape.clone(), &look);
        assert_eq!(shown.name.unwrap().tr, "Sancak");
        let plain = shown.picture.unwrap();
        assert_ne!(plain, png);
        // What the crew changed on it shows too.
        cape.cape = Some(CapeChoice::Design {
            id: 3,
            custom: Some(Box::new(Custom {
                hem: Some("tails".into()),
                ..Custom::default()
            })),
        });
        assert!(
            page(cape.clone(), &look)
                .picture
                .is_some_and(|it| it != plain)
        );
        assert_eq!(shown.sent, None);
        cape.cape = Some(CapeChoice::Own);
        assert_eq!(
            page(cape.clone(), &look).picture.as_deref(),
            Some(png.as_str())
        );
        cape.cape = None;
        assert_eq!(page(cape, &look).picture, None);
    }
}
