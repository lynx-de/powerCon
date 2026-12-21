//! What the compiler does not check: every crate root denies the panicking lints, and the Tauri crate and
//! its JavaScript API are the same minor version.

use std::path::Path;

const LINTS: &[&str] = &["unwrap_used", "expect_used", "panic", "unimplemented", "todo", "unreachable"];

/// Whether the source starts a line with a `#![deny(…)]` block naming all of [`LINTS`].
fn denies(source: &str) -> bool {
    let source = format!("\n{source}");
    let Some((_, rest)) = source.split_once("\n#![deny(") else { return false };
    let Some((block, _)) = rest.split_once(")]") else { return false };
    let named: Vec<&str> = block.split(',').map(str::trim).collect();
    LINTS.iter().all(|l| named.contains(&format!("clippy::{l}").as_str()))
}

fn major_minor(version: &str) -> Vec<&str> {
    version.split('.').take(2).collect()
}

/// Compares `tauri` in Cargo.lock with `@tauri-apps/api` in package-lock.json.
fn tauri_versions(cargo_lock: &str, npm_lock: &str) -> Result<(), String> {
    let cargo: toml::Table = cargo_lock.parse().map_err(|e| format!("Cargo.lock: {e}"))?;
    let krate = cargo
        .get("package")
        .and_then(|p| p.as_array())
        .into_iter()
        .flatten()
        .find(|p| p.get("name").and_then(|n| n.as_str()) == Some("tauri"))
        .and_then(|p| p.get("version")?.as_str())
        .ok_or("Cargo.lock: no tauri crate")?;
    let npm: serde_json::Value = serde_json::from_str(npm_lock).map_err(|e| format!("package-lock.json: {e}"))?;
    let api = npm
        .get("packages")
        .and_then(|p| p.get("node_modules/@tauri-apps/api")?.get("version")?.as_str())
        .ok_or("package-lock.json: no @tauri-apps/api")?;
    if major_minor(krate) == major_minor(api) {
        Ok(())
    } else {
        Err(format!("the tauri crate is {krate}, @tauri-apps/api is {api}: major and minor must match"))
    }
}

pub fn check(root: &Path) -> Result<(), String> {
    eprintln!("== sources");
    let read = |p: &Path| std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()));
    let mut dirs = vec![root.join("src-tauri"), root.join("xtask")];
    for dir in ["crates", "apps"] {
        let dir = root.join(dir);
        let unreadable = |e: std::io::Error| format!("{}: {e}", dir.display());
        for e in std::fs::read_dir(&dir).map_err(unreadable)? {
            dirs.push(e.map_err(unreadable)?.path());
        }
    }
    let mut problems = Vec::new();
    for file in dirs.iter().flat_map(|d| [d.join("src/lib.rs"), d.join("src/main.rs")]) {
        if file.exists() && !denies(&read(&file)?) {
            problems
                .push(format!("{}: the #![deny(clippy::unwrap_used, …)] block is missing or short", file.display()));
        }
    }
    let versions = tauri_versions(&read(&root.join("Cargo.lock"))?, &read(&root.join("frontend/package-lock.json"))?);
    problems.extend(versions.err());
    if problems.is_empty() { Ok(()) } else { Err(problems.join("\n")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_missing_deny_block() {
        let all = "//! x\n#![deny(\n    clippy::unwrap_used,\n    clippy::expect_used,\n    clippy::panic,\n    \
                   clippy::unimplemented,\n    clippy::todo,\n    clippy::unreachable\n)]\n";
        assert!(denies(all));
        assert!(!denies(&all.replace("clippy::panic,", "")));
        assert!(!denies(&all.replace("#![", "// #![")));
        assert!(!denies("fn main() {}\n"));
    }

    #[test]
    fn finds_a_tauri_version_mismatch() {
        let cargo = "[[package]]\nname = \"tauri\"\nversion = \"2.13.1\"\n";
        let npm = |v: &str| format!(r#"{{"packages": {{"node_modules/@tauri-apps/api": {{"version": "{v}"}}}}}}"#);
        assert!(tauri_versions(cargo, &npm("2.13.0")).is_ok());
        assert!(tauri_versions(cargo, &npm("2.12.0")).is_err());
        assert!(tauri_versions("", &npm("2.13.0")).is_err());
    }
}
