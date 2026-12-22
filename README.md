# powerCon

Records electricity meter readings and shows what was used and what it cost, also when a meter is replaced. German and English, for Linux, macOS and Windows.

In development: recording, electricity prices, consumption and cost per reading year work in the window and on the command line, with the data in a local file or on a PostgreSQL, MySQL or MariaDB server. See [ROADMAP.md](ROADMAP.md) for what comes next and [docs/concept.md](docs/concept.md) for what the app will do.

## Build

Needs Rust 1.95, Node.js 22.22.2 or later and on Linux WebKitGTK (`webkit2gtk-4.1`, with development files).

```sh
cargo xtask frontend                       # the window's frontend, embedded by the app
cargo run -p powercon                      # window
cargo run -p powercon-cli -- commands      # command line
```

Data lives in the system's folder for app data; `POWERCON_DATA_DIR` names another one. Settings live in the system's folder for settings; `POWERCON_CONFIG_DIR` names another one.

## Release

1. In `CHANGELOG.md`, rename "Unreleased" to `YY.WW.NN — date`.
2. Set the version in `Cargo.toml` (`26.52.02` is written `26.52.2`) and run `cargo update --workspace`.
3. Commit, push `main` and wait for a green CI run.
4. `git tag <YY.WW.NN>` and `git push origin <YY.WW.NN>`. The workflow builds, signs and publishes the release. If it fails after creating the draft release, delete the draft before running it again.

Set up once in the GitHub repository: an environment `release` that allows only tags `*.*.*`, with the secrets `MINISIGN_SECRET_KEY` (content of the key file) and `MINISIGN_PASSWORD`; immutable releases; a ruleset that protects the tags.

## Develop

`cargo xtask ci` before every commit. `cargo xtask databases` runs the storage tests against PostgreSQL, MySQL and MariaDB and needs Docker. `cargo xtask audit` checks the cargo and npm packages for security advisories; it needs the network and [cargo-deny](https://github.com/EmbarkStudios/cargo-deny). Rules: [CLAUDE.md](CLAUDE.md). Decisions: [docs/decisions.md](docs/decisions.md). Architecture: [docs/architecture.md](docs/architecture.md).
