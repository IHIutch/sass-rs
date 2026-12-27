# How the package works

See the [README](../README.md) for usage and the [contributor guide](../CONTRIBUTING.md) for build and test instructions.

| File | What it does |
|---|---|
| [native](native/src) | The engine for JavaScript. `node.rs` is the addon for Node.js, made with [NAPI-RS](https://napi.rs/): a thread for each compile. `wasm.rs` is the border of the WebAssembly |
| [lib/engine.cjs](lib/engine.cjs) | Loads the addon for the system |
| [lib/disk.cjs](lib/disk.cjs) | Reads files for the WebAssembly in Node.js. The addon has [system.rs](native/src/system.rs) for that |
| [index.cjs](index.cjs), [index.mjs](index.mjs) | What Node.js loads |
| [browser.mjs](browser.mjs), [workers.mjs](workers.mjs) | What browsers and Cloudflare Workers load |
| [lib/api.cjs](lib/api.cjs) | The functions and classes of the API |
| [lib/platform.cjs](lib/platform.cjs) | What is not the same everywhere: filled by [lib/node.cjs](lib/node.cjs) or [lib/web.cjs](lib/web.cjs) |
| [lib/wasm.cjs](lib/wasm.cjs) | Runs compiles in WebAssembly, also with promises |
| [lib/options.cjs](lib/options.cjs), [lib/deprecations.cjs](lib/deprecations.cjs) | Check the arguments |
| [lib/answers.cjs](lib/answers.cjs) | Asks importers and calls functions |
| [lib/packages.cjs](lib/packages.cjs) | `NodePackageImporter`: finds the files of `pkg:` URLs |
| [lib/values.cjs](lib/values.cjs), [values.rs](native/src/values.rs) | Take the values of a call to JavaScript and back |
| [lib/value](lib/value) | The classes of Sass values, copied from `sass-embedded` with [copy-from-sass.sh](copy-from-sass.sh) |
| [lib/for-values.cjs](lib/for-values.cjs) | What those classes use from the rest of `sass-embedded` |
| [lib/sessions.cjs](lib/sessions.cjs) | Chooses which compile uses what an earlier one did |
| [lib/run.cjs](lib/run.cjs) | Runs compiles in Node.js, now or later |
| [lib/messages.cjs](lib/messages.cjs) | Errors and warnings |
| [types](types) | The types of `sass`, without what is missing here. The same script copies them, and [the text of `--help`](lib/command/usage.txt) |

## Choices

- **Only compilers keep sessions** (`initCompiler`, `initAsyncCompiler`), as only they end. Plain functions compile all.
- **The second compile of an entry starts its session.** A production build compiles each entry once, so it pays nothing:
  +0.2%, where sessions from the first compile on cost 11%. The price is that the first edit takes a whole compile.
- **Which session?** One with the same URL and options that is idle and shares more than half of the lines of the text.
  A wrong choice costs time only: each compile compares all files again and asks all importers.
- **Two sessions for one entry**, since Vite compiles it twice at once for a `<link>` and a script. An edit then takes 4 ms
  for both, and 10 with one session.
- **A limit of 256 MB**, estimated from the size of the texts and the CSS. Whoever was used least recently goes first.
- **As many compiles at once as there are cores.** Those that wait for a promise don't count, so they can't block others.
- **The allocator is mimalloc.** That of macOS makes compiles 20% slower. On macOS it is version 2: version 3 keeps its data in
  two fixed places of each thread, so two addons that contain it overwrite each other, and Node.js crashes.
- **The classes of values are those of `sass-embedded`**, which has the MIT license. The lines that load two other files are
  changed, and one that made `change({alpha: 0.5})` of a color print a deprecation. Where else they differ from `sass`, this
  package does too: deprecations like that of `color.red` go to the console, not to the `logger`, and without the place in
  the stylesheet.
- **Nobody pays for the classes without functions.** `require` loads them when someone asks for the first one. `import`
  can't wait for that, so it always loads them.
- **A value goes to JavaScript as one flat list** with those of the whole call, not as an object for each.
- **Messages call a file by the URL that loaded it**, such as `pkg:library/_colors.scss`, only where `sass` does: if no importer
  looked at the URL of the stylesheet that loads it. `NodePackageImporter` always looks, so that is only for a text
  without a `url`. Otherwise a message has the path.
- **`package.json` files are read again in each compile**, so an edit or an `npm install` counts at once.

## In browsers and Cloudflare Workers

- **Promises need JSPI**, with which the browser keeps the stack of a compile that waits. Chromium, Firefox, WebKit, and
  Workers of today have it. Without it a compile starts over with the answers so far, up to 120 times for USWDS. It then
  asks importers in another order than `sass`, and sometimes for a file that turns out not to be needed. Functions only
  ever get the right values.
- **Each compile at the same time has WebAssembly of its own**, and so its own memory. After a crash, such as endless
  recursion, that one is thrown away.
- **Nothing is kept for the next compile.** An edit costs a whole compile, also with a compiler.
- **No wasm-bindgen.** Its JavaScript holds one instance for all, and compiles that wait need several. The border is five
  functions with JSON.

## Systems

The [package workflow](../.github/workflows/package.yml) collects the binaries from each build job into one npm tarball.
The [test matrix](../.github/package-matrix.mjs) checks that tarball on each platform with the oldest and newest supported Node.js versions.
Build jobs reuse cached binaries when the sources and build configuration match.

If an addon doesn't load, the WebAssembly takes over. Nothing says so but `SASS_SHOW_ENGINE=1`. On Windows at most
16 compiles run at the same time then, since each needs 10 to 20 MB. More of them wait.

## Differences from `sass`

[2,351 of 2,496 comparisons](#commands) with `sass` give the same CSS, errors, warnings and source maps. The others are listed
[with a reason each](test/known.json). On top of that sass-spec passes, and 500 of the most used stylesheets on npm give the same. This is what can be noticed:

**Missing.** Each of these throws an error that names it:

- The old API: `render`, `renderSync` and `types`.
- `new SassFunction()`: functions that JavaScript makes and Sass calls through a variable.
- A few rare kinds of Sass, such as calls that are nested more than 400 deep, and some combinations of `@import` in a block with `@forward`.
  [The whole list](../engine/README.md#what-it-leaves-out)

**In the API:**

- Deprecations of the JavaScript classes, such as `color.red`, go to the console instead of to your `logger`.
- An importer is asked about an `@import` in a block when the file is read, not when the block runs. So the order can differ.
- An error about a loaded file that isn't UTF-8 shows the line that loads it, not the place in that file.
- If a stylesheet is broken in two ways, the error can be about the other one.

**In the command**, where [165 of 165 situations](../parity/cli) and all 50 flags are the same:

- `--trace` adds nothing to an error.
- `--indented` with a file that ends in `.scss` doesn't warn about `fs-importer-cwd`.
- After an error, `--update` only knows the files up to that error.
- `--interactive` prints the `>>` elsewhere in a terminal, accepts a `;` at the end, and words a few errors in another way.
- `--watch` compiles a file that was moved into place with an old date. `sass` keeps the old CSS then.

**Not tested:** build tools other than Vite 8, such as webpack.

**In WebAssembly on Windows** it can't read from network drives (`\\server\folder`).

**In WebAssembly in Node.js** an edit costs a whole compile. `SASS_SHOW_ENGINE=1 npx sass --version` prints which engine runs.
**In browsers and Workers** `compile`, `loadPaths`, `findFileUrl` and `NodePackageImporter` throw an error that says that there are
no files. `compileString` can't wait until the WebAssembly is there, so if it comes first, it blocks the page for that time.

## Commands

```bash
./build.sh                                    # the addon for this system, and engine.wasm; needs `rustup`
./build.sh x86_64-apple-darwin                # the addon for another system, after `rustup target add` with its name, or `wasm`
node test/installed.mjs PACKAGE.tgz           # what the workflow runs: installs it, then most checks below; --wasm without addons
test/in-linux.sh node:26-alpine WORK PACKAGE.tgz # the same in a container
node test/same.mjs DIRECTORY_OF_SASS          # about 2,500 cases with Dart Sass and with this package
node test/edits.mjs DIRECTORY_OF_SASS         # edits on disk, with compilers that stay
node test/life.mjs 20                         # programs that end, fail or wait while threads work
node test/beside.mjs DIRECTORY_OF_GRASS       # next to another addon with mimalloc, `ihiutch-grass@0.15.0`
node test/projects.mjs DIRECTORY_OF_SASS CORPUS # the fifteen projects of the engine; ../engine/gates/corpus.sh fetches them
node test/same.mjs DIRECTORY_OF_SASS ./test/wasm.cjs # the same in WebAssembly, in Node.js
node test/registry.mjs TOOLS PACKAGE.tgz       # from a registry on this computer, into projects with npm, pnpm and Yarn
node licenses.mjs                             # updates notices in ../THIRD-PARTY-NOTICES.md or verifies them with --check
node test/memory.mjs DIRECTORY_OF_SASS CORPUS # three projects and 66 cases without files, in WebAssembly in Node.js
tsc --noEmit --strict --module nodenext --target esnext --typeRoots none test/types.mts
node ../parity/js-api/run.mjs "$PWD"       # the tests of the API in sass-spec
node ../parity/cli/run.mjs ./sass.js       # the 165 situations of the command, 35 s
node ../parity/cli/times.mjs ./sass.js     # times of the command; without a program, of `sass` and `sass-embedded`
npm pack --pack-destination /tmp && node ../parity/tools/use.mjs sass /tmp/sass-rs-*.tgz # Vite, installed
node ../parity/tools/use.mjs --functions sass /tmp/sass-rs-*.tgz # the same with functions and pkg:
node test/places/run.mjs TOOLS CORPUS /tmp/sass-rs-*.tgz # in browsers, a Worker and Node.js; --times for times
./copy-from-sass.sh                          # what comes from `sass`, again for another version of it
```

[known.json](test/known.json) holds what the first test may find, with reasons. `ALL=1` shows it.
[../parity](../parity) has the tests with Vite, after its `setup.sh`. TOOLS is any directory outside of the repository
after `npm install vite@8.4.6 wrangler@4.177.0 playwright@1.66.1 && npx playwright install` in it. Workers run on this computer
only, without an account. With `node --experimental-wasm-jspi`, the two tests in Node.js wait for promises as browsers do.
