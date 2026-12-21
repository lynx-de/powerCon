//! Every asset file (images, icons, fonts, sounds) must have a row in ATTRIBUTION.md naming
//! its author, source and licence. Generated build output and local-only folders are skipped.

use std::path::Path;

const EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "svg", "ico", "icns", "bmp", "webp", "ttf", "otf", "woff", "woff2", "wav", "mp3",
    "ogg", "flac",
];
// Skipped at any depth: `.cargo-home` is CI's CARGO_HOME (downloaded crate sources), `.claude` the agent
// worktrees other agents keep inside the repo (their assets are counted in their own run).
const SKIP: &[&str] = &[".git", "node_modules", ".cargo-home", ".claude"];

/// Build output and local-only folders, skipped only where they belong: the root (also `target*`) and the
/// frontend's build.
fn skip(rel: &str, name: &str) -> bool {
    SKIP.contains(&name) || matches!(rel, "plan" | "dist" | "frontend/dist") || rel.starts_with("target") && rel == name
}

fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) -> Result<(), String> {
    let unreadable = |e: std::io::Error| format!("{}: {e}", dir.display());
    for e in std::fs::read_dir(dir).map_err(unreadable)? {
        let e = e.map_err(unreadable)?;
        let p = e.path();
        let rel = p.strip_prefix(root).unwrap_or(&p).to_string_lossy().replace('\\', "/");
        if p.is_dir() {
            if !skip(&rel, &e.file_name().to_string_lossy()) {
                walk(&p, root, out)?;
            }
        } else if let Some(ext) = p.extension().and_then(|x| x.to_str())
            && EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str())
        {
            out.push(rel);
        }
    }
    Ok(())
}

pub fn check(root: &Path) -> Result<(), String> {
    eprintln!("== assets");
    let mut files = Vec::new();
    walk(root, root, &mut files)?;
    let attribution =
        std::fs::read_to_string(root.join("ATTRIBUTION.md")).map_err(|e| format!("ATTRIBUTION.md: {e}"))?;
    // A row names its file in the first cell; a path anywhere else does not count.
    let rows: Vec<&str> = attribution
        .lines()
        .filter_map(|l| l.trim().strip_prefix('|')?.split('|').next())
        .map(|cell| cell.trim().trim_matches('`'))
        .collect();
    let missing: Vec<&String> = files.iter().filter(|f| !rows.contains(&f.as_str())).collect();
    if missing.is_empty() {
        eprintln!("   {} asset files, all attributed", files.len());
        Ok(())
    } else {
        Err(format!(
            "asset files without a row in ATTRIBUTION.md:\n  {}",
            missing.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n  ")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_assets_without_a_row() {
        let root = crate::fixture(
            "assets",
            &[
                ("ATTRIBUTION.md", "See prose.png.\n| File | Source |\n|---|---|\n| `ok.png` | cell.png |\n"),
                ("ok.png", ""),
                ("prose.png", ""),
                ("cell.png", ""),
                ("x/dist/a.png", ""),
                ("x/plan/b.png", ""),
                ("x/target-y/c.png", ""),
                ("dist/d.png", ""),
                ("plan/e.png", ""),
                ("target-y/f.png", ""),
                ("frontend/dist/g.png", ""),
            ],
        );
        let e = check(&root).unwrap_err();
        let mut missing: Vec<&str> = e.lines().skip(1).map(str::trim).collect();
        missing.sort_unstable();
        assert_eq!(missing, ["cell.png", "prose.png", "x/dist/a.png", "x/plan/b.png", "x/target-y/c.png"]);
        assert!(walk(&root.join("nope"), &root, &mut Vec::new()).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}
