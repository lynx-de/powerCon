//! An AppImage's runtime stays alive as long as a pipe it handed its program is open. Every program started from there
//! would inherit it and hold the old image's mount (rust-release, "One window").

/// Mark every descriptor above stderr close-on-exec. Returns how many were changed.
pub fn keep_to_self() -> usize {
    #[cfg(target_os = "linux")]
    {
        use nix::fcntl::{FcntlArg, FdFlag, fcntl};
        let Ok(dir) = std::fs::read_dir("/proc/self/fd") else { return 0 };
        // Collected first: the listing's own descriptor is closed before any is touched.
        let fds: Vec<i32> =
            dir.flatten().filter_map(|e| e.file_name().to_str()?.parse().ok()).filter(|fd| *fd > 2).collect();
        let mut changed = 0;
        for fd in fds {
            let Ok(bits) = fcntl(fd, FcntlArg::F_GETFD) else { continue };
            let flags = FdFlag::from_bits_truncate(bits);
            if !flags.contains(FdFlag::FD_CLOEXEC) && fcntl(fd, FcntlArg::F_SETFD(flags | FdFlag::FD_CLOEXEC)).is_ok() {
                changed += 1;
            }
        }
        changed
    }
    #[cfg(not(target_os = "linux"))]
    {
        0
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use std::os::fd::AsRawFd;

    use nix::fcntl::{FcntlArg, FdFlag, fcntl};

    use super::*;

    fn cloexec(fd: i32) -> bool {
        fcntl(fd, FcntlArg::F_GETFD).is_ok_and(|b| FdFlag::from_bits_truncate(b).contains(FdFlag::FD_CLOEXEC))
    }

    #[test]
    fn an_inherited_pipe_stays_open_here_but_goes_to_no_child() {
        // A pipe as an AppImage runtime hands it over: not close-on-exec.
        let (r, w) = nix::unistd::pipe().unwrap();
        assert!(!cloexec(w.as_raw_fd()));
        assert!(keep_to_self() >= 2);
        assert!(cloexec(r.as_raw_fd()) && cloexec(w.as_raw_fd()));
        // Still open here: writing works.
        assert_eq!(nix::unistd::write(&w, b"x").unwrap(), 1);
        // A child sees neither end.
        let out = std::process::Command::new("ls").arg("/proc/self/fd").output().unwrap();
        let listed: Vec<String> = String::from_utf8_lossy(&out.stdout).split_whitespace().map(str::to_string).collect();
        assert!(!listed.contains(&w.as_raw_fd().to_string()), "{listed:?}");
    }
}
