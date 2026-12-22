//! One window per data folder (D28). The first start holds `window.lock`; a later one asks it through the file
//! `raise` to come to the front, and leaves.

use std::fs::{File, TryLockError};
use std::io::{self, Read};
use std::path::Path;

const LOCK: &str = "window.lock";
const RAISE: &str = "raise";
/// Far longer than any activation token.
const MAX_TOKEN: usize = 1024;

/// The lock, to be held while the window is open; None: another powerCon holds it and was asked to come forward.
/// `token` is what the desktop gave this start to take the focus with (Wayland, X11).
pub fn acquire(dir: &Path, token: &str) -> io::Result<Option<File>> {
    std::fs::create_dir_all(dir)?;
    let file = File::options().write(true).create(true).truncate(false).open(dir.join(LOCK))?;
    match file.try_lock() {
        Ok(()) => {
            // Left by a start that found a window which was just closing.
            take(dir);
            Ok(Some(file))
        }
        Err(TryLockError::WouldBlock) => {
            // Renamed into place, so the window never reads half a token.
            let new = dir.join(format!("{RAISE}.{}", std::process::id()));
            // The window is there either way, so a request that cannot be written must not open a second one.
            if let Err(e) = std::fs::write(&new, token).and_then(|()| std::fs::rename(new, dir.join(RAISE))) {
                eprintln!("powercon: cannot reach the open window: {e}");
            }
            Ok(None)
        }
        Err(TryLockError::Error(e)) => Err(e),
    }
}

/// The request to come forward, once, with its token (empty: none, or not one).
pub fn take(dir: &Path) -> Option<String> {
    let path = dir.join(RAISE);
    let file = File::open(&path).ok()?;
    let mut token = String::new();
    let read = file.take(MAX_TOKEN as u64 + 1).read_to_string(&mut token);
    std::fs::remove_file(path).ok()?;
    let is_token = read.is_ok() && token.len() <= MAX_TOKEN && token.bytes().all(|b| b.is_ascii_graphic());
    Some(if is_token { token } else { String::new() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_start_is_refused_and_asks_the_first_to_come_forward() {
        let dir = tempfile::tempdir().unwrap();
        let first = acquire(dir.path(), "").unwrap();
        assert!(first.is_some());
        assert_eq!(take(dir.path()), None);
        assert!(acquire(dir.path(), "token-1").unwrap().is_none());
        assert_eq!(take(dir.path()).as_deref(), Some("token-1"));
        assert_eq!(take(dir.path()), None, "once");
        drop(first);
        // A test running beside this one may be starting a program, which holds the lock until its exec.
        let free = (0..100).any(|_| {
            let got = acquire(dir.path(), "").unwrap().is_some();
            if !got {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            got
        });
        assert!(free, "free after the window");
    }

    #[test]
    fn other_data_has_its_own_window_and_an_old_request_is_dropped() {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        std::fs::write(b.path().join(RAISE), "old").unwrap();
        let _a = acquire(a.path(), "").unwrap().unwrap();
        let _b = acquire(b.path(), "").unwrap().unwrap();
        assert_eq!(take(b.path()), None);
    }

    #[test]
    fn a_request_that_cannot_be_written_opens_no_second_window() {
        let dir = tempfile::tempdir().unwrap();
        let _first = acquire(dir.path(), "").unwrap().unwrap();
        std::fs::create_dir(dir.path().join(RAISE)).unwrap();
        assert!(acquire(dir.path(), "").unwrap().is_none());
    }

    #[test]
    fn what_is_no_token_only_raises() {
        let dir = tempfile::tempdir().unwrap();
        for text in [&"x".repeat(MAX_TOKEN + 1), "two words", "\0"] {
            std::fs::write(dir.path().join(RAISE), text).unwrap();
            assert_eq!(take(dir.path()).as_deref(), Some(""));
        }
    }
}
