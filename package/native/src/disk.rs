//! Files as Sass finds them, and their URLs. Paths have the form of the system.

use crate::system::{self, Stamp};
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::ffi::{OsStr, OsString};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

/// The files on disk during one compile, or all compiles of a session.
#[derive(Default)]
pub struct Disk {
    /// Each directory with the turn in which it was as it says, and the turn of now. It
    /// counts how often something may have changed.
    directories: Mutex<(Turns, u32)>,
    /// What `locate_early` found, without and with an `@import`.
    found: [Mutex<HashMap<OsString, Option<PathBuf>>>; 2],
    early: Mutex<HashMap<OsString, Early>>,
    /// Tells that a file in `early` is no longer `Reading`.
    is_read: Condvar,
    /// Whether nothing needs to be read early any more.
    pub is_over: AtomicBool,
}

type Turns = HashMap<OsString, (Arc<Directory>, u32)>;

/// A file that `read_early` reads, or that it has to leave alone.
enum Early {
    Reading,
    Read(String),
    Taken,
}

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(|e| e.into_inner())
}

/// What is in a directory. This saves looking for each of the names that a file
/// could have.
struct Directory {
    /// By names in lower case. None if the system doesn't say.
    names: Option<Names>,
    /// As long as this is the same, so are the names.
    stamp: Option<Stamp>,
}

type Names = HashMap<String, Vec<Name>>;

struct Name {
    name: String,
    /// None for a link or something else that has to be looked at.
    is_file: Option<bool>,
}

impl Directory {
    fn read(path: &Path) -> Directory {
        // Before the names, so that a change between the two counts as one after them.
        let stamp = system::stamp(path);
        let names = system::entries(path).map(|entries| {
            let mut names = Names::with_capacity(entries.len());
            for (name, is_file) in entries {
                names.entry(name.to_ascii_lowercase()).or_default().push(Name { name, is_file });
            }
            names
        });
        Directory { names, stamp }
    }

    fn is_same(&self, path: &Path) -> bool {
        self.stamp.is_some() && self.stamp == system::stamp(path)
    }

    /// Whether there is a file with this name in the directory, which has this path.
    fn has(&self, path: &Path, name: &str) -> bool {
        let look = || system::is_file(&path.join(name));
        // The system may take other names for the same.
        let Some(names) = self.names.as_ref().filter(|_| name.is_ascii() && !name.contains('~')) else {
            return look();
        };
        match names.get(&name.to_ascii_lowercase()) {
            None => false,
            Some(same) => same.iter().find(|same| same.name == name).and_then(|same| same.is_file).unwrap_or_else(look),
        }
    }
}

/// The same again if it didn't change since any compile of this process read it.
fn directory(path: &Path) -> Arc<Directory> {
    static KNOWN: Mutex<Option<HashMap<PathBuf, Arc<Directory>>>> = Mutex::new(None);
    let before = lock(&KNOWN).get_or_insert_default().get(path).cloned();
    if let Some(same) = before.filter(|before| before.is_same(path)) {
        return same;
    }
    let read = Arc::new(Directory::read(path));
    let mut known = lock(&KNOWN);
    let known = known.get_or_insert_default();
    // These take a few MB.
    if known.len() >= 2000 {
        known.clear();
    }
    known.insert(path.to_owned(), read.clone());
    read
}

/// How the file system writes a name, if there is only one that is the same but
/// for upper and lower case. Windows also has short names, such as `PROGRA~1`.
/// None if it isn't there.
fn real_name(names: &Option<Names>, directory: &Path, name: &str) -> Option<String> {
    match names.as_ref().and_then(|names| names.get(&name.to_ascii_lowercase())).map(Vec::as_slice) {
        Some([one]) => Some(one.name.clone()),
        Some(_) => Some(name.to_owned()),
        None if name.contains('~') => system::long_name(&directory.join(name)),
        None => None,
    }
}

/// The same for a whole directory. This stays for the life of the process, like
/// in Dart Sass.
fn real_directory(disk: &Disk, path: &Path) -> PathBuf {
    static KNOWN: Mutex<Option<HashMap<PathBuf, PathBuf>>> = Mutex::new(None);
    let (Some(parent), Some(name)) = (path.parent(), path.file_name().and_then(OsStr::to_str)) else {
        // Such as `c:\`.
        return if cfg!(windows) { path.as_os_str().to_ascii_uppercase().into() } else { path.to_owned() };
    };
    if let Some(real) = lock(&KNOWN).get_or_insert_default().get(path) {
        return real.clone();
    }
    let parent = real_directory(disk, parent);
    let real = parent.join(real_name(&disk.directory(&parent).names, &parent, name).as_deref().unwrap_or(name));
    lock(&KNOWN).get_or_insert_default().insert(path.to_owned(), real.clone());
    real
}

/// A path without `.` and `..`.
fn normal(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => _ = out.pop(),
            Component::CurDir => {}
            part => out.push(part),
        }
    }
    out
}

pub fn absolute(path: &Path) -> PathBuf {
    let is_part = |part: &str| !matches!(part, "" | "." | "..");
    // That of most files has this form already.
    if !cfg!(windows)
        && path.to_str().and_then(|path| path.strip_prefix('/')).is_some_and(|path| path.split('/').all(is_part))
    {
        return path.to_owned();
    }
    normal(&std::path::absolute(path).unwrap_or_else(|_| path.to_owned()))
}

/// The path that Dart Sass gives a file of a package on Windows, if none of its
/// `package.json` names it.
pub fn lower(path: &Path) -> PathBuf {
    absolute(path).to_string_lossy().to_lowercase().into()
}

/// A path as Dart Sass shows it: seen from the current directory if that has
/// fewer parts.
pub fn shown(path: &Path) -> String {
    let path = normal(path);
    let from = system::directory();
    let shared = path.components().zip(from.components()).take_while(|(a, b)| a == b).count();
    let up = from.components().count() - shared;
    let rest = path.components().skip(shared);
    let relative: PathBuf = std::iter::repeat_n(Component::ParentDir, up).chain(rest).collect();
    let shorter = shared > 0 && relative.components().count() <= path.components().count();
    system::written(&if shorter { relative } else { path })
}

pub const NOT_TEXT: &str = "Invalid UTF-8.";

/// The text of a file. Dart Sass takes the character for what is not UTF-8 as a
/// sign of it.
pub fn read(path: &Path) -> Result<String, String> {
    let text = system::read(path)?;
    if text.contains('\u{fffd}') { Err(NOT_TEXT.to_owned()) } else { Ok(text) }
}

type Found = Result<Option<PathBuf>, String>;

impl Disk {
    /// Something may have changed: JavaScript ran, or another compile starts.
    pub fn check_again(&self) {
        lock(&self.directories).1 += 1;
    }

    fn directory(&self, path: &Path) -> Arc<Directory> {
        let all = lock(&self.directories);
        let (before, turn) = (all.0.get(path.as_os_str()).cloned(), all.1);
        drop(all);
        let now = match before {
            Some((known, checked)) if checked == turn => return known,
            Some((known, _)) if known.is_same(path) => known,
            _ => directory(path),
        };
        lock(&self.directories).0.insert(path.into(), (now.clone(), turn));
        now
    }

    /// The text of a file, which `read_early` may have.
    pub fn read(&self, path: &Path) -> Result<String, String> {
        let is_reading = |all: &mut HashMap<OsString, Early>| matches!(all.get(path.as_os_str()), Some(Early::Reading));
        let mut all = self.is_read.wait_while(lock(&self.early), is_reading).unwrap_or_else(|e| e.into_inner());
        let early = all.insert(path.into(), Early::Taken);
        drop(all);
        if let Some(Early::Read(text)) = early { Ok(text) } else { read(path) }
    }

    /// Reads a file for `read`, unless someone did, and calls `see` with the text.
    pub fn read_early(&self, path: &Path, see: impl FnOnce(&str)) {
        match lock(&self.early).entry(path.into()) {
            Entry::Occupied(_) => return,
            Entry::Vacant(place) => _ = place.insert(Early::Reading),
        }
        // Whoever asks for a file with an error gets that.
        let early = read(path).map_or(Early::Taken, |text| {
            see(&text);
            Early::Read(text)
        });
        lock(&self.early).insert(path.into(), early);
        self.is_read.notify_one();
    }

    /// The path that Dart Sass gives a file: absolute, with its real name on
    /// systems that don't tell apart upper and lower case, but through links. One
    /// that doesn't exist stays as it is.
    pub fn canonical(&self, path: &Path) -> PathBuf {
        let path = absolute(path);
        if !system::is_blind() {
            return path;
        }
        let (Some(directory), Some(name)) = (path.parent(), path.file_name().and_then(OsStr::to_str)) else {
            return path;
        };
        let directory = real_directory(self, directory);
        match real_name(&self.directory(&directory).names, &directory, name) {
            Some(name) => directory.join(name),
            None if system::is_file(&path) => directory.join(name),
            None => with_large_drive(&path),
        }
    }

    /// The canonical path of the file that a path means.
    pub fn locate(&self, path: &Path, import: bool) -> Found {
        let early = lock(&self.found[usize::from(import)]).remove(path.as_os_str());
        early.map_or_else(|| Ok(self.find(path, import)?.map(|found| self.canonical(&found))), Ok)
    }

    /// Does this for `locate`.
    pub fn locate_early(&self, path: &Path, import: bool) -> Option<PathBuf> {
        let found = self.find(path, import).ok()?.map(|found| self.canonical(&found));
        lock(&self.found[usize::from(import)]).insert(path.into(), found.clone());
        found
    }

    /// The file that a path means, which may lack an ending and a `_`.
    pub fn find(&self, path: &Path, import: bool) -> Found {
        let named = matches!(path.extension().and_then(OsStr::to_str), Some("sass" | "scss" | "css"));
        if named {
            let stem = path.with_extension("");
            let end = &path.to_string_lossy()[stem.as_os_str().len()..];
            let special = if import { self.one(self.existing(&stem, &[&format!(".import{end}")]))? } else { None };
            return match special {
                Some(found) => Ok(Some(found)),
                None => self.one(self.existing(path, &[""])),
            };
        }
        match self.without_ending(path, import)? {
            None => self.without_ending(&path.join("index"), import),
            found => Ok(found),
        }
    }

    fn without_ending(&self, path: &Path, import: bool) -> Found {
        let ends = |ends: [&str; 3]| {
            let found = self.existing(path, &ends[..2]);
            self.one(if found.is_empty() { self.existing(path, &ends[2..]) } else { found })
        };
        match if import { ends([".import.sass", ".import.scss", ".import.css"])? } else { None } {
            Some(found) => Ok(Some(found)),
            None => ends([".sass", ".scss", ".css"]),
        }
    }

    /// Those that exist of a path with one of these endings, and of their partials.
    fn existing(&self, path: &Path, ends: &[&str]) -> Vec<PathBuf> {
        let mut path = path.as_os_str().to_owned();
        path.push(ends[0]);
        let path = Path::new(&path);
        let (Some(directory), Some(name)) = (path.parent(), path.file_name().and_then(OsStr::to_str)) else {
            return Vec::new();
        };
        let (known, stem) = (self.directory(directory), &name[..name.len() - ends[0].len()]);
        let names = ends.iter().flat_map(|end| ["_", ""].map(|prefix| [prefix, stem, end].concat()));
        names.filter(|name| known.has(directory, name)).map(|name| directory.join(name)).collect()
    }

    fn one(&self, mut found: Vec<PathBuf>) -> Found {
        if found.len() > 1 {
            let all: String = found.iter().map(|path| format!("\n  {}", shown(path))).collect();
            return Err(format!("It's not clear which file to import. Found:{all}"));
        }
        Ok(found.pop())
    }
}

/// `C:\a` for `c:\a`, and in WebAssembly `/C:/a` for `/c:/a`.
fn with_large_drive(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    match text.find(':') {
        Some(at) if at < 3 && system::is_windows() => (text[..at].to_ascii_uppercase() + &text[at..]).into(),
        _ => path.to_owned(),
    }
}

/// The scheme of a URL, if it has one.
pub fn scheme(url: &str) -> Option<&str> {
    let end = url.find([':', '/', '?', '#'])?;
    url[end..].starts_with(':').then(|| &url[..end])
}

/// The path that a `file:` URL or a relative one names.
pub fn path_of(url: &str) -> PathBuf {
    let path = &url[..url.find(['?', '#']).unwrap_or(url.len())];
    let (host, path) = match path.strip_prefix("file:") {
        Some(rest) => {
            rest.strip_prefix("//").map_or(("", rest), |rest| rest.split_at(rest.find('/').unwrap_or(rest.len())))
        }
        None => ("", path),
    };
    let path = decode(path);
    if !cfg!(windows) {
        return path.into();
    }
    // `/C:/a` is on a drive, and `//host/a` on another computer.
    let drive = path.as_bytes().get(2) == Some(&b':') && path.starts_with('/');
    let path = if drive { &path[1..] } else { &path };
    if host.is_empty() { path.replace('/', "\\") } else { format!("\\\\{host}{}", path.replace('/', "\\")) }.into()
}

/// The URL of a file with an absolute path.
pub fn url_of(path: &Path) -> String {
    let path = path.to_string_lossy();
    let path = if cfg!(windows) { path.replace('\\', "/") } else { path.into_owned() };
    let start = match path.strip_prefix("//") {
        Some(_) if cfg!(windows) => "file:",
        _ if path.starts_with('/') => "file://",
        _ => "file:///",
    };
    let mut url = start.to_owned();
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~!$&'()*+,;=:@/".contains(&byte) {
            url.push(byte as char);
        } else {
            url.push_str(&format!("%{byte:02X}"));
        }
    }
    url
}

/// Puts the bytes in that `%41` and the like stand for.
pub fn decode(text: &str) -> String {
    if !text.contains('%') {
        return text.to_owned();
    }
    let digit = |at: usize| (*text.as_bytes().get(at)? as char).to_digit(16);
    let (mut out, mut at) = (Vec::with_capacity(text.len()), 0);
    while let Some(&byte) = text.as_bytes().get(at) {
        match (byte, digit(at + 1), digit(at + 2)) {
            (b'%', Some(a), Some(b)) => {
                out.push((a * 16 + b) as u8);
                at += 3;
            }
            _ => {
                out.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}
