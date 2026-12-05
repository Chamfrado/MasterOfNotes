//! T-015-05 proof-of-concept tests (security review of tools.rs / youtube.rs / jobs.rs).
//! Throwaway branch: findings go to the coordinator; nothing here fixes Agent 1's code.

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use crate::tools::{ProcError, command, read_to_end, run};
use crate::youtube::normalize_url;

const CANON: &str = "https://www.youtube.com/watch?v=abcdefghijk";

/// Every input is either rejected or turned into the canonical URL (never passed through).
#[test]
fn normalize_url_bypass_attempts() {
    let rejected = [
        "https://youtube.com.evil.com/watch?v=abcdefghijk",
        "https://evilyoutube.com/watch?v=abcdefghijk",
        "https://www.youtube.com.evil.com/watch?v=abcdefghijk",
        "https://www.youtube.com@evil.com/watch?v=abcdefghijk",
        "https://www.youtube.com%2F@evil.com/watch?v=abcdefghijk",
        "https://evil.com%2F.youtube.com/watch?v=abcdefghijk",
        r"https://evil.com\.youtube.com/watch?v=abcdefghijk",
        r"https://www.youtube.com\@evil.com/watch?v=abcdefghijk",
        "https://www.yоutube.com/watch?v=abcdefghijk", // Cyrillic о
        "https://youtube.com./watch?v=abcdefghijk",    // trailing dot: refused (fine)
        "https://www.youtube.com/watch?v=abc%2Fdefghi",
        "https://www.youtube.com/watch?v=abcdefghij%6B%00",
        "https://www.youtube.com/watch?v=-abcdefghi --exec calc",
        "https://www.youtube.com/watch?v=abcdefghijk%0A--exec",
        "youtu.be/abcdefghijk --exec calc",
        "https://youtu.be/../evil.com/abcdefghijk",
        r"\\evil.com\share\youtu.be\abcdefghijk",
        "data:text/html,youtu.be/abcdefghijk",
        "https://[::1]/watch?v=abcdefghijk",
        "https://127.0.0.1/watch?v=abcdefghijk",
    ];
    for bad in rejected {
        assert_eq!(
            normalize_url(bad).map_err(|e| e.code),
            Err("invalid_input"),
            "{bad:?}"
        );
    }
    // Accepted, but always rebuilt from the 11-char id: no attacker text survives.
    let canonical = [
        "https://you\ntu.be/abcdefghijk", // WHATWG strips tab/newline
        "https://www.youtube.com/watch?v=abcdefghijk#--exec calc",
        "https://www.youtube.com/watch?x=1&v=abcdefghijk&v=zzzzzzzzzzz",
        "https://ｙｏｕｔｕ.ｂｅ/abcdefghijk", // fullwidth → IDNA maps to youtu.be
        "HTTP://YOUTU.BE/abcdefghijk",
        "https://www.youtube.com/shorts/abcdefghijk/extra?list=x",
    ];
    for ok in canonical {
        assert_eq!(normalize_url(ok).unwrap(), CANON, "{ok:?}");
    }
}

/// `run` kills only the direct child. A grandchild that inherited stdout/stderr keeps the
/// pipes open, so the timeout fires but `run` still waits for the grandchild to exit.
/// (yt-dlp → ffmpeg is the same shape.)
#[cfg(windows)]
#[test]
fn grandchild_holding_the_pipe_outlives_the_timeout() {
    let cmd_exe = Path::new(r"C:\Windows\System32\cmd.exe");
    let mut cmd = command(cmd_exe);
    cmd.args(["/c", "ping -n 6 127.0.0.1"]); // ~5 s grandchild sharing our stdout pipe
    let t = Instant::now();
    let r = run(
        cmd,
        Duration::from_millis(500),
        &AtomicBool::new(false),
        None,
        read_to_end,
    );
    let took = t.elapsed();
    eprintln!(
        "timeout 0.5 s; run returned {:?} after {took:?}",
        r.as_ref().err()
    );
    assert!(matches!(r, Err(ProcError::TimedOut)));
    assert!(took > Duration::from_secs(3), "returned at {took:?}");
}

/// Install/remove while a tool is running. Measured: renaming the folder works (swap_in
/// succeeds and the old exe keeps running from tools.old), but deleting it does not:
/// `remove_dir_all` deletes the other files and stops at the running exe (remove_tools
/// half-way; swap_in leaves tools.old behind and the NEXT install fails at `remove_dir(&old)?`).
#[cfg(windows)]
#[test]
fn tools_folder_with_a_running_exe() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("tools");
    let old = tmp.path().join("tools.old");
    std::fs::create_dir_all(&dir).unwrap();
    let exe = dir.join("ping.exe");
    std::fs::copy(r"C:\Windows\System32\PING.EXE", &exe).unwrap();
    std::fs::write(dir.join("other.exe"), b"x").unwrap();
    let mut child = std::process::Command::new(&exe)
        .args(["-n", "6", "127.0.0.1"])
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let renamed = std::fs::rename(&dir, &old);
    let removed = std::fs::remove_dir_all(&old);
    let left: Vec<_> = std::fs::read_dir(&old)
        .map(|d| d.flatten().map(|e| e.file_name()).collect())
        .unwrap_or_default();
    eprintln!(
        "rename: {renamed:?}
remove_dir_all: {removed:?}
left: {left:?}"
    );
    let _ = child.kill();
    let _ = child.wait();
    assert!(
        renamed.is_ok(),
        "the folder of a running exe can be renamed"
    );
    assert!(removed.is_err(), "but not deleted");
    assert_eq!(left, ["ping.exe"], "the other files are already gone");
}
