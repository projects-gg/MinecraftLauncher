//! Whose graphics driver the crash dialog says to update (CRASH-2220): the player gets the card
//! maker's own page instead of only being told to update.

use serde::Serialize;

/// A graphics card's maker: the one whose page has its driver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum GraphicsVendor {
    Nvidia,
    Amd,
    Intel,
}

impl GraphicsVendor {
    /// From a display adapter's id as Windows gives it (`PCI\VEN_10DE&DEV_2504&…`).
    fn of_device(id: &str) -> Option<Self> {
        let id = id.to_ascii_uppercase();
        let (_, rest) = id.split_once("VEN_")?;
        match rest.get(..4)? {
            "10DE" => Some(Self::Nvidia),
            "1002" | "1022" => Some(Self::Amd),
            "8086" => Some(Self::Intel),
            _ => None,
        }
    }

    /// From the crash's own signature, when the driver's file is in it (`native/gpu-nvidia`).
    fn of_signature(sig: &str) -> Option<Self> {
        match sig.strip_prefix("native/gpu-")? {
            "nvidia" => Some(Self::Nvidia),
            "amd" => Some(Self::Amd),
            "intel" => Some(Self::Intel),
            _ => None,
        }
    }
}

/// The driver to update: the one the crash itself names, else the computer's card. A laptop with
/// two plays on the one that is not the processor's.
pub fn graphics_vendor<'a>(
    sig: &str,
    devices: impl IntoIterator<Item = &'a str>,
) -> Option<GraphicsVendor> {
    if let Some(vendor) = GraphicsVendor::of_signature(sig) {
        return Some(vendor);
    }
    let mut vendors: Vec<GraphicsVendor> = devices
        .into_iter()
        .filter_map(GraphicsVendor::of_device)
        .collect();
    vendors.sort_by_key(|vendor| match vendor {
        GraphicsVendor::Nvidia => 0,
        GraphicsVendor::Amd => 1,
        GraphicsVendor::Intel => 2,
    });
    vendors.first().copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_crash_names_the_driver_before_the_computer_does() {
        const INTEL: &str = "PCI\\VEN_8086&DEV_9A49&SUBSYS_00000000&REV_01";
        const NVIDIA: &str = "pci\\ven_10de&dev_2504&subsys_00000000&rev_a1";
        assert_eq!(
            graphics_vendor("native/gpu-intel", [NVIDIA]),
            Some(GraphicsVendor::Intel)
        );
        assert_eq!(
            graphics_vendor("native/system", [INTEL, NVIDIA]),
            Some(GraphicsVendor::Nvidia)
        );
        assert_eq!(graphics_vendor("", [INTEL]), Some(GraphicsVendor::Intel));
        // A remote desktop's or a virtual machine's screen has no such page.
        assert_eq!(
            graphics_vendor("", ["ROOT\\BasicDisplay", "PCI\\VEN_15AD"]),
            None
        );
        assert_eq!(graphics_vendor("exit/1", []), None);
    }
}
