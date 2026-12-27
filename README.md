# sass-rs

A Sass compiler in Rust that takes the place of [`sass`](https://www.npmjs.com/package/sass) in Node.js, Vite, browsers and
Cloudflare Workers. **[Install and use it](package/README.md)**, with its speed and memory.

What [Dart Sass](https://github.com/sass/dart-sass) 1.109.0 does counts as correct here.
[The differences](package/INTERNALS.md#differences-from-sass) are few.

| Folder | What it has |
|---|---|
| [engine](engine) | The compiler, without dependencies, and its checks: sass-spec, fifteen real projects, tests of its own |
| [package](package) | The npm package around it: the JavaScript API, the command `sass`, an addon for Node.js on seven systems and WebAssembly. [INTERNALS.md](package/INTERNALS.md) explains it |
| [parity](parity) | Checks that compare the package with `sass`: the API, the command, Vite, stylesheets on npm |
| [RELEASING.md](RELEASING.md) | How to release a version, take a bad one back, and follow a new Dart Sass |

## Build and check it

It takes `rustup`, Node.js 24 and git. `rustup` fetches the pinned Rust by itself. The first time everything takes about ten minutes, most of it
for downloads. These work on macOS and Linux:

```bash
package/build.sh                              # the addon for this system, and the WebAssembly
engine/gates/corpus.sh corpus                 # fetches fifteen real projects, 60 MB
engine/gates/all.sh "$PWD/corpus"             # sass-spec, the projects, the tests and Clippy

parity/setup.sh                               # fetches `sass`, Vite and more to ~/.cache/sass-rs
(cd package && npm pack)                      # sass-rs-*.tgz, for this system and WebAssembly only
node package/test/installed.mjs package/sass-rs-*.tgz # installs that file, and compares it with `sass`
```

[engine](engine/README.md#run-it-again), [package](package/INTERNALS.md#commands) and [parity](parity/README.md#run-them) have more checks.

## License

[MIT](LICENSE). [The parts by others](package/THIRD-PARTY-LICENSES.md) have their own licenses.
