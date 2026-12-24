//! Which file may be replaced, and replacing it while it runs: write `<name>.new`, move the current
//! one to `<name>.old`, move the new one in place. Works on Linux, macOS and Windows (a running
//! `.exe` can be renamed, not overwritten or deleted). Taken from the `rust-release` skill.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::{Error, Result};

/// What the process knows about where it runs from.
#[derive(Debug, Clone, Default)]
pub struct Environment {
    /// The running executable.
    pub exe: PathBuf,
    /// `$APPIMAGE` and `$APPDIR`, which the AppImage runtime sets and child processes inherit.
    pub appimage: Option<PathBuf>,
    pub appdir: Option<PathBuf>,
}

impl Environment {
    pub fn current() -> Result<Environment> {
        Ok(Environment {
            exe: std::env::current_exe().map_err(|e| Error::Io(e.to_string()))?,
            appimage: std::env::var_os("APPIMAGE").map(PathBuf::from),
            appdir: std::env::var_os("APPDIR").map(PathBuf::from),
        })
    }
}

fn real(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// The file an update replaces; an error says why this program is not updated.
pub fn target(env: &Environment) -> Result<PathBuf> {
    let exe = real(&env.exe);
    let built = |p: &Path| p.components().any(|c| c.as_os_str() == "target");
    let file = if cfg!(target_os = "linux") {
        // An inherited `$APPIMAGE` (a terminal inside another AppImage) is not our file.
        let inside = env.appdir.as_deref().is_some_and(|dir| dir.is_absolute() && exe.starts_with(real(dir)));
        match &env.appimage {
            Some(image) if inside && image.is_file() => real(image),
            _ if built(&exe) => return Err(Error::DevelopmentBuild),
            _ if exe.starts_with("/usr") => return Err(Error::SystemInstall),
            _ => return Err(Error::NotAnAppImage),
        }
    } else {
        exe
    };
    if built(&file) {
        return Err(Error::DevelopmentBuild);
    }
    if file.starts_with("/usr") {
        return Err(Error::SystemInstall);
    }
    let dir = file.parent().ok_or_else(|| Error::Io("the program has no folder".into()))?;
    let probe = own(&file, ".probe");
    std::fs::File::create_new(&probe).map_err(|_| Error::ReadOnly(dir.to_path_buf()))?;
    let _ = std::fs::remove_file(probe);
    Ok(file)
}

fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_os_string();
    s.push(suffix);
    PathBuf::from(s)
}

/// A name of this process: two windows on different data may run one program.
fn own(path: &Path, suffix: &str) -> PathBuf {
    sibling(path, &format!("{suffix}{}", std::process::id()))
}

/// `<target>.old`, or `.old1` … `.old9` when an earlier one still runs (Windows keeps such a file).
const MORE_ASIDE: u32 = 9;

fn aside(target: &Path) -> PathBuf {
    let mut last = sibling(target, ".old");
    for n in 0..=MORE_ASIDE {
        let p = if n == 0 { sibling(target, ".old") } else { sibling(target, &format!(".old{n}")) };
        let _ = std::fs::remove_file(&p);
        if std::fs::symlink_metadata(&p).is_err() {
            return p;
        }
        last = p;
    }
    last
}

/// On Windows a virus scanner or a sync service may hold a file for a moment.
fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut pause = Duration::from_millis(100);
    let mut left = if cfg!(windows) { 6 } else { 1 };
    loop {
        match std::fs::rename(from, to) {
            Err(e) if left > 1 && e.kind() != std::io::ErrorKind::NotFound => {
                std::thread::sleep(pause);
                pause = pause.saturating_mul(2);
                left -= 1;
            }
            done => return done,
        }
    }
}

fn write_new(path: &Path, data: &[u8]) -> std::io::Result<()> {
    // Never write into what already lies there: a link, or a file somebody else owns.
    let _ = std::fs::remove_file(path);
    let mut f = std::fs::File::create_new(path)?;
    f.write_all(data)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        f.set_permissions(std::fs::Permissions::from_mode(0o755))?;
    }
    // On disk before the swap: a crash must not leave a cut-off program in place.
    f.sync_all()
}

/// Writing a new program takes seconds; one older than this belongs to an install that was cut off.
const LEFT_OVER: Duration = Duration::from_secs(3600);

/// Put `data` at `target`. When that fails, `target` is as before.
pub fn install(target: &Path, data: &[u8]) -> Result<()> {
    let new = own(target, ".new");
    let fail = |what: &str, e: std::io::Error| {
        let _ = std::fs::remove_file(&new);
        Error::Io(format!("{what} {}: {e}", target.display()))
    };
    write_new(&new, data).map_err(|e| fail("writing next to", e))?;
    let old = aside(target);
    rename(target, &old).map_err(|e| fail("moving aside", e))?;
    if let Err(e) = rename(&new, target) {
        if rename(&old, target).is_err() {
            return Err(fail(&format!("the program is now {}; replacing", old.display()), e));
        }
        return Err(fail("replacing", e));
    }
    Ok(())
}

/// Remove what an earlier update left (call at start; a file that still runs stays). While another process may be
/// installing, everything stays: it needs its `.new`, and `.old` to go back.
pub fn cleanup(target: &Path) {
    let (Some(dir), Some(name)) = (target.parent(), target.file_name().and_then(|n| n.to_str())) else { return };
    let ours = |f: &str, suffix: &str| {
        let pid = f.strip_prefix(name).and_then(|r| r.strip_prefix(suffix));
        pid.is_some_and(|pid| pid.bytes().all(|b| b.is_ascii_digit()))
    };
    let mut left = vec![sibling(target, ".old")];
    left.extend((1..=MORE_ASIDE).map(|n| sibling(target, &format!(".old{n}"))));
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let file = entry.file_name();
        let Some(file) = file.to_str() else { continue };
        if ours(file, ".new") {
            let age = entry.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
            if age.is_none_or(|age| age < LEFT_OVER) {
                return;
            }
            left.push(entry.path());
        } else if ours(file, ".probe") {
            left.push(entry.path());
        }
    }
    for file in left {
        let _ = std::fs::remove_file(file);
    }
}
