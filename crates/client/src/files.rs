//! Where the game keeps what it writes: replays and notes, in a `replays` folder
//! beside the program (so a copy of the game on a USB stick keeps its own), or in
//! the folder it's run from if that can't be written.

use std::io::Write;
use std::path::PathBuf;

/// The folder for replays and notes, made if it isn't there.
pub fn replays_dir() -> PathBuf {
    let beside = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|d| d.join("replays")));
    for dir in beside.into_iter().chain([PathBuf::from("replays")]) {
        if std::fs::create_dir_all(&dir).is_ok() {
            // Checked by writing, since a folder can exist and still be read-only.
            let probe = dir.join(".probe");
            if std::fs::write(&probe, b"").is_ok() {
                let _ = std::fs::remove_file(probe);
                return dir.canonicalize().unwrap_or(dir);
            }
        }
    }
    PathBuf::from(".")
}

/// From now on, a crash writes what happened to `crash.txt` in the replays
/// folder, since a game started with a double-click has nowhere to print it.
pub fn log_crashes() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let path = replays_dir().join("crash.txt");
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let when = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            let _ = writeln!(f, "Auto-RTS build {} crashed at {when} (seconds since 1970):\n{info}\n{}\n", crate::BUILD, std::backtrace::Backtrace::force_capture());
        }
        default(info);
    }));
}

/// A path written for the player, in capitals, the way the HUD font draws it.
pub fn shown(p: &std::path::Path) -> String {
    let s = p.display().to_string();
    // Windows writes long paths with a \\?\ in front.
    s.strip_prefix(r"\\?\").unwrap_or(&s).to_uppercase()
}
