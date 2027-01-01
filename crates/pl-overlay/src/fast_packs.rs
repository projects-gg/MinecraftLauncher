//! Where "Hızlı Kaynak Paketi Yükleme" works (PACK-ALL): in every install that gets the overlay mod,
//! for every server, and in the official pack's installs through its fast-pack item too.

use serde::Serialize;

/// What the switch does for one install, for the line under it in Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum FastPacksWork {
    /// It works, or nothing says it does not.
    Works,
    /// The install is not Fabric.
    NotFabric,
    /// Fabric on a Minecraft version nothing of it is made for.
    NoVersion,
    /// The player switched off everything the overlay mod does, so it is not in the game.
    ModOff,
}

/// `quick_pack`: the install follows the official pack, which lists its fast-pack item for the
/// install's Minecraft version (or that could not be read, so no line claims what is not known).
/// `fabric`: its loader; `jar`: the overlay mod is made for its Minecraft version; `wanted`: a
/// switch of the player's asks for the mod.
pub fn fast_packs_work(quick_pack: bool, fabric: bool, jar: bool, wanted: bool) -> FastPacksWork {
    if quick_pack {
        FastPacksWork::Works
    } else if !fabric {
        FastPacksWork::NotFabric
    } else if !jar {
        FastPacksWork::NoVersion
    } else if !wanted {
        FastPacksWork::ModOff
    } else {
        FastPacksWork::Works
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_packs_work_in_every_install_with_the_overlay_mod() {
        // The player's own Fabric install, on a version the mod is made for.
        assert_eq!(
            fast_packs_work(false, true, true, true),
            FastPacksWork::Works
        );
        // The official pack's item needs no overlay mod.
        assert_eq!(
            fast_packs_work(true, true, false, false),
            FastPacksWork::Works
        );
    }

    #[test]
    fn what_is_missing_first_is_what_is_said() {
        assert_eq!(
            fast_packs_work(false, false, false, false),
            FastPacksWork::NotFabric
        );
        assert_eq!(
            fast_packs_work(false, true, false, false),
            FastPacksWork::NoVersion
        );
        assert_eq!(
            fast_packs_work(false, true, true, false),
            FastPacksWork::ModOff
        );
    }
}
