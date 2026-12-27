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

See [RELEASING.md](RELEASING.md) for release instructions.
