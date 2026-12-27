# Building and testing sass-rs

On macOS or Linux, install `rustup`, Node.js 24 and Git. `rustup` downloads the pinned Rust toolchain automatically.
The first run takes about ten minutes, mostly for downloads.

Build the native addon for your system and the WebAssembly version. Then download the 15 projects and run the compiler checks.

```bash
package/build.sh
engine/gates/corpus.sh corpus      # Downloads 60 MB
engine/gates/all.sh "$PWD/corpus"  # Runs sass-spec, the projects, the compiler tests and Clippy
```

To compare the npm package with `sass`, build and install a local tarball. It includes only the native addon
for your system and the WebAssembly build of the compiler.

```bash
parity/setup.sh  # Downloads `sass`, Vite and other dependencies to ~/.cache/sass-rs
(cd package && npm pack)
node package/test/installed.mjs package/sass-rs-*.tgz
```

For more checks, see the [compiler tests](engine/README.md#run-it-again),
[package tests](package/INTERNALS.md#commands) and [comparisons with `sass`](parity/README.md#run-them).

## Updating Dart Sass

Update [dart-sass.json](dart-sass.json) with the new version and full commit hashes.
Use the last [sass-spec](https://github.com/sass/sass-spec/commits) commit before the release and a
[sass](https://github.com/sass/sass/commits) commit from the following day to include any late type updates.

Run these commands from the repository root. The license generator needs the Rust documentation from `rustup component add rust-docs`.

```bash
parity/setup.sh
package/copy-from-sass.sh
sass=${PARITY_WORK:-$HOME/.cache/sass-rs}/dart/node_modules/sass
node parity/cli/run.mjs --save node "$sass/sass.js"
node parity/js-api/run.mjs "$sass" --csv parity/js-api/results/sass.csv
node engine/gates/answer.mjs
node package/licenses.mjs
```

Review the diff against the Dart Sass changelog. Run the build and checks above, then run
`node parity/npm/run.mjs` to compare published stylesheets. Add tests for new flags and deprecations.
After resolving discrepancies, refresh the [compiler](engine/README.md#run-it-again) and JavaScript API baselines.

```bash
engine/gates/spec.sh "" update
node parity/js-api/run.mjs package --csv parity/js-api/results/package.csv
```
