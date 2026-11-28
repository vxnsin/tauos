<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/wordmark-dark.svg">
    <img src="brand/wordmark-light.svg" alt="TauOS" width="420">
  </picture>
</p>

<p align="center">A light Linux for gaming, written in Rust.</p>

TauOS is based on Arch Linux and Hyprland. The desktop, the apps and the installer are
written from scratch in Rust.

> Early. The ISO installs TauOS, and the installed system boots into Hyprland with a
> terminal. The desktop's own parts do not draw yet.

## Planned

- **Layouts**: tiling, an infinite canvas, or a classic desktop with a taskbar and start menu
- **Games session**: boots straight into Steam, like a console
- **Apps**: settings, files, terminal, media, wallpapers
- **Themes**: seven, or colors from the wallpaper
- **Hardware**: x86-64 first, ARM later. AMD, Intel and NVIDIA. Desktops, laptops, handhelds

## Build

```bash
cargo build --release
cargo test --workspace
```

Try it without installing anything:

```bash
TAU_DATA_DIR=. cargo run -p tau-cli -- theme list
cargo run -p tauos-install -- --plan distro/test/plan.toml --dry-run
```

Packages, the ISO and the VM test are built by `tauos-forge`, see [distro](distro/README.md).
