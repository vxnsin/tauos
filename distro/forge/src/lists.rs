use std::path::Path;

/// The package names in a list file. `#` starts a comment, empty lines are skipped.
pub fn parse_list(text: &str) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let name = line.split('#').next().unwrap_or_default().trim();
        if name.is_empty() {
            continue;
        }
        // what pacman allows in a package name
        let ok = name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "@._+-".contains(c))
            && !name.starts_with(['-', '.']);
        if !ok {
            return Err(format!("line {}: \"{name}\" is not a package name", i + 1));
        }
        names.push(name.to_string());
    }
    Ok(names)
}

/// The packages in a list file, each allowed once.
pub fn package_list(path: &Path) -> Result<Vec<String>, String> {
    let text = std::fs::read_to_string(path).map_err(|_| format!("no package list {}", path.display()))?;
    let names = parse_list(&text).map_err(|err| format!("{}: {err}", path.display()))?;
    let mut all = Vec::new();
    for package in names {
        if all.contains(&package) {
            return Err(format!("{}: {package} is listed twice", path.display()));
        }
        all.push(package);
    }
    Ok(all)
}
