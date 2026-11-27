use std::path::Path;

use serde::Deserialize;

/// What the workspace builds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Workspace {
    pub version: String,
    /// The name of every program, sorted.
    pub bins: Vec<String>,
}

#[derive(Deserialize)]
struct Root {
    workspace: RootWorkspace,
}

#[derive(Deserialize)]
struct RootWorkspace {
    members: Vec<String>,
    package: RootPackage,
}

#[derive(Deserialize)]
struct RootPackage {
    version: String,
}

#[derive(Deserialize)]
struct Member {
    package: MemberPackage,
    #[serde(default)]
    bin: Vec<Bin>,
}

#[derive(Deserialize)]
struct MemberPackage {
    name: String,
}

#[derive(Deserialize)]
struct Bin {
    name: String,
}

/// Reads the manifests directly: the same answer as `cargo metadata`, without running cargo.
pub fn read(repo: &Path) -> Result<Workspace, String> {
    let parse = |path: &Path| -> Result<String, String> {
        std::fs::read_to_string(path).map_err(|err| format!("{}: {err}", path.display()))
    };
    let root_path = repo.join("Cargo.toml");
    let root: Root = toml::from_str(&parse(&root_path)?)
        .map_err(|err| format!("{}: {}", root_path.display(), err.message()))?;

    // members are folders, or `folder/*` for every folder in one
    let mut folders = Vec::new();
    for member in &root.workspace.members {
        match member.strip_suffix("/*") {
            Some(parent) => {
                let entries =
                    std::fs::read_dir(repo.join(parent)).map_err(|err| format!("{parent}: {err}"))?;
                folders.extend(
                    entries
                        .flatten()
                        .map(|entry| entry.path())
                        .filter(|path| path.join("Cargo.toml").is_file()),
                );
            }
            None => folders.push(repo.join(member)),
        }
    }

    let mut bins = Vec::new();
    for folder in folders {
        let path = folder.join("Cargo.toml");
        let member: Member =
            toml::from_str(&parse(&path)?).map_err(|err| format!("{}: {}", path.display(), err.message()))?;
        if !member.bin.is_empty() {
            bins.extend(member.bin.into_iter().map(|bin| bin.name));
        } else if folder.join("src/main.rs").is_file() {
            bins.push(member.package.name);
        }
    }
    bins.sort();
    Ok(Workspace {
        version: root.workspace.package.version,
        bins,
    })
}
