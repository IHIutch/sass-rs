//! Reads the files of a compile on one more thread before the engine asks for them.

use crate::disk::{Disk, absolute, path_of, scheme};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, LazyLock};
use std::thread::{Builder, JoinHandle, available_parallelism};

/// How many compiles run that could have such a thread.
static COMPILES: AtomicUsize = AtomicUsize::new(0);

/// A URL, whether an `@import` loads it, and the directory of the file that does.
type Load = (String, bool, Arc<Path>);

pub struct Ahead {
    disk: Arc<Disk>,
    load_paths: Vec<PathBuf>,
    /// What the files so far load. The engine asks for the last one first.
    next: Vec<Load>,
    thread: Option<JoinHandle<()>>,
}

impl Ahead {
    pub fn new(disk: Arc<Disk>, load_paths: Vec<PathBuf>) -> Self {
        COMPILES.fetch_add(1, Relaxed);
        Ahead { disk, load_paths, next: Vec::new(), thread: None }
    }

    /// The engine loaded a file. The thread starts once there are more than three others,
    /// since that takes as long as loading one. Without it, the engine reads them itself.
    pub fn loaded(&mut self, path: &Path, text: &str) {
        static PROCESSORS: LazyLock<usize> = LazyLock::new(|| available_parallelism().map_or(1, usize::from));
        if self.thread.is_some() {
            return;
        }
        add_loads(&mut self.next, path, text);
        if self.next.len() > 3 && COMPILES.load(Relaxed) * 2 <= *PROCESSORS {
            let (disk, next, load_paths) = (self.disk.clone(), self.next.split_off(0), self.load_paths.clone());
            self.thread = Builder::new().spawn(move || read_all(&disk, next, &load_paths)).ok();
        }
    }
}

impl Drop for Ahead {
    /// Waits for the thread, since nothing may run after the end of a compile.
    fn drop(&mut self) {
        self.disk.is_over.store(true, Relaxed);
        self.thread.take().map(JoinHandle::join);
        COMPILES.fetch_sub(1, Relaxed);
    }
}

/// Reads what `next` names and what that loads, in the order in which the engine asks for
/// it. A wrong guess only takes time.
fn read_all(disk: &Disk, mut next: Vec<Load>, load_paths: &[PathBuf]) {
    while let Some((url, import, directory)) = next.pop().filter(|_| !disk.is_over.load(Relaxed)) {
        let url = path_of(&url);
        let near = absolute(&directory.join(&url));
        let mut places = std::iter::once(near).chain(load_paths.iter().map(|at| at.join(&url)));
        if let Some(path) = places.find_map(|path| disk.locate_early(&path, import)) {
            disk.read_early(&path, |text| add_loads(&mut next, &path, text));
        }
    }
}

/// Adds what a stylesheet loads, as far as that is easy to see.
fn add_loads(next: &mut Vec<Load>, path: &Path, text: &str) {
    let (Some(directory), first) = (path.parent().map(Arc::from), next.len()) else { return };
    for (at, _) in text.match_indices('@') {
        let line = text[at + 1..].lines().next().unwrap_or_default();
        let Some((rule @ ("use" | "forward" | "import"), rest)) = line.split_once(' ') else { continue };
        // Behind something else it is mostly in a comment.
        if text[..at].trim_end_matches([' ', '\t']).ends_with(|before| before != '\n') {
            continue;
        }
        let most = if rule == "import" { usize::MAX } else { 1 };
        let urls = rest.split(['"', '\'']).skip(1).step_by(2).take(most).filter(|url| scheme(url).is_none());
        next.extend(urls.map(|url| (url.to_owned(), rule == "import", Arc::clone(&directory))));
    }
    next[first..].reverse();
}
