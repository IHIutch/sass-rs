//! What this package needs from the disk and doesn't know in WebAssembly, where
//! lib/disk.cjs answers.

#[cfg(unix)]
use std::{os::unix::fs::MetadataExt, sync::Mutex, time::Instant};

/// The names in a directory, and whether each is a file. None for a link or something
/// else that has to be looked at.
pub type Entries = Vec<(String, Option<bool>)>;

/// The device and the number of a directory, and when it last changed.
pub type Stamp = [i64; 4];

/// All zero if there is no directory. None if a change from now on could leave it the same,
/// as on a disk that isn't `is_sure`. Two in one tick of the system have the same time too.
#[cfg(unix)]
pub fn stamp(directory: &std::path::Path) -> Option<Stamp> {
    match std::fs::metadata(directory) {
        Ok(it) => {
            let is_old = std::time::UNIX_EPOCH.elapsed().is_ok_and(|now| it.ctime() < now.as_secs() as i64 - 1);
            (is_old && is_sure(it.dev())).then(|| [it.dev() as i64, it.ino() as i64, it.ctime(), it.ctime_nsec()])
        }
        Err(e) => (e.kind() == std::io::ErrorKind::NotFound).then_some([0; 4]),
    }
}

/// Whether the disk with this number always changes the time of a directory with its names.
/// FAT and folders of another computer don't, so this knows the right ones, not the wrong ones.
#[cfg(unix)]
fn is_sure(device: u64) -> bool {
    static SURE: Mutex<Option<(Instant, Vec<u64>)>> = Mutex::new(None);
    let mut sure = SURE.lock().unwrap_or_else(|e| e.into_inner());
    // A new disk can get the number of one that is gone.
    let known = sure.take().filter(|(at, _)| at.elapsed().as_secs() < 1);
    sure.insert(known.unwrap_or_else(|| (Instant::now(), sure_devices()))).1.contains(&device)
}

/// That of the system, which is APFS. Others could be anything.
#[cfg(target_os = "macos")]
fn sure_devices() -> Vec<u64> {
    std::fs::metadata("/").iter().map(MetadataExt::dev).collect()
}

/// An overlay that isn't the whole system of a container could lie on a folder that isn't sure.
#[cfg(all(unix, not(target_os = "macos")))]
fn sure_devices() -> Vec<u64> {
    // Such as `36 35 98:0 / /home rw shared:1 - ext4 /dev/sda1 rw`.
    let device = |line: &str| {
        let (mount, disk) = line.split_once(" - ")?;
        let (mut mount, kind) = (mount.split(' ').skip(2), disk.split(' ').next()?);
        let ((major, minor), place) = (mount.next()?.split_once(':')?, mount.nth(1)?);
        let (major, minor): (u64, u64) = (major.parse().ok()?, minor.parse().ok()?);
        let is_sure = matches!(kind, "ext4" | "xfs" | "btrfs" | "tmpfs") || (kind, place) == ("overlay", "/");
        is_sure.then_some((minor & !0xff) << 12 | major << 8 | minor & 0xff)
    };
    std::fs::read_to_string("/proc/self/mountinfo").iter().flat_map(|all| all.lines()).filter_map(device).collect()
}

/// Windows says nothing that is as sure, and WebAssembly takes as long to ask as for the names.
#[cfg(not(unix))]
pub fn stamp(_: &std::path::Path) -> Option<Stamp> {
    None
}

#[cfg(target_arch = "wasm32")]
pub use crate::wasm::{directory, entries, is_blind, is_file, is_windows, long_name, read, written};

#[cfg(not(target_arch = "wasm32"))]
pub use native::*;

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::Entries;
    use std::io::ErrorKind;
    use std::path::{Path, PathBuf};

    pub fn is_windows() -> bool {
        cfg!(windows)
    }

    /// Whether names that differ in upper and lower case mean the same file.
    pub fn is_blind() -> bool {
        cfg!(any(windows, target_os = "macos"))
    }

    /// None if the system doesn't say.
    pub fn entries(directory: &Path) -> Option<Entries> {
        let entries = match std::fs::read_dir(directory) {
            Err(e) if e.kind() != ErrorKind::NotFound => return None,
            entries => entries,
        };
        let entry = |entry: std::fs::DirEntry| {
            let kind = entry.file_type().ok().filter(|kind| kind.is_file() || kind.is_dir());
            Some((entry.file_name().into_string().ok()?, kind.map(|kind| kind.is_file())))
        };
        Some(entries.into_iter().flatten().flatten().filter_map(entry).collect())
    }

    pub fn is_file(path: &Path) -> bool {
        path.is_file()
    }

    /// The name of a file that Windows also has a short one for.
    pub fn long_name(path: &Path) -> Option<String> {
        let path = if is_windows() { std::fs::canonicalize(path).ok()? } else { return None };
        path.file_name()?.to_str().map(str::to_owned)
    }

    pub fn directory() -> PathBuf {
        std::env::current_dir().unwrap_or_default()
    }

    /// A path as people read it.
    pub fn written(path: &Path) -> String {
        path.to_string_lossy().into_owned()
    }

    /// What an error of the system says in Node.js, and so in Dart Sass. Windows has
    /// words of its own for it.
    fn describe(e: &std::io::Error) -> String {
        match e.raw_os_error() {
            Some(2 | 3 | 123) if is_windows() => "no such file or directory".to_owned(),
            Some(5) if is_windows() => "operation not permitted".to_owned(),
            Some(32 | 33) if is_windows() => "resource busy or locked".to_owned(),
            _ => {
                let text = e.to_string();
                let text = text.split(" (os error").next().unwrap_or_default();
                text.chars().take(1).flat_map(char::to_lowercase).chain(text.chars().skip(1)).collect()
            }
        }
    }

    /// The text of a file, with a character of its own for what is not UTF-8.
    pub fn read(path: &Path) -> Result<String, String> {
        let text = std::fs::read(path).map_err(|e| describe(&e))?;
        Ok(String::from_utf8(text).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()))
    }
}
