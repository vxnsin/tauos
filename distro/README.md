# distro

| | |
|---|---|
| packages.toml | how the workspace is split into packages |
| packages/ | the PKGBUILDs. `tau/PKGBUILD` is written by forge |
| profile/ | the archiso profile of the installer ISO |
| test/plan.toml | what the VM test installs |
| forge/ | `tauos-forge`: packages, repository, ISO, VM test |

On any machine:

```bash
cargo run -p tauos-forge -- check
cargo run -p tauos-forge -- pkgbuild
```

On Arch, with `rust`, `archiso`, `python-fonttools`, `ttf-material-symbols-variable`, `libxkbcommon`, `wayland`, and `qemu-base`, `edk2-ovmf`, `mtools` for the last three:

```bash
tauos-forge repo                 # every package into distro/out/repo, not as root
sudo tauos-forge profile
sudo tauos-forge iso             # distro/out/iso/tauos-*.iso
tauos-forge vm install distro/out/iso/tauos-*.iso --plan distro/test/plan.toml
tauos-forge vm boot --user tester --password tester --terminal kitty
tauos-forge vm window distro/out/iso/tauos-*.iso   # installs through the window, pictures in distro/out/vm
```
