use crate::{Manifest, Workspace};

/// The PKGBUILD for the whole workspace: built once, split into the manifest's packages.
/// Follows Arch's Rust package guidelines.
pub fn pkgbuild(workspace: &Workspace, manifest: &Manifest) -> String {
    let names: Vec<&str> = manifest.package.keys().map(String::as_str).collect();
    let mut out = format!(
        r#"# Maintainer: {maintainer}
# Written by tauos-forge from distro/packages.toml. Edit that file, not this one.

pkgbase=tau
pkgname=({names})
pkgver={version}
pkgrel=1
arch=(x86_64 aarch64)
url="{url}"
license=({license})
makedepends=(cargo libxkbcommon wayland)
# the release profile strips, there is nothing left for a debug package
options=(!debug)
source=("$pkgbase-$pkgver.tar.gz::$url/archive/v$pkgver.tar.gz")
sha256sums=(SKIP)

prepare() {{
  cd "tauos-$pkgver"
  export RUSTUP_TOOLCHAIN=stable
  cargo fetch --locked --target "$(rustc -vV | sed -n 's/host: //p')"
}}

build() {{
  cd "tauos-$pkgver"
  export RUSTUP_TOOLCHAIN=stable CARGO_TARGET_DIR=target
  cargo build --frozen --release --workspace
}}

check() {{
  cd "tauos-$pkgver"
  export RUSTUP_TOOLCHAIN=stable CARGO_TARGET_DIR=target
  cargo test --frozen --workspace
}}
"#,
        maintainer = manifest.maintainer,
        names = names.join(" "),
        version = workspace.version,
        url = manifest.url,
        license = manifest.license,
    );

    for (name, package) in &manifest.package {
        out.push_str(&format!(
            "\npackage_{name}() {{\n  pkgdesc=\"{}\"\n",
            package.description
        ));
        if !package.depends.is_empty() {
            out.push_str(&format!("  depends=({})\n", package.depends.join(" ")));
        }
        out.push_str("  cd \"tauos-$pkgver\"\n");
        let bins: Vec<String> = package
            .bins
            .iter()
            .map(|bin| format!("target/release/{bin}"))
            .collect();
        out.push_str(&format!(
            "  install -Dm0755 -t \"$pkgdir/usr/bin/\" {}\n",
            bins.join(" ")
        ));
        if !package.share.is_empty() {
            out.push_str("  install -d \"$pkgdir/usr/share/tau\"\n");
            // with --parents a folder like app-themes/spotify keeps its place
            out.push_str(&format!(
                "  cp -r --parents {} \"$pkgdir/usr/share/tau/\"\n",
                package.share.join(" ")
            ));
        }
        if !package.units.is_empty() {
            out.push_str(&format!(
                "  install -Dm0644 -t \"$pkgdir/usr/lib/systemd/system/\" {}\n",
                package.units.join(" ")
            ));
        }
        out.push_str("}\n");
    }
    out
}
