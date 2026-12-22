//! Layering: a crate may depend only on crates of its own or a lower layer, and nothing below
//! the shell may depend on a GUI toolkit. Read from each crate's Cargo.toml `[dependencies]`.

use std::path::Path;

/// (package name, layer)
const LAYERS: &[(&str, u8)] = &[
    ("powercon-model", 0),
    ("powercon-store", 1),
    ("powercon-update", 1),
    ("powercon-engine", 2),
    ("powercon-shell", 3),
    ("powercon", 4),
    ("powercon-cli", 4),
];

/// The shell's layer; nothing below it may use a GUI crate.
const UI_LAYER: u8 = 3;

const GUI: &[&str] = &[
    "tauri",
    "tauri-build",
    "tauri-utils",
    "tauri-runtime",
    "tauri-codegen",
    "tauri-macros",
    "wry",
    "tao",
    "webkit2gtk",
    "webview2-com",
    "gtk",
    "gdk",
    "gio",
];

fn layer(name: &str) -> Option<u8> {
    LAYERS.iter().find(|(n, _)| *n == name).map(|(_, l)| *l)
}

/// Dependency names (and `package` renames) of the dependency and build-dependency tables, plain and
/// target-specific. Dev dependencies are exempt: tests may use anything.
fn deps(toml: &str) -> Result<Vec<String>, String> {
    let doc: toml::Table = toml.parse().map_err(|e| format!("{e}"))?;
    let mut tables = Vec::new();
    for kind in ["dependencies", "build-dependencies"] {
        tables.extend(doc.get(kind).and_then(|v| v.as_table()));
        for t in doc.get("target").and_then(|v| v.as_table()).into_iter().flat_map(|t| t.values()) {
            tables.extend(t.get(kind).and_then(|v| v.as_table()));
        }
    }
    let mut out = Vec::new();
    for (name, v) in tables.into_iter().flatten() {
        out.push(name.clone());
        out.extend(v.get("package").and_then(|p| p.as_str()).map(String::from));
    }
    Ok(out)
}

/// Renames declared in the root `[workspace.dependencies]`: (key, real package name).
fn workspace_renames(root_toml: &str) -> Result<Vec<(String, String)>, String> {
    let doc: toml::Table = root_toml.parse().map_err(|e| format!("{e}"))?;
    let deps = doc.get("workspace").and_then(|w| w.get("dependencies")).and_then(|d| d.as_table());
    Ok(deps
        .into_iter()
        .flatten()
        .filter_map(|(k, v)| Some((k.clone(), v.get("package")?.as_str()?.to_string())))
        .collect())
}

fn package_name(toml: &str) -> Option<String> {
    let doc: toml::Table = toml.parse().ok()?;
    Some(doc.get("package")?.get("name")?.as_str()?.to_string())
}

pub fn check(root: &Path) -> Result<(), String> {
    eprintln!("== layers");
    let mut problems = Vec::new();
    let mut seen = 0;
    let mut seen_names: Vec<String> = Vec::new();
    let renames = match std::fs::read_to_string(root.join("Cargo.toml"))
        .map_err(|e| e.to_string())
        .and_then(|t| workspace_renames(&t))
    {
        Ok(r) => r,
        Err(e) => return Err(format!("root Cargo.toml: {e}")),
    };
    // Crates below crates/ and apps/, and the Tauri shell in src-tauri/.
    let mut dirs: Vec<std::path::PathBuf> = vec![root.join("src-tauri")];
    for dir in ["crates", "apps"] {
        let Ok(rd) = std::fs::read_dir(root.join(dir)) else { continue };
        dirs.extend(rd.flatten().map(|e| e.path()));
    }
    for path in dirs {
        let manifest = path.join("Cargo.toml");
        if !manifest.exists() {
            continue;
        }
        let toml = match std::fs::read_to_string(&manifest) {
            Ok(t) => t,
            Err(e) => {
                problems.push(format!("{}: {e}", manifest.display()));
                continue;
            }
        };
        let Some(name) = package_name(&toml) else {
            problems.push(format!("{}: no package name (or Cargo.toml does not parse)", manifest.display()));
            continue;
        };
        let Some(own) = layer(&name) else {
            problems.push(format!("{name} has no layer in xtask/src/layers.rs"));
            continue;
        };
        seen += 1;
        seen_names.push(name.clone());
        let mut all = match deps(&toml) {
            Ok(d) => d,
            Err(e) => {
                problems.push(format!("{name}: Cargo.toml does not parse: {e}"));
                continue;
            }
        };
        // `x.workspace = true` inherits a rename from the root: count the real package too.
        let inherited: Vec<String> =
            all.iter().filter_map(|d| renames.iter().find(|(k, _)| k == d).map(|(_, p)| p.clone())).collect();
        all.extend(inherited);
        for d in all {
            if let Some(l) = layer(&d)
                && l > own
            {
                problems.push(format!("{name} (L{own}) depends on {d} (L{l})"));
            }
            if own < UI_LAYER && (GUI.contains(&d.as_str()) || d.starts_with("tauri-plugin")) {
                problems.push(format!("{name} (L{own}) depends on GUI crate {d}"));
            }
        }
    }
    for (n, _) in LAYERS {
        if !seen_names.iter().any(|s| s == n) {
            problems.push(format!("{n} is in LAYERS but no such crate was found"));
        }
    }
    if problems.is_empty() {
        eprintln!("   {seen} crates layered correctly");
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted(mut v: Vec<String>) -> Vec<String> {
        v.sort();
        v
    }

    #[test]
    fn parses_dependency_tables() {
        let t = "[package]\nname = \"x\"\n[dependencies]\na = 1\nb = { workspace = true }\n[dev-dependencies]\nc = 1\n[target.'cfg(unix)'.dependencies]\nd = 1\n[build-dependencies]\ne = 1\n";
        assert_eq!(sorted(deps(t).unwrap()), vec!["a", "b", "d", "e"]);
        assert_eq!(deps("[dependencies]\negui.workspace = true\n").unwrap(), vec!["egui"]);
        let t2 = "[dependencies.egui]\nversion = \"1\"\n[target.'cfg(unix)'.dependencies.winit]\nversion = \"1\"\n[dev-dependencies.z]\nversion = \"1\"\n";
        assert_eq!(sorted(deps(t2).unwrap()), vec!["egui", "winit"]);
        let t3 = "[dependencies]\nx = { package = \"egui\", version = \"1\" }\ny.package = \"winit\"\n[dependencies.z]\npackage = \"rfd\" # note\n";
        assert_eq!(sorted(deps(t3).unwrap()), vec!["egui", "rfd", "winit", "x", "y", "z"]);
        let t5 = "[dependencies]\nx = {\n    package = \"egui\", # a # b\n    version = \"1\"\n}\n";
        assert_eq!(sorted(deps(t5).unwrap()), vec!["egui", "x"]);
        let t6 = "[dependencies] # c\nx = { version = \"#1\" }\n";
        assert_eq!(deps(t6).unwrap(), vec!["x"]);
        assert!(deps("[dependencies\n").is_err());
        let ws = "[workspace.dependencies]\nx = { package = \"egui\" }\ny = \"1\"\nz = {\n package = \"winit\" }\n[other]\nq = { package = \"rfd\" }\n";
        assert_eq!(workspace_renames(ws).unwrap(), vec![("x".into(), "egui".into()), ("z".into(), "winit".into())]);
        assert_eq!(package_name(t).as_deref(), Some("x"));
    }

    #[test]
    fn reports_violations() {
        let root = crate::fixture(
            "layers",
            &[
                ("Cargo.toml", "[workspace]\n"),
                (
                    "crates/model/Cargo.toml",
                    "[package]\nname = \"powercon-model\"\n[dependencies]\npowercon-store = \"1\"\ngdk = \"1\"\n",
                ),
            ],
        );
        let e = check(&root).unwrap_err();
        assert!(e.contains("powercon-model (L0) depends on powercon-store (L1)"), "{e}");
        assert!(e.contains("powercon-model (L0) depends on GUI crate gdk"), "{e}");
        std::fs::remove_dir_all(root).unwrap();
    }
}
