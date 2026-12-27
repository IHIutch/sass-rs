# Comparing sass-rs with Dart Sass

These tests compare the npm package with `sass` 1.109.0. They cover the JavaScript API, command line and build tools
alongside the [compiler tests](../engine/README.md#checks). See the [known differences](../package/INTERNALS.md#differences-from-sass).

| Directory | What the tests check |
|---|---|
| [js-api](js-api) | Results for 3,099 JavaScript API tests from sass-spec. Compare [sass-rs](js-api/results/package.csv) with [Dart Sass](js-api/results/sass.csv). |
| [cli](cli) | Exit codes, console output and files for 165 cases covering all 50 flags. [expected.json](cli/expected.json) records the Dart Sass results. |
| [tools](tools) | A Vite build and 12 edits on the dev server. The project uses Bootstrap, a Vue component and local stylesheets. |
| [npm](npm) | 500 widely used stylesheets from 74 npm packages |
| [engine](engine) | `probe.mjs` checks diagnostic options and errors. `measure.mjs` measures compile times and memory use. |

## Run them

Run these commands from the `parity` directory. The setup script downloads about 1 GB to `~/.cache/sass-rs`.
Set `PARITY_WORK` to use a different directory. The package build requires `rustup`.

```bash
./setup.sh
../package/build.sh
```

Where a command accepts `PACKAGE_DIR`, you can point it at any package with the `sass` API.
The default is `../package`. For Vite, replace `FILE.tgz` with the path to the tarball from `npm pack`.

```bash
node js-api/run.mjs ../package [--failures]
node cli/run.mjs ../package/sass.js
node npm/run.mjs [PACKAGE_DIR]
node engine/probe.mjs [PACKAGE_DIR]
node tools/use.mjs sass FILE.tgz
node tools/use.mjs --functions sass FILE.tgz  # Test custom functions and pkg: URLs
```

The benchmarks use the same lock as the build so they run one at a time.

```bash
lockf -k /tmp/grass-heavy.lock node engine/measure.mjs [--memory]
lockf -k /tmp/grass-heavy.lock node cli/times.mjs [PROGRAM...]
lockf -k /tmp/grass-heavy.lock node tools/use.mjs --times sass sass-embedded FILE.tgz
```

## Library benchmarks

The [comparison](../README.md#performance) measures how long each compiler takes to turn a library's Sass files into CSS.
We used the [pinned revisions](../engine/gates/corpus.txt) and the [entry points and load paths](../engine/gates/projects.txt)
from the compiler tests.

On an Apple M1 Pro, we ran `sass` 1.109.0, `sass-embedded` 1.109.0 and native `sass-rs` 0.1.0 in Node.js 24.14.0.
Each call to `compile()` read the entry file from disk.

For the browser timings, we ran the WebAssembly build of `sass-rs` 0.1.0 in headless Chromium 161.0.8219.4.
We loaded the stylesheets into memory before timing `compileString()`. The timings include resolving imports
but exclude page load, WebAssembly startup and file downloads.

We used expanded CSS, disabled source maps and silenced warnings. After two warmup runs per library and
compiler, we recorded the median of five full compilations. We checked every result against the native CSS.

### Peak memory

We ran each library five times per compiler on the same Mac, starting a fresh process for each build.
We sampled resident memory with macOS `proc_pidinfo`, waiting 0.5 ms between samples.
The [table](../README.md#peak-memory) reports the median of the five peaks in decimal MB.

For Node.js, we summed the resident sizes of Node and its live child processes at each sample, from startup
through one `compile()` call and exit. This includes the Dart process that `sass-embedded` starts.
Shared pages can count toward more than one process. Short spikes between samples can go undetected.

For WebAssembly, we opened a fresh headless Chromium instance and measured its page renderer during a single
call to `compileString()`. We preloaded only the files used by the native build. The measurement includes
the renderer itself and excludes other browser processes. We checked the CSS against native `sass-rs`.

Savings compare the unrounded native and `sass` peaks for the same library.

### Retained memory after repeated builds

After 40 full builds of the same Bootstrap 5.3.9 stylesheet, native `sass-rs` used **20 MB**.
That includes Node.js and its child processes. We measured after garbage collection, so these figures show
how much memory remained in use after each test, not peak usage during compilation.

In a separate test, we kept one compiler open. Each stylesheet imported Bootstrap.
We compiled each one, edited it once and compiled it again.

| Scenario | `sass` | `sass-embedded` | `sass-rs` native | Native savings vs. `sass` |
|---|---:|---:|---:|---:|
| 40 separate builds of one stylesheet | 265 MB | 42 MB | 20 MB | **92% less** |
| One compiler, 10 stylesheets | 286 MB | 102 MB | 105 MB | **63% less** |
| Same compiler, 50 stylesheets | 336 MB | 98 MB | 198 MB | **41% less** |
| After closing that compiler | 336 MB | 41 MB | 33 MB | **90% less** |

Native `sass-rs` caches up to about 256 MB to speed up edits. After 50 stylesheets, it used more memory
than `sass-embedded`. Calling `dispose()` freed the cache and brought memory use down to 33 MB.

Run `node engine/measure.mjs --memory` from this directory to repeat the retained-memory tests.

## Vite, Node.js and browser benchmarks

We used Bootstrap 5.3.9 for the Vite and Node.js benchmarks on a Mac with an M1 Pro and Node.js 24. Times are medians.

| Task | `sass-rs` | `sass-embedded` | `sass` |
|---|---:|---:|---:|
| Vite dev server, from saving an edit until the page shows the change | 182 ms | 272 ms | 1,104 ms |
| Time remaining once Vite detects the edit | 64 ms | 212 ms | 1,009 ms |
| `compileString` | 7 ms | 207 ms | 287 ms |
| `compileStringAsync` | 7 ms | 186 ms | 991 ms |
| Recompile after an edit with the same compiler | 2.4 ms | 161 ms | 1,000 ms |
| Compile to a file with the `sass` command | 44 ms | 219 ms | 613 ms |
| `sass --watch`, from saving an edit until the CSS file is written | 44 ms | 260 ms | 322 ms |
| One call to a custom function registered in `functions` | 7 µs | 60 µs | 1 µs |

For the first compile, timing starts when the browser begins loading the page and ends when Sass finishes compiling.

| Task | Browser | `sass-rs` | `sass` |
|---|---|---:|---:|
| Compile Bootstrap | Chromium | 12 ms | 181 ms |
| Compile Bootstrap | Firefox | 16 ms | 385 ms |
| Compile USWDS | Chromium | 56 ms | 3,677 ms |
| Compile USWDS | Firefox | 84 ms | 8,459 ms |
| First compile on the page | Chromium | 178 ms | 130 ms |
| First compile on the page | Firefox | 232 ms | 265 ms |

For [browser timings](../package/INTERNALS.md#commands), add `--times` to the `test/places/run.mjs` command.
