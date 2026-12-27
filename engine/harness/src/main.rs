//! Runs the engine for the scripts in `gates/`, and times it: files preloaded in
//! memory, one fresh compile per call.
//!
//! compare <mode> --root DIR --entry FILE [options]
//!
//! Modes:
//!   css    print the CSS, and the messages to stderr
//!   time   report median, p95 and instructions
//!   cold   the time of a compile in a fresh process and after pauses
//!   peak   peak memory of one compile in a fresh process
//!   loop   compile for some seconds (--rounds), for a profiler
//!   spec, unpack, projects, cost, rebuild, crash, chained
//!          see spec/mod.rs, projects.rs, rebuild.rs, crash.rs and chained.rs
//!
//! `--job DIR` takes the entry of a project from a directory that
//! gates/expected.mjs wrote. `--compressed yes` compresses the CSS.
//!
//! `--mode` picks what a compile gives:
//!   quiet     only the CSS, the default
//!   messages  also every warning and `@debug`, with its text and place. The
//!             engine leaves out repeated deprecations as Dart Sass does
//!   map       the same as messages, and a source map
//!   verbose   the same as messages with all deprecations

mod chained;
mod crash;
mod edits;
mod projects;
mod rebuild;
mod spec;
mod vite;

use std::{
    collections::HashMap,
    path::{Component, Path, PathBuf},
    time::Instant,
};

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// What macOS has counted for this process so far.
#[cfg(target_os = "macos")]
fn usage() -> libc::rusage_info_v4 {
    // SAFETY: the struct is plain data that the call fills in.
    unsafe {
        let mut info: libc::rusage_info_v4 = std::mem::zeroed();
        let out = (&mut info as *mut libc::rusage_info_v4).cast();
        assert_eq!(libc::proc_pid_rusage(libc::getpid(), libc::RUSAGE_INFO_V4, out), 0, "no counters");
        info
    }
}

#[cfg(not(target_os = "macos"))]
struct Usage {
    ri_instructions: u64,
    ri_cycles: u64,
    ri_phys_footprint: u64,
    ri_lifetime_max_phys_footprint: u64,
}

/// Other systems can compare results, but not count.
#[cfg(not(target_os = "macos"))]
fn usage() -> Usage {
    panic!("only macOS counts instructions and memory")
}

/// How often this process touched memory that it did not have yet, and how long
/// the system has worked for it, in microseconds.
fn page_faults() -> [i64; 2] {
    // SAFETY: the struct is plain data that the call fills in.
    unsafe {
        let mut info: libc::rusage = std::mem::zeroed();
        assert_eq!(libc::getrusage(libc::RUSAGE_SELF, &mut info), 0);
        [info.ru_minflt, info.ru_stime.tv_sec * 1_000_000 + i64::from(info.ru_stime.tv_usec)]
    }
}

/// Ends a process that a bug makes take all memory.
fn takes_too_much() -> bool {
    cfg!(target_os = "macos") && usage().ri_phys_footprint > 6 << 30
}

fn watch_memory() {
    while !takes_too_much() {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    println!("takes too much memory");
    std::process::exit(1);
}

/// What a compile gives besides the CSS.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Mode {
    #[default]
    Quiet,
    Messages,
    Map,
    Verbose,
}

/// What a compile gave.
struct Answer {
    /// The CSS or the text of the error.
    css: Result<String, String>,
    messages: Vec<String>,
    /// The files, one per line, and then the mappings.
    map: String,
}

#[derive(Default)]
struct Input {
    mode: Mode,
    /// All files as they are on the disk.
    files: HashMap<PathBuf, Vec<u8>>,
    /// What the engine gets, which can have changes.
    new: sass_rs::FileTree,
    entry: String,
    load_paths: Vec<String>,
    directory: String,
    compressed: bool,
}

impl Input {
    /// The CSS. The map stays as the engine gives it.
    fn compile(&self) -> Result<String, String> {
        self.with_options(sass_rs::compile).map(|output| output.css).map_err(|e| e.error.message)
    }

    /// Hands the files, the entry and the options to `f`.
    fn with_options<T>(&self, f: impl FnOnce(&sass_rs::FileTree, &str, &sass_rs::Options) -> T) -> T {
        f(&self.new, &self.entry, &self.options(Path::new(&self.directory), self.mode, self.compressed))
    }

    fn options(&self, directory: &Path, mode: Mode, compressed: bool) -> sass_rs::Options<'_> {
        sass_rs::Options {
            load_paths: &self.load_paths,
            style: sass_rs::Style { ascii: true, color: false, directory: directory.to_str().unwrap().to_owned() },
            messages: match mode {
                Mode::Quiet => sass_rs::Messages::None,
                Mode::Messages | Mode::Map => sass_rs::Messages::Some,
                Mode::Verbose => sass_rs::Messages::All,
            },
            source_map: mode == Mode::Map,
            compressed,
            ..Default::default()
        }
    }

    fn answer(&self) -> Answer {
        self.answer_of(Path::new(&self.entry), Path::new(&self.directory))
    }

    fn answer_of(&self, entry: &Path, directory: &Path) -> Answer {
        self.answer_as(entry, directory, self.mode, self.compressed)
    }

    fn answer_as(&self, entry: &Path, directory: &Path, mode: Mode, compressed: bool) -> Answer {
        let options = self.options(directory, mode, compressed);
        let texts =
            |messages: Vec<sass_rs::Message>| messages.iter().map(|m| m.text(&options.style)).collect::<Vec<_>>();
        match sass_rs::compile(&self.new, entry.to_str().unwrap(), &options) {
            Ok(output) => {
                let map = output
                    .map
                    .map(|map| map.sources.iter().chain([&map.mappings]).cloned().collect::<Vec<_>>().join("\n"));
                Answer { css: Ok(output.css), messages: texts(output.messages), map: map.unwrap_or_default() }
            }
            Err(e) => {
                let refused = if e.error.kind == sass_rs::Kind::Unsupported { "unsupported: " } else { "" };
                let error = format!("{refused}{}", e.error.text(&options.style));
                Answer { css: Err(error), messages: texts(e.messages), map: String::new() }
            }
        }
    }

    /// Adds every stylesheet below `root`.
    fn load(&mut self, root: &Path) {
        let mut stack = vec![root.to_path_buf()];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                if path.is_dir() {
                    if ![".git", "docs", "site", "dist"].contains(&&name[..]) {
                        stack.push(path);
                    }
                } else if is_stylesheet(&name) {
                    self.add(&path, std::fs::read(&path).unwrap());
                }
            }
        }
    }

    fn add(&mut self, path: &Path, bytes: Vec<u8>) {
        self.new.insert(path.to_str().unwrap().to_owned(), bytes.clone());
        self.files.insert(path.to_path_buf(), bytes);
    }
}

fn is_stylesheet(name: &str) -> bool {
    [".scss", ".sass", ".css"].iter().any(|e| name.ends_with(e))
}

fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

fn first_difference(a: &str, b: &str) -> String {
    let (la, lb): (Vec<_>, Vec<_>) = (a.lines().collect(), b.lines().collect());
    let at = (0..la.len().max(lb.len())).find(|&i| la.get(i) != lb.get(i)).unwrap_or(la.len());
    let show = |l: &[&str]| l[at.saturating_sub(4).min(l.len())..(at + 4).min(l.len())].join("\n");
    format!("line {}\n--- a\n{}\n--- b\n{}", at + 1, show(&la), show(&lb))
}

fn main() {
    let mut args = std::env::args().skip(1);
    let what = args.next().expect("mode");
    let (mut a, mut rounds) = (String::new(), 60usize);
    let (mut root, mut entry, mut job) = (None, String::new(), None);
    let (mut edit, mut importer) = (String::new(), false);
    let mut input = Input::default();
    while let Some(flag) = args.next() {
        let value = args.next().expect("value");
        match flag.as_str() {
            "--a" => a = value,
            "--rounds" => rounds = value.parse().unwrap(),
            "--root" => root = Some(value),
            "--entry" => entry = value,
            "--job" => job = Some(value),
            "--edit" => edit = value,
            "--importer" => importer = value == "yes",
            "--mode" => {
                input.mode = match &value[..] {
                    "quiet" => Mode::Quiet,
                    "messages" => Mode::Messages,
                    "map" => Mode::Map,
                    "verbose" => Mode::Verbose,
                    _ => panic!("unknown mode {value}"),
                }
            }
            "--compressed" => input.compressed = value == "yes",
            "--load-path" => input.load_paths.push(value),
            _ => panic!("unknown flag {flag}"),
        }
    }
    if let Some(job) = job {
        let job = projects::Job::read(job.into());
        job.load(&mut input);
        for e in edits::of(&job).iter().filter(|e| e.kind == edit) {
            e.files(false).into_iter().for_each(|(path, text)| input.new.insert(path, text.unwrap()));
        }
    } else {
        let root = std::fs::canonicalize(root.expect("--root")).unwrap();
        if ["spec", "projects", "chained"].contains(&&what[..]) {
            std::thread::spawn(watch_memory);
        }
        match &what[..] {
            "spec" => std::process::exit(i32::from(!spec::run(&root, input, &entry, &a))),
            "unpack" => return spec::unpack(&root, Path::new(&entry)),
            "projects" => std::process::exit(i32::from(!projects::run(&root, &entry, a == "first"))),
            "cost" => return projects::cost(&root, &entry),
            "rebuild" if edit == "everywhere" => {
                std::process::exit(i32::from(!rebuild::everywhere(&root, &entry, input.mode, importer)))
            }
            "rebuild" if a == "long" => return rebuild::long(&root, &entry, &edit, input.mode, rounds),
            "rebuild" => return rebuild::time(&root, &entry, input.mode, importer, rounds, a == "pause"),
            "crash" => std::process::exit(i32::from(!crash::run(&root, rounds, entry.parse().expect("a seed")))),
            "chained" => std::process::exit(i32::from(!chained::run(entry.parse().expect("a seed"), rounds))),
            _ => {}
        }
        input.load(&root);
        input.entry = root.join(entry).to_str().unwrap().to_owned();
        input.load_paths.iter_mut().for_each(|p| *p = normalize(&root.join(&*p)).to_str().unwrap().to_owned());
        input.directory = root.to_str().unwrap().to_owned();
    }

    match &what[..] {
        "css" => {
            let answer = input.answer();
            answer.messages.iter().for_each(|m| eprintln!("{m}"));
            match answer.css {
                Ok(css) => print!("{css}"),
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            }
        }
        // One compile in a fresh process, some right after it, and some that
        // each come after half a second in which nothing runs.
        "cold" => {
            let once = |what: &str, wait: u64, rounds: usize| {
                let mut all = Vec::new();
                for _ in 0..rounds {
                    std::thread::sleep(std::time::Duration::from_millis(wait));
                    let (before, faults, start) = (usage(), page_faults(), Instant::now());
                    let result = std::hint::black_box(input.compile().unwrap());
                    let time = start.elapsed().as_secs_f64() * 1e3;
                    let after = usage();
                    let mega = |a: u64, b: u64| (a - b) as f64 / 1e6;
                    let cycles = mega(after.ri_cycles, before.ri_cycles);
                    let count = mega(after.ri_instructions, before.ri_instructions);
                    all.push((time, cycles, count, [page_faults()[0] - faults[0], page_faults()[1] - faults[1]]));
                    drop(result);
                }
                all.sort_by(|a, b| a.0.total_cmp(&b.0));
                let (time, cycles, count, faults) = all[all.len() / 2];
                println!(
                    "{what} {time:.3} ms {cycles:.1} M cycles {count:.1} M instr {} faults {} us in the system",
                    faults[0], faults[1]
                );
            };
            once("first", 0, 1);
            once("hot", 0, 40);
            once("pause", 500, rounds);
        }
        "peak" => {
            let before = usage().ri_lifetime_max_phys_footprint;
            input.compile().unwrap();
            let grew = usage().ri_lifetime_max_phys_footprint - before;
            println!("peak footprint grew {:.2} MiB", grew as f64 / 1048576.0);
        }
        "loop" => {
            let start = Instant::now();
            while start.elapsed().as_secs_f64() < rounds as f64 {
                std::hint::black_box(input.compile().unwrap());
            }
        }
        "time" => {
            const WARMUPS: usize = 6;
            let (mut times, mut counts) = (vec![], vec![]);
            for round in 0..WARMUPS + rounds {
                let (before, start) = (usage().ri_instructions, Instant::now());
                let result = std::hint::black_box(input.compile());
                let time = start.elapsed().as_secs_f64() * 1e3;
                let count = (usage().ri_instructions - before) as f64 / 1e6;
                result.unwrap();
                if round >= WARMUPS {
                    times.push(time);
                    counts.push(count);
                }
            }
            times.sort_by(f64::total_cmp);
            counts.sort_by(f64::total_cmp);
            let (time, p95, count) = (times[rounds / 2], times[rounds * 95 / 100], counts[rounds / 2]);
            println!("median {time:8.3} ms  p95 {p95:8.3} ms  {count:9.3} M instructions");
        }
        _ => panic!("unknown mode {what}"),
    }
}
