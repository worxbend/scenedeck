# Flatpak packaging

SceneDeck builds as a GNOME-runtime Flatpak.

## Prerequisites

```sh
flatpak install flathub org.gnome.Platform//50 org.gnome.Sdk//50
```

No Rust SDK extension is needed. The manifest downloads the Rust release that
`rust-toolchain.toml` pins, checks its sha256 and installs it in the build
directory, so the bundle is built by the same compiler CI tests with.

## 1. Vendor Cargo dependencies

The release workflow vendors Cargo dependencies before invoking
`flatpak-builder`. Use the same approach locally when testing the release
manifest:

```sh
cd ../..
mkdir -p .cargo
cargo vendor --locked vendor > .cargo/config.toml
cd packaging/flatpak
```

Re-run this whenever `Cargo.lock` changes. The generated `.cargo/config.toml`
replaces crates.io with `vendor/` for every Cargo command in the checkout, so
remove both after the Flatpak build (step 2).

The manifest copies the checkout without `target/`, `.git/` and
`site/tools/node_modules/`.

## 2. Build and install

```sh
flatpak-builder --user --install --force-clean build io.scenedeck.app.yml
```

Then remove the vendored crates and their Cargo config:

```sh
cd ../.. && rm -rf vendor .cargo/config.toml
```

## 3. Run

```sh
flatpak run io.scenedeck.app
```

## Notes

- The OBS password uses the host Secret Service
  (`--talk-name=org.freedesktop.secrets`) when that service is running.
  Otherwise a saved password stays in a private file under the app's config
  directory, inside the sandbox.
- `--share=network` is required for the OBS WebSocket connection.
- The runtime version (`50`) should track the GNOME platform used for
  development; bump it together with the libadwaita feature level.
