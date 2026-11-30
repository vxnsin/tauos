use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

/// `distro/packages.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub maintainer: String,
    pub url: String,
    pub license: String,
    /// Programs that are built but not shipped.
    #[serde(default)]
    pub skip: Vec<String>,
    pub package: BTreeMap<String, Package>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    pub description: String,
    pub bins: Vec<String>,
    /// Folders of the repo that go to /usr/share/tau.
    #[serde(default)]
    pub share: Vec<String>,
    /// systemd units, as paths in the repo, that go to /usr/lib/systemd/system.
    #[serde(default)]
    pub units: Vec<String>,
    #[serde(default)]
    pub depends: Vec<String>,
}

impl Manifest {
    pub fn parse(text: &str) -> Result<Manifest, String> {
        toml::from_str(text).map_err(|err| err.message().to_string())
    }

    pub fn load(path: &Path) -> Result<Manifest, String> {
        let text = std::fs::read_to_string(path).map_err(|err| format!("{}: {err}", path.display()))?;
        Manifest::parse(&text).map_err(|err| format!("{}: {err}", path.display()))
    }
}
