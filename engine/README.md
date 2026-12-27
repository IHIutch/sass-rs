# The engine

The Rust compiler has no dependencies. It passes all 14,497 [sass-spec](https://github.com/sass/sass-spec) cases.
Across 15 projects, its CSS, warnings and source maps match Dart Sass 1.109.0 byte for byte.

## How it is built

```text
engine ──▶ sheet ────────┐
       │                 ▼
       ├────▶ program ─▶ vars ─▶ values
       └────▶ files ─────────────▲
```

| Module | Responsibility |
|---|---|
| [src/values](src/values) | Sass values, operators, calculations and built-in functions |
| [src/host.rs](src/host.rs) | Custom functions and importers supplied by the caller |
| [src/files.rs](src/files.rs), [src/url.rs](src/url.rs) | File resolution for `@use` and `@import` |
| [src/vars](src/vars) | Module namespaces, `@use`, `@forward` and cached results |
| [src/program](src/program) | Parsing files into flat lists and assigning slots to variables |
| [src/sheet](src/sheet) | Selectors, media queries, `@extend`, rule order, CSS output and source maps |
| [src/engine](src/engine) | Program execution, warnings and errors |
| [src/report.rs](src/report.rs), [src/restate.rs](src/restate.rs) | Source annotations and suggested fixes in warnings |

Each value fits in two 64-bit words. The compiler uses one arena per compilation, a flat syntax tree,
numeric IDs for text and selectors, and a single output buffer.

## Using it from a package

The [npm package](../package) translates JavaScript options into Rust [`Options`](src/lib.rs).
The engine skips work for options the caller leaves out.

| JavaScript API | Rust equivalent |
|---|---|
| `compileString` with `url` and `importer` | Set `entry` to the importer. Pass the URL or an empty path to `compile` or `watch`. The engine calls `load` directly for the entry URL. |
| `importers`, `loadPaths` | `importers`, `load_paths` |
| `containingUrl` | Use `Context::containing_url`. For a cross-language call, send `Context::peek` with the request. Call `containing_url` only if the importer read it. |
| `nonCanonicalScheme` | Implement `Importer::is_non_canonical`. For `findFileUrl`, return true for every scheme except `file`. |
| `quietDeps`, `verbose` | Set `quiet_deps` and `messages: Messages::All`. |
| `silenceDeprecations`, `fatalDeprecations` | Pass names such as `slash-div` to `silence` and `fatal`. The package expands versions into names and warns about unknown names, which the engine ignores. |
| `futureDeprecations` | Dart Sass 1.109.0 has no future deprecations. The package only validates the names. |
| `alertAscii`, `alertColor` | Set `Style::ascii` and `Style::color`. The engine doesn't check for a terminal. |
| `loadedUrls` | `Output::loaded` lists the entry URL first. |
| `logger` | Read `Output::messages` or `Failure::messages` at the end of compilation. |
| `Exception` | Read `Failure::error`. The kind is `Unsupported` for [unsupported inputs](#what-it-leaves-out). |
| `sourceMap` | Enable `source_map`. Set `Loaded::source_map_url` for each file, including the entry, to include its name in the map. Otherwise the map contains the source text. |

A [`Message`](src/report.rs) contains the diagnostic text, source locations and call stack.
Lines, columns and offsets start at zero. Columns and offsets use UTF-16 units, as in JavaScript.
The first location supplies the `span`. The rest label the source excerpt.
`Message::text` formats the full Dart Sass diagnostic on demand. `Message::stack` formats just the stack.

For `quietDeps`, a dependency is a file resolved outside the importing file's relative path, plus everything it loads.
As in Dart Sass, `@warn` still emits a warning in a dependency. Fatal deprecations there normally don't cause errors.
The warning about selectors without whitespace still appears and can be fatal.

The engine calls an importer once per URL unless it reads the containing URL. In that case it calls the importer
on every load. See [how importer calls differ from Dart Sass](#known-differences-from-dart-sass).

## Compiling again after an edit

On the first compilation, [`watch`](src/lib.rs) records what each top-level statement reads and writes,
along with its messages and CSS. After an edit, the engine reloads all files but parses only the changes.
It walks the program in order, runs new statements and those whose inputs changed, and
[replays the recorded results](src/engine/watch.rs) for the rest. Files can appear or disappear between builds,
and an error can interrupt any build. The engine reruns `@extend` if its rules change.
It copies the CSS before the first change and after the last one.

Importers can return different results on each call. A rebuild makes the same calls in the same order as a full
compilation and compares the returned text. Callers don't have to track changes to imported files.
To use a different importer for each build, pass a wrapper that forwards requests to the current importer.

Statements that call a host function, `random()` or `unique-id()` run on every build.
Statements that depend on the result rerun only if it changes.

### Rebuild times

Times are in milliseconds with warnings enabled. Each edit time averages the cost of making and undoing
the [change](gates/edits.txt). The first two columns compare a full compile with the initial `watch` compile.
The last column shows how much memory `watch` retains.

| Project | Full | Initial watch | Value | New rule | Shared variable | New name | Mixin | New load | Error | Fix | Memory |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Bootstrap | 4.7 | 5.2 | 0.21 | 0.16 | 3.5 | 0.35 | 0.63 | 0.20 | 2.7 | 0.21 | 5.6 MiB |
| Bulma | 7.3 | 7.9 | 0.21 | 0.20 | 5.4 | 0.28 | 0.21 | 0.76 | 3.9 | 0.26 | 10.1 MiB |
| Grafana | 0.97 | 1.06 | 0.18 | 0.12 | 0.08 | 0.19 | 0.20 | 0.15 | 0.09 | 0.18 | 2.3 MiB |
| Tabler | 8.8 | 9.5 | 0.32 | 0.30 | 6.0 | 0.47 | 0.42 | 0.33 | 7.6 | 0.41 | 11.0 MiB |
| Font-Awesome | 1.53 | 1.70 | 0.08 | 0.08 | 0.79 | 0.25 | 0.08 | 0.08 | 0.74 | 0.08 | 4.2 MiB |
| GOV.UK | 2.2 | 2.4 | 0.14 | 0.11 | 0.26 | 0.17 | 0.47 | 0.27 | 2.3 | 0.15 | 3.3 MiB |
| Mastodon | 3.0 | 3.2 | 0.08 | 0.06 | 0.30 | 0.07 | 0.11 | 0.12 | 2.6 | 0.10 | 4.4 MiB |
| USWDS | 23 | 25 | 0.92 | 0.90 | 2.1 | 2.0 | 2.2 | 2.5 | 17.6 | 1.18 | 28.2 MiB |
| Vuetify | 4.6 | 4.8 | 0.05 | 0.06 | 3.7 | 0.07 | 0.05 | 0.06 | 0.88 | 0.05 | 5.3 MiB |
| Quasar | 4.4 | 4.6 | 0.15 | 0.15 | 0.27 | 0.19 | 0.47 | 0.30 | 0.34 | 0.16 | 5.0 MiB |
| AdminLTE | 5.6 | 6.3 | 0.24 | 0.21 | 0.21 | 0.22 | 0.22 | 0.59 | 5.2 | 0.28 | 6.7 MiB |
| Video.js | 0.59 | 0.62 | 0.04 | 0.04 | 0.06 | 0.05 | 0.05 | 0.10 | 0.42 | 0.04 | 1.3 MiB |
| Reveal.js | 0.60 | 0.62 | 0.06 | 0.06 | 0.12 | 0.06 | 0.12 | 0.49 | 0.28 | 0.08 | 1.3 MiB |
| Minimal-Mistakes | 2.1 | 2.5 | 0.13 | 0.10 | 0.57 | 0.16 | 0.21 | 0.33 | 1.20 | 0.13 | 3.1 MiB |
| Just-the-Docs | 0.89 | 0.95 | 0.04 | 0.06 | 0.09 | 0.08 | 0.09 | 0.07 | 0.32 | 0.06 | 2.1 MiB |
| Bulma with `@import` | 7.3 | 7.9 | 0.40 | 0.40 | 0.39 | 0.63 | 0.42 | 0.95 | 3.6 | 0.45 | 11.6 MiB |
| USWDS with `@import` | 22 | 25 | 1.5 | 1.4 | 2.5 | 2.7 | 2.8 | 2.8 | 17 | 1.5 | 30.8 MiB |

A Vite-style importer loads every file except the entry point in this run. Times exclude the importer's own work.

| Project | Full | Value | New rule |
|---|---:|---:|---:|
| Bootstrap | 4.5 | 0.27 | 0.23 |
| Bulma | 7.0 | 0.40 | 0.40 |
| Grafana | 0.97 | 0.18 | 0.12 |
| Tabler | 8.5 | 0.44 | 0.42 |
| Font-Awesome | 1.5 | 0.10 | 0.10 |
| GOV.UK | 2.4 | 0.50 | 0.48 |
| Mastodon | 3.0 | 0.12 | 0.10 |
| USWDS | 23 | 2.4 | 2.3 |
| Vuetify | 4.4 | 0.12 | 0.12 |
| Quasar | 4.3 | 0.24 | 0.21 |
| AdminLTE | 5.5 | 0.36 | 0.32 |
| Video.js | 0.60 | 0.07 | 0.07 |
| Reveal.js | 0.58 | 0.07 | 0.06 |
| Minimal-Mistakes | 2.1 | 0.19 | 0.16 |
| Just-the-Docs | 0.92 | 0.07 | 0.08 |
| Bulma with `@import` | 7.5 | 0.62 | 0.61 |
| USWDS with `@import` | 24 | 3.0 | 2.9 |

### Checking rebuilds

`compare rebuild --edit everywhere` changes digits, removes lines and adds rules, names, `@use` statements
and files across the projects. It also tests stylesheets that load Bulma and USWDS with `@import`.
The test applies and undoes 11,662 edits. After each step it compares CSS, warnings and source maps with
a full compile. With `--importer yes`, it compares importer calls too.

With or without the importer, incremental rebuilds account for 85% of the 23,324 results.
The rest include 3,066 edits that cause errors and about 350 restarts to free memory.
Font Awesome, Grafana and Reveal.js have few eligible files, so each gets only 48 to 135 rebuilds.

Run `gates/chained-edits.sh` after changing `watch()` or any state it retains between builds.
This separate test catches errors that require several edits in sequence. It generates small stylesheets that
load each other, then makes up to 31 random edits. It varies how the entry and imported files load and whether
dependency and `@import` warnings appear. After each edit it compares CSS, errors, warnings, source maps,
loaded files and importer calls with a full compile. It reduces failures to small examples.
`all.sh` skips this test.

### When the engine recompiles from scratch

- If a rebuild hits an error, a full compile generates the diagnostic. Fixing the error normally takes an incremental
  rebuild. An error that disappears on a full compile would indicate a rebuild bug. The tests haven't found one.
- When retained values and output grow to twice their initial size, the engine starts over.
  With mixed edits this happens once every 12 edits in Bootstrap and once every 90 in USWDS.
  Rebuild times stayed stable over 5,000 edits. Process memory reached 3.5 times the initial retained size
  for Bootstrap, or 20 MiB, and 2.3 times for USWDS, or 64 MiB. With only value changes, Bootstrap reached 33 MiB.
- If a diagnostic needs more source locations than the engine recorded, it recompiles once and keeps those locations.
- A full compile also runs when an edit adds, replaces or removes a visible function with a built-in name.

The engine recompiles on every edit when a stylesheet uses any of these constructs.

- A function or mixin inside a block that retains the surrounding variables
- A variable added to a module after evaluation, which can change name resolution for its callers
- A combinator warning in `@extend` that depends on the final set of rules

The engine always reparses an edited file in full if it starts with a byte order mark.
It reruns statements that call `meta.load-css()` or contain a nested `@import` in a file that uses modules.
If an `@import` exposes different names or the same names from a different file, all subsequent statements rerun.

## What it leaves out

The engine returns an `Unsupported` error for the following inputs. None occur in sass-spec or the 15 projects.

- Blocks or parentheses nested more than 800 levels deep, or calls nested more than 400 levels deep.
  The Dart Sass npm package overflows its stack at about 300 calls.
- An `@extend` that crashes or hangs Dart Sass, or requires more than 100,000 steps. Bulma needs 584.
- An empty `url()` in a compressed `@import`, which crashes Dart Sass.
- Cases where Dart Sass depends on earlier name lookups.
  - A nested `@import` that forwards a variable, mixin or function already in the block, or sits alongside `!global` or a mixin
  - A reference to a mixin or function defined in a block that runs again
  - A hidden rule after an at-rule next to a file imported this way
- A module's media query inside nested properties such as `font: { … }`. Dart Sass reports an error.
- URLs with a username, an explicit default port or brackets in the host, and `@import "./b:c"`.
- A host function signature that uses a variable in a default argument.

## Known differences from Dart Sass

For an `@import` inside a block, the engine calls the importer when it reads the file.
Dart Sass calls it when the block runs. The engine calls once even if the block runs twice or never runs.
This can change call order and affects CSS only if the importer returns different results across calls.

Other loads follow Dart Sass's call order and frequency with one exception. If the entry has no URL
and the importer reads the containing URL, Dart Sass can make an extra call for a file loaded elsewhere.

Other differences depend on the input.

- The last digits can differ for colors far outside the display gamut and for functions such as `math.sin()` and `math.log()`.
- The engine resolves escapes in unknown at-rule names. An escaped space at the end of a custom property line
  or before `{` loses a space. Suggested fixes in warnings preserve escapes.
- A line break after a selector in `a { .x\n, q {…} }` also appears in the CSS.
- In indented syntax, the source map for `#{".v"}/*c*/` points to the `#`.
- `if($condition, $rest...)` evaluates every argument, so an unused argument can warn or fail.
- Diagnostic line numbers can differ for files that mix `\n` and lone `\r` characters.
- Unusual or multiple errors can produce different messages or source locations. This also applies to
  `@extend` across `@media` and to combinator warnings.

## Performance optimizations

These measurements date to 2026-12-24. Each row shows the project most affected by removing one optimization.
Percentages measure the increase in instruction count unless the row specifies time. Token counts estimate code size.

Removing any one of these optimizations adds at least 2% to the instruction count for some project.

| Optimization | Cost of removal | Tokens |
|---|---|---:|
| Pass built-in arguments without allocating lists | +214% Bootstrap | 240 |
| Cache function results | +188% Bulma | 750 |
| Track only rule locations unless source maps require more detail | +187% Bulma, map | 10 |
| Share one ID across equal colors | +123% Bulma | 40 |
| Index keys in large maps | +67% Font Awesome | 260 |
| Skip rules that no `@extend` targets | +49% Grafana | 160 |
| Check selector contents before comparing full selectors | +43% Quasar | 130 |
| Cache the module that supplies each name imported with `as *` | +22% USWDS | 65 |
| Run numeric `@while` loops directly | +21% Bootstrap | 2,400 |
| Apply 47 inlining hints | +19% Bulma | 330 |
| Hash IDs with a single multiplication | +17% USWDS | 130 |
| Round numbers before formatting all the digits | +17% Just the Docs | 80 |
| Reject non-color strings by character | +16% Mastodon | 60 |
| Skip escape checks for plain text | +12% Bulma | 20 |
| Use a custom string table | +10% Font Awesome | 350 |
| Evaluate variables and literals in place | +9% Bulma | 90 |
| Classify characters with a single lookup table | +8% Reveal.js | 180 |
| Search for a character 8 bytes at a time | +7% Video.js, map | 160 |
| Cache parsed media queries | +7% Just the Docs | 40 |
| Call `map-get`, `map-has-key` and `type-of` directly | +6% Vuetify | 240 |
| Bypass the parser for single-class selectors | +6% Font Awesome | 120 |
| Print values without constructing intermediate objects | +5% Just the Docs | 830 |
| Inline short string copies with `unsafe` | +5% Just the Docs | 400 |
| Copy forwarded module names in bulk | +4% USWDS | 120 |
| Stop scanning at the end of a value | +4% Font Awesome | 20 |
| Cache parsed selectors | +3% Mastodon | 30 |
| Cache which identifiers represent strings | +3% Just the Docs | 60 |
| Reuse parser lists | +2.5% Grafana, map | 35 |
| Cache namespaced variable lookups | +2.4% Font Awesome | 20 |
| Reserve list capacity in advance | +2.3% GOV.UK | 200 |

The next group contributes to the overall 3% target. Each change has a smaller individual effect.

| Optimization | Cost of removal | Tokens |
|---|---|---:|
| Cache namespaced function lookups | +2.0% Bulma | 35 |
| Cache the last key at each lookup site | +1.9% AdminLTE | 80 |
| Skip escape checks when quoting plain text | +1.8% Bootstrap | 60 |
| Check text 8 bytes at a time | +1.8% Bulma | 110 |
| Skip import-only file searches when no such files exist | +1.8% Video.js | 40 |
| Skip 8 spaces at a time | +1.7% Mastodon | 65 |
| Print CSS functions without constructing a value | +1.6% Mastodon | 170 |
| Hash text 8 bytes at a time | +1.5% GOV.UK | 250 |
| Inline string comparisons | +1.3% Mastodon | 170 |
| Use literal text directly | +1.3% Mastodon | 15 |
| Write loop sums directly to the variable | +1.1% Bootstrap | 25 |
| Scan 8 bytes at a time for line breaks and check nearby lines first in source maps | 9% more time for Mastodon, map | 270 |
| Cache rule locations | +1.0% Quasar | 30 |
| Cache a line from the previous file in source maps | +0.8% Just the Docs, map | 40 |
| Track which files contain only ASCII | +0.8% Just the Docs, map | 15 |
| Print single-digit numbers directly | +0.7% Tabler | 40 |
| Skip the lookup table for small merges | +0.5% Bulma | 10 |
| Evaluate `abs()` directly on variables | +0.5% AdminLTE | 100 |

## Memory safety

The engine uses four `unsafe` blocks. The test suite runs under both Miri aliasing models.

| Block | Purpose |
|---|---|
| `Bump::str` in `values/base.rs` | Allocate strings in the arena so they can be freed together |
| `in_arena` in `values/value.rs` | Allocate lists and maps in the same arena |
| `grown` in `values/value.rs` | Append in place. Without it, appending 10,000 items in a loop uses 800 MB. |
| `put` in `values/base.rs` | Copy short strings. Without it, Just the Docs takes 5% more instructions. |

`gates/crash.sh` mutates stylesheets from sass-spec and the projects to check for crashes and hangs.
After fixes for earlier crashes, seeds 113 through 115 produced no new failures in 8.5 million attempts.
Seed 7 still produces a stylesheet that never finishes. A mixin includes itself inside a rule with two selectors.
Dart Sass runs out of memory on that input.

## Checks

The tests compare the engine with Dart Sass 1.109.0.

- **sass-spec** covers 11,923 cases with expected CSS and 2,574 with expected errors. Both groups check warnings.
- **Project tests** compare CSS, messages and source maps for 15 projects in expanded and compressed modes.
  They load stylesheets ten ways, including `@use`, `@import` inside a rule and `meta.load-css()`.
  Two extra stylesheets import Bulma and USWDS, bringing the total to 297 comparisons.
- **Local tests** in `cases/` cover 1,068 cases outside sass-spec, including colors and silent or fatal deprecations.
- **A separate npm comparison** found identical CSS for 500 widely used stylesheets from 75 packages.
  Of those, 271 emit no CSS on their own because they only define variables and mixins.

## Run it again

Run `gates/all.sh` on macOS or Linux. The benchmarking scripts use macOS tools for locking and measuring
instructions and memory. `rustup` downloads the toolchain pinned in [rust-toolchain.toml](../rust-toolchain.toml).
Builds and benchmarks share the lock `/tmp/grass-heavy.lock`. Run other checks separately from benchmarks.

```sh
cd engine
gates/corpus.sh ../corpus                      # fetches the fifteen projects as gates/corpus.txt pins them, 60 MB
gates/all.sh ../corpus                         # sass-spec, projects, tests, Clippy (1 min, first time 5)
gates/crash.sh 7 60                            # damaged stylesheets from seed 7 for 60 seconds
gates/chained-edits.sh                         # after changes to rebuilds only: random edits from a new seed (1 min)
gates/miri.sh                                  # memory safety; needs nightly Rust (45 min, and 35 more for the tests of rebuilds)
gates/size.sh                                  # tokens, lines, program and lines that no check runs; needs `rustup component add llvm-tools`
gates/bloat.mjs 7 200                          # 200 changes from seed 7; needs cargo-mutants (5 min)
./check.sh && node gates/times.mjs             # times of the fifteen projects (2 min)
target/release/compare cost --root target/expected   # and their instructions
```

```sh
target/release/compare rebuild --root target/expected             # the edits of gates/edits.txt
target/release/compare rebuild --root target/expected --edit everywhere --mode map --importer yes
```

The second command runs the [rebuild comparison](#compiling-again-after-an-edit) in about a minute.
Add `--a pause` to wait half a second before each compile. Use `--a long --rounds 5000` to measure
time and retained memory over a sequence of edits.

On the first run, `all.sh` calls `gates/expected.mjs` to record Dart Sass results for `gates/projects.txt`.
The `gates/entries` directory contains entry points for two projects and the `@import` variants of Bulma and USWDS.

Run `gates/spec.sh` for sass-spec alone. The required cases are in `gates/spec-passing.txt`.
Use `gates/answer.mjs cases/NAME.hrx` to record Dart Sass results for new cases.
See [examples/compile.rs](examples/compile.rs) for a minimal compiler example.
