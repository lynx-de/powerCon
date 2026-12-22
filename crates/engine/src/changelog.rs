//! The change list (`CHANGELOG.md`), compiled in: the window shows it as release notes.

use serde::Serialize;

pub const TEXT: &str = include_str!("../../../CHANGELOG.md");

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Version {
    pub version: String,
    pub date: String,
    /// The one this program is.
    pub running: bool,
    pub sections: Vec<Section>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Section {
    /// `New`, `Improved`, `Changed`, `Fixed`, `Removed`.
    pub title: String,
    pub items: Vec<String>,
}

/// Two ways of writing one version: `26.44.01` (the tag and CHANGELOG heading, scheme `YY.WW.NN`)
/// and `26.44.1` (what Cargo calls the build); also `v0.1.80` and `0.1.80`.
pub fn same_version(a: &str, b: &str) -> bool {
    let parts = |v: &str| -> Vec<String> {
        v.trim()
            .trim_start_matches('v')
            .split('.')
            .map(|p| {
                let t = p.trim_start_matches('0');
                if t.is_empty() && !p.is_empty() { "0".to_string() } else { t.to_string() }
            })
            .collect()
    };
    parts(a) == parts(b)
}

/// `## 26.52.01 — 2026-12-21` starts a version, `### New` a section, `- …` an item (indented lines
/// continue it). Anything else is ignored, also a `## ` heading that is no version (`Unreleased`) and
/// what is below it.
pub fn parse(text: &str) -> Vec<Version> {
    let mut out: Vec<Version> = Vec::new();
    let mut skipping = false;
    for line in text.lines() {
        if let Some(h) = line.strip_prefix("## ") {
            let (version, date) = match h.split_once('—').or_else(|| h.split_once(" - ")) {
                Some((v, d)) => (v.trim().to_string(), d.trim().to_string()),
                None => (h.trim().to_string(), String::new()),
            };
            skipping = !version.starts_with(|c: char| c.is_ascii_digit());
            if !skipping {
                let running = same_version(&version, env!("CARGO_PKG_VERSION"));
                out.push(Version { version, date, running, sections: Vec::new() });
            }
        } else if skipping {
            continue;
        } else if let Some(t) = line.strip_prefix("### ") {
            if let Some(v) = out.last_mut() {
                v.sections.push(Section { title: t.trim().to_string(), items: Vec::new() });
            }
        } else if let Some(item) = line.strip_prefix("- ") {
            if let Some(s) = out.last_mut().and_then(|v| v.sections.last_mut()) {
                s.items.push(item.trim().to_string());
            }
        } else if line.starts_with("  ")
            && !line.trim().is_empty()
            && let Some(last) = out.last_mut().and_then(|v| v.sections.last_mut()).and_then(|s| s.items.last_mut())
        {
            last.push(' ');
            last.push_str(line.trim());
        }
    }
    out
}

/// Every version, newest first.
pub fn versions() -> Vec<Version> {
    parse(TEXT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_versions_sections_and_wrapped_items() {
        let v = parse(
            "# Changes\n\nintro\n\n## 1.2.0 — 2026-01-02\n\n### New\n- one\n  continued\n- two\n\n### Fixed\n- three\n\n## 1.1.0\n- stray\n\n## Unreleased\n\n### New\n- not yet\n",
        );
        assert_eq!(v.len(), 2);
        assert_eq!((v[0].version.as_str(), v[0].date.as_str()), ("1.2.0", "2026-01-02"));
        assert_eq!(v[0].sections[0].items, vec!["one continued", "two"]);
        assert_eq!(v[0].sections[1].title, "Fixed");
        assert!(v[1].sections.is_empty());
    }

    #[test]
    fn versions_written_two_ways() {
        assert!(same_version("26.44.01", "26.44.1"));
        assert!(same_version("v0.1.80", "0.1.80"));
        assert!(same_version("26.40.10", "26.40.10"));
        assert!(!same_version("26.44.01", "26.44.10"));
        assert!(!same_version("26.44.1", "26.44"));
    }

    #[test]
    fn the_running_version_has_an_entry() {
        let v = versions();
        assert!(
            v.iter().any(|x| x.running && !x.sections.is_empty()),
            "CHANGELOG.md needs a section for {}",
            env!("CARGO_PKG_VERSION")
        );
    }
}
