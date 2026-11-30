//! An instance's version names (VER-MISS review P3-10): what a launch read before its downloads and
//! what it repaired, put on the instance as it is saved later without touching anything else.

use crate::instance::model::Instance;
use crate::loaders::LoaderKind;

/// An instance's version names: its Minecraft version, its loader and the loader's version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionNames {
    pub minecraft: String,
    pub loader: LoaderKind,
    pub loader_version: Option<String>,
}

impl VersionNames {
    pub fn of(instance: &Instance) -> Self {
        Self {
            minecraft: instance.mc_version.clone(),
            loader: instance.loader.kind,
            loader_version: instance.loader.version.clone(),
        }
    }

    /// These names (repaired from `read`) on `saved`, the instance as it is on disk now: a name
    /// changes only while it is still the one that was read (a switch or a new loader picked
    /// meanwhile stays), and nothing else on the instance changes (a rename, its memory).
    pub fn apply(self, saved: &mut Instance, read: &VersionNames) {
        if saved.mc_version == read.minecraft {
            saved.mc_version = self.minecraft;
        }
        if saved.loader.kind == read.loader
            && saved.loader.kind == self.loader
            && saved.loader.version == read.loader_version
        {
            saved.loader.version = self.loader_version;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instance::model::InstanceLoader;

    fn instance(mc: &str, version: Option<&str>) -> Instance {
        let mut instance = Instance::new("pack", "Pack", mc);
        instance.loader = InstanceLoader {
            kind: LoaderKind::Fabric,
            version: version.map(str::to_owned),
        };
        instance
    }

    #[test]
    fn only_the_names_still_as_read_change() {
        let launch = instance("Fabric 1.21.4", Some("0.16.9-1.21.4"));
        let read = VersionNames::of(&launch);
        let repaired = VersionNames {
            minecraft: "1.21.4".into(),
            loader: LoaderKind::Fabric,
            loader_version: Some("0.16.9".into()),
        };

        // Renamed, its memory changed meanwhile: those stay, the names change.
        let mut saved = launch.clone();
        saved.name = "Hayatta Kalma".into();
        saved.memory.max_mb = 6144;
        repaired.clone().apply(&mut saved, &read);
        assert_eq!(saved.mc_version, "1.21.4");
        assert_eq!(saved.loader.version.as_deref(), Some("0.16.9"));
        assert_eq!(saved.name, "Hayatta Kalma");
        assert_eq!(saved.memory.max_mb, 6144);

        // Switched to another version, another loader version picked meanwhile: theirs stay.
        let mut switched = instance("1.21.5", Some("0.17.3"));
        repaired.clone().apply(&mut switched, &read);
        assert_eq!(switched.mc_version, "1.21.5");
        assert_eq!(switched.loader.version.as_deref(), Some("0.17.3"));

        // Another loader now: its version is not the launch's to change.
        let mut quilt = launch.clone();
        quilt.loader.kind = LoaderKind::Quilt;
        repaired.apply(&mut quilt, &read);
        assert_eq!(quilt.loader.version.as_deref(), Some("0.16.9-1.21.4"));
        assert_eq!(quilt.mc_version, "1.21.4");
    }
}
