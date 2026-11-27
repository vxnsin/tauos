# distro

| | |
|---|---|
| packages.toml | how the workspace is split into packages |
| packages/ | the PKGBUILDs. `tau/PKGBUILD` is written by forge |
| profile/packages.x86_64 | what is on the ISO |
| forge/ | `tauos-forge`: writes the PKGBUILD and checks that nothing is left out |

```bash
cargo run -p tauos-forge -- check
cargo run -p tauos-forge -- pkgbuild
```
