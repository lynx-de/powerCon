//! What the system decides about the window's look: the interface font family, the
//! accent colour and light/dark. Anything that cannot be read is null; the window then offers the
//! design's values as settings.

use serde_json::{Value, json};

/// `#rrggbb` from RGB parts 0..=1; out of range means "no accent" (portal spec).
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn hex(r: f64, g: f64, b: f64) -> Option<String> {
    let part = |v: f64| (0.0..=1.0).contains(&v).then(|| (v * 255.0).round() as u8);
    Some(format!("#{:02x}{:02x}{:02x}", part(r)?, part(g)?, part(b)?))
}

/// `dark`: Tauri's reading of the window theme (used on Windows and macOS).
pub fn read(dark: Option<bool>) -> Value {
    #[cfg(target_os = "windows")]
    {
        use windows::UI::ViewManagement::{UIColorType, UISettings};
        let accent = UISettings::new()
            .and_then(|s| s.GetColorValue(UIColorType::Accent))
            .ok()
            .and_then(|c| hex(f64::from(c.R) / 255.0, f64::from(c.G) / 255.0, f64::from(c.B) / 255.0));
        json!({"font": "system-ui", "accent": accent, "dark": dark, "css_accent": false})
    }
    #[cfg(target_os = "macos")]
    {
        // WKWebView's CSS AccentColor is the system's accent; the window reads it there.
        json!({"font": "system-ui", "accent": null, "dark": dark, "css_accent": true})
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = dark; // GTK's theme is not the desktop's choice on KDE; the portal is.
        let font = font();
        let accent = portal("accent-color").and_then(|v| v.get::<(f64, f64, f64)>()).and_then(|(r, g, b)| hex(r, g, b));
        let dark = portal("color-scheme").and_then(|v| v.get::<u32>()).and_then(|s| match s {
            1 => Some(true),
            2 => Some(false),
            _ => None,
        });
        json!({"font": font, "accent": accent, "dark": dark, "css_accent": false})
    }
}

/// One key of `org.freedesktop.appearance` through the XDG desktop portal (two seconds at most).
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn portal(key: &str) -> Option<gio::glib::Variant> {
    use gio::glib::prelude::ToVariant;
    let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()?;
    // Portals before version 2 know only `Read`.
    let reply = ["ReadOne", "Read"].into_iter().find_map(|method| {
        bus.call_sync(
            Some("org.freedesktop.portal.Desktop"),
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.portal.Settings",
            method,
            Some(&("org.freedesktop.appearance", key).to_variant()),
            None,
            gio::DBusCallFlags::NONE,
            2000,
            gio::Cancellable::NONE,
        )
        .ok()
    })?;
    // (v) whose v holds the value; some portals wrap it once more.
    // as_variant() on a non-variant trips a GLib-CRITICAL, so test the type first.
    let mut v = reply.try_child_value(0)?;
    while v.is_type(gio::glib::VariantTy::VARIANT) {
        v = v.as_variant()?;
    }
    Some(v)
}

/// Longest family name taken from the desktop.
#[cfg(any(test, not(any(target_os = "windows", target_os = "macos"))))]
const MAX_NAME: usize = 200;

/// The interface font of KDE or GNOME.
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn font() -> Option<String> {
    use std::io::Read;
    let kde = || {
        let dir = std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))?;
        let mut text = String::new();
        std::fs::File::open(dir.join("kdeglobals")).ok()?.take(1 << 20).read_to_string(&mut text).ok()?;
        parse_kde(&text)
    };
    let gnome = || {
        use std::process::{Command, Stdio};
        // shortcut: not looked up in PATH, so a system with it elsewhere (NixOS) gets no GNOME font; add its path here.
        let mut child = Command::new("/usr/bin/gsettings")
            .args(["get", "org.gnome.desktop.interface", "font-name"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        // A hanging dconf must not hold the window: two seconds at most.
        let start = std::time::Instant::now();
        while child.try_wait().ok()?.is_none() {
            if start.elapsed() > std::time::Duration::from_secs(2) {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let mut out = String::new();
        child.stdout.take()?.take(4096).read_to_string(&mut out).ok()?;
        parse_gnome(&out)
    };
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    if desktop.contains("KDE") { kde().or_else(gnome) } else { gnome().or_else(kde) }
}

/// `font=Poppins,10,-1,5,400,…` in the `[General]` group of `kdeglobals`.
#[cfg(any(test, not(any(target_os = "windows", target_os = "macos"))))]
fn parse_kde(text: &str) -> Option<String> {
    let mut general = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            general = line == "[General]";
        } else if general && let Some(v) = line.strip_prefix("font=") {
            return valid(v.split(',').next()?);
        }
    }
    None
}

/// `'Cantarell 11'` from gsettings.
#[cfg(any(test, not(any(target_os = "windows", target_os = "macos"))))]
fn parse_gnome(text: &str) -> Option<String> {
    let (family, size) = text.trim().trim_matches('\'').rsplit_once(' ')?;
    size.parse::<f32>().ok()?;
    valid(family)
}

#[cfg(any(test, not(any(target_os = "windows", target_os = "macos"))))]
fn valid(family: &str) -> Option<String> {
    let family = family.trim();
    (!family.is_empty() && family.len() <= MAX_NAME && !family.chars().any(char::is_control)).then(|| family.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fonts_of_kde_and_gnome() {
        let kde = "[Colors]\nfont=Nope,9\n[General]\nColorScheme=X\nfont=Poppins,10,-1,5,400,0,0,0,0,0\n";
        assert_eq!(parse_kde(kde), Some("Poppins".into()));
        assert_eq!(parse_kde("[Colors]\nfont=Nope,9\n"), None);
        assert_eq!(parse_kde("[General]\nfont=\n"), None);
        assert_eq!(parse_gnome("'Cantarell 11'\n"), Some("Cantarell".into()));
        assert_eq!(parse_gnome("'Noto Sans Display 10.5'"), Some("Noto Sans Display".into()));
        assert_eq!(parse_gnome("No such schema"), None);
    }

    #[test]
    fn accent_parts_in_range_only() {
        assert_eq!(hex(0.3215, 0.5804, 0.8863), Some("#5294e2".into()));
        assert_eq!(hex(0.0, 1.0, 0.0), Some("#00ff00".into()));
        assert_eq!(hex(-1.0, 0.5, 0.5), None);
        assert_eq!(hex(f64::NAN, 0.5, 0.5), None);
    }
}
