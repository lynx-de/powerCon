//! Every asset file (images, icons, fonts, sounds) must have a row in ATTRIBUTION.md naming
//! its author, source and licence. Generated build output and local-only folders are skipped.

use std::path::Path;

const EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "svg", "ico", "icns", "bmp", "webp", "ttf", "otf", "woff", "woff2", "wav", "mp3",
    "ogg", "flac",
];
// `.cargo-home` is CI's CARGO_HOME (downloaded crate sources), `dist` its build output, `.claude`
// the agent worktrees other agents keep inside the repo (their assets are counted in their own run).
const SKIP: &[&str] = &[".git", "target", "plan", "node_modules", ".cargo-home", "dist", ".claude"];

fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if p.is_dir() {
            if SKIP.contains(&name.as_str()) || name.starts_with("target") {
                continue;
            }
            walk(&p, root, out);
        } else if let Some(ext) = p.extension().and_then(|x| x.to_str())
            && EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str())
            && let Ok(rel) = p.strip_prefix(root)
        {
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
}

pub fn check(root: &Path) -> Result<(), String> {
    eprintln!("== assets");
    let mut files = Vec::new();
    walk(root, root, &mut files);
    let attribution =
        std::fs::read_to_string(root.join("ATTRIBUTION.md")).map_err(|e| format!("ATTRIBUTION.md: {e}"))?;
    let missing: Vec<&String> = files.iter().filter(|f| !attribution.contains(f.as_str())).collect();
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
