<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/wordmark-dark.svg">
    <img src="brand/wordmark-light.svg" alt="TauOS" width="420">
  </picture>
</p>

<p align="center">A light Linux for gaming, written in Rust.</p>

TauOS is based on Arch Linux and Hyprland. The desktop, the apps and the installer are
written from scratch in Rust.

> Early. The parts without a window work and are tested: themes, settings, the `tau`
> command, the daemon, the installer's dry run. Nothing draws yet.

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
cargo run -p tauos-install -- --plan answers.toml --dry-run
```
