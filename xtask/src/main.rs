//! `cargo xtask <task>`: the quality gates.
//!
//!   ci       fmt --check, frontend, clippy -D warnings, tests, assets, layers, cli
//!   fmt      cargo fmt --all
//!   assets   every asset file has a row in ATTRIBUTION.md
//!   layers   no crate depends on a higher layer; nothing below the shell uses Tauri or GTK
//!   cli      the command line builds and its smoke commands work
//!   databases the storage tests against PostgreSQL, MySQL and MariaDB in Docker containers; not part of ci
//!   frontend npm ci (when needed), vue-tsc, ESLint, Vitest and the build of frontend/
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]

mod assets;
mod databases;
mod layers;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."))
}

fn cargo() -> Command {
    let mut c = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()));
    c.current_dir(root());
    c
}

fn run(name: &str, args: &[&str]) -> Result<(), String> {
    eprintln!("== {name}");
    let st = cargo().args(args).status().map_err(|e| format!("{name}: {e}"))?;
    if st.success() { Ok(()) } else { Err(format!("{name} failed ({st})")) }
}

fn cli() -> Result<(), String> {
    run("build cli", &["build", "--quiet", "-p", "powercon-cli"])?;
    let target = std::env::var("CARGO_TARGET_DIR").map(PathBuf::from).unwrap_or_else(|_| root().join("target"));
    let exe = target.join("debug").join(if cfg!(windows) { "powercon-cli.exe" } else { "powercon-cli" });
    // Never the user's own data.
    let data = target.join("xtask-cli-data");
    match std::fs::remove_dir_all(&data) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("{}: {e}", data.display())),
        _ => {}
    }
    // (args, exit ok, expected text in stdout or stderr)
    let checks: &[(&[&str], bool, &str)] = &[
        (&["--version"], true, concat!("powercon-cli ", env!("CARGO_PKG_VERSION"))),
        (&["commands"], true, "app.version"),
        (&["run", "app.version"], true, env!("CARGO_PKG_VERSION")),
        (&["bogus"], false, "powercon-cli: "),
        (&["run", "nope"], false, "powercon-cli: unknown command"),
        (&["run", "app.version", "{"], false, "powercon-cli: params are not JSON"),
        // A meter replaced within a reading year: 1800 kWh on the old one, 1200 HT and 650 NT on the new one.
        (&["run", "circuit.create", r#"{"name": "Haushalt"}"#], true, "\"id\": 1"),
        (
            &[
                "run",
                "meter.create",
                r#"{"circuit": 1, "number": "A", "installed": "2024-12-31", "start": {"1.8.0": 1000000}}"#,
            ],
            true,
            "\"id\": 1",
        ),
        (
            &[
                "run",
                "meter.replace",
                r#"{"circuit": 1, "date": "2025-07-01", "end": {"1.8.0": 2800000}, "number": "B", "start": {"1.8.1": 0, "1.8.2": 0}}"#,
            ],
            true,
            "\"id\": 2",
        ),
        (
            &[
                "run",
                "reading.create",
                r#"{"meter": 2, "date": "2025-12-31", "values": {"1.8.1": 1200000, "1.8.2": 650000}}"#,
            ],
            true,
            "\"unusually_high\": null",
        ),
        (&["run", "consumption.years", r#"{"circuit": 1}"#], true, "\"total\": 3650000"),
        // 30 ct until 1 July 2025, then 40 ct HT and 20 ct NT, 10 € a month. The old meter used 1800 kWh in the
        // 182 days before (30 ct), the new one 1200 HT and 650 NT after: 540 + 480 + 130 + 120 € = 1270 €.
        (
            &[
                "run",
                "price.create",
                r#"{"circuit": 1, "from": "2024-12-31", "energy": {"normal": 300000}, "base": 10000000}"#,
            ],
            true,
            "\"id\": 1",
        ),
        (
            &[
                "run",
                "price.create",
                r#"{"circuit": 1, "from": "2025-07-01", "energy": {"ht": 400000, "nt": 200000}, "base": 10000000}"#,
            ],
            true,
            "\"id\": 2",
        ),
        (&["run", "consumption.years", r#"{"circuit": 1}"#], true, "\"total\": 1270000000"),
        (&["run", "consumption.all"], true, "\"total\": 1270000000"),
        (&["run", "circuit.delete", r#"{"circuit": 1}"#], false, "2 meter(s) and 1 reading(s)"),
    ];
    for (args, ok, expect) in checks {
        eprintln!("== cli {}", args.join(" "));
        let out = Command::new(&exe)
            .args(*args)
            .env("POWERCON_DATA_DIR", &data)
            .env("POWERCON_CONFIG_DIR", &data)
            .output()
            .map_err(|e| format!("{}: {e}", exe.display()))?;
        let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        if out.status.success() != *ok || !text.contains(expect) {
            return Err(format!(
                "powercon-cli {}: exit {}, output {text:?}, expected {expect:?}",
                args.join(" "),
                out.status
            ));
        }
    }
    Ok(())
}

/// The window's frontend: dependencies, type check, lint, tests, and the build the shell embeds.
fn frontend() -> Result<(), String> {
    let dir = root().join("frontend");
    let npm = if cfg!(windows) { "npm.cmd" } else { "npm" };
    let step = |name: &str, args: &[&str]| -> Result<(), String> {
        eprintln!("== frontend {name}");
        let st =
            Command::new(npm).args(args).current_dir(&dir).status().map_err(|e| format!("frontend {name}: {e}"))?;
        if st.success() { Ok(()) } else { Err(format!("frontend {name} failed ({st})")) }
    };
    // Install again when the lock file is newer than npm's own copy in node_modules.
    let mtime = |p: std::path::PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    let stale = match (mtime(dir.join("package-lock.json")), mtime(dir.join("node_modules/.package-lock.json"))) {
        (Some(lock), Some(installed)) => lock > installed,
        _ => true,
    };
    if stale {
        step("install", &["ci", "--no-audit", "--no-fund"])?;
    }
    step("type-check", &["run", "--silent", "type-check"])?;
    step("lint", &["run", "--silent", "lint"])?;
    step("test", &["run", "--silent", "test"])?;
    step("build", &["run", "--silent", "build"])
}

fn ci() -> Result<(), String> {
    run("fmt", &["fmt", "--all", "--", "--check"])?;
    // The shell embeds frontend/dist, so it is built before clippy and the tests.
    frontend()?;
    run("clippy", &["clippy", "--workspace", "--all-targets", "--quiet", "--", "-D", "warnings"])?;
    run("test", &["test", "--workspace", "--quiet"])?;
    assets::check(&root())?;
    layers::check(&root())?;
    cli()?;
    eprintln!("== ci ok");
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = match args.first().map(String::as_str).unwrap_or_default() {
        "ci" => ci(),
        "fmt" => run("fmt", &["fmt", "--all"]),
        "assets" => assets::check(&root()),
        "layers" => layers::check(&root()),
        "cli" => cli(),
        "databases" => databases::check(&root()),
        "frontend" => frontend(),
        _ => Err("usage: cargo xtask ci|fmt|assets|layers|cli|databases|frontend".into()),
    };
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("xtask: {e}");
            ExitCode::FAILURE
        }
    }
}
