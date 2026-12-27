# sass-rs

A fast Sass compiler that takes the place of [`sass`](https://www.npmjs.com/package/sass). It has the same JavaScript API, the
same command and gives the same CSS as Dart Sass 1.109.0. With Bootstrap in Vite, an edit shows up after 0.2 seconds instead of 1.1.

> **This is a first try.** Version 0.1 is there to find out what doesn't work yet. Look at your CSS before you ship it, and please
> [report](https://github.com/IHIutch/sass-rs/issues) whatever differs from `sass`.
>
> **This is not the official Sass, and the Sass team has nothing to do with it.** Please don't report its bugs to them.

## Switch, and switch back

It is installed under the name `sass`, so Vite and your code don't notice. Change these lines in `package.json`, and run `npm install`:

```json
{
  "devDependencies": { "sass": "npm:sass-rs@^0.1.0" },
  "overrides": { "vite": { "sass": "$sass" } }
}
```

- **Only npm with Vite needs `overrides`.** Vite asks for `sass` 1.70 or newer, and npm refuses 0.1. pnpm and Yarn accept
  it. From version 1.109.0 on, npm will too.
- **Is it in use?** `npx sass --version` prints `1.109.0 compiled with sass-rs 0.1.0`.
- **`sass-embedded` wins.** Vite takes it instead of `sass`, without saying so, if anything brings it into `node_modules`.
  `npm ls sass-embedded` shows whether something does.
- **Yarn 4 refuses versions that are less than a day old.** Wait a day, or add `npmPreapprovedPackages: [sass-rs]` to `.yarnrc.yml`.

To switch back, write `"sass": "^1.109.0"` again, remove the `overrides`, and run `npm install`.

## Where it runs

| | Processor | |
|---|---|---|
| macOS | arm64, x64 | |
| Linux, also Alpine | x64, arm64 | With glibc 2.17 or newer, or musl |
| Windows | x64 | |
| Any other system with Node.js, such as Windows on ARM | | In WebAssembly |
| Browsers and Cloudflare Workers | | In WebAssembly |

It needs Node.js 20.19 or newer. One package has all of this: 9.4 MB to download and 19 MB
unpacked, where `sass` has 5.9 MB unpacked.

**In browsers and Workers** `import * as sass from 'sass'` is all, in Vite and in `wrangler`. Everything works that needs
no files. `compile`, `loadPaths`, `findFileUrl` and `NodePackageImporter` throw an error that says so. A page loads 0.74 MB with
gzip, and 0.71 MB with `sass`. `compileStringAsync` waits until it is there. `compileString` can't wait, so if it
comes first, it blocks the page for that time.

**In WebAssembly in Node.js** files work too, but an edit costs a whole compile. `SASS_SHOW_ENGINE=1 npx sass --version` prints which
of the two runs.

## How fast it is

Medians with Bootstrap 5.3.9, on one Mac with 10 cores and Node.js 24, on 2026-12-27:

| | sass-rs | `sass-embedded` | `sass` |
|---|---:|---:|---:|
| **Vite's dev server**: from an edit until the page has the style | 182 ms | 272 ms | 1,104 ms |
| Of that after Vite saw the edit | 64 ms | 212 ms | 1,009 ms |
| `compileString` | 7 ms | 207 ms | 287 ms |
| `compileStringAsync` | 7 ms | 186 ms | 991 ms |
| An edit, with a compiler that stays | 2.4 ms | 161 ms | 1,000 ms |
| `sass` in a terminal, to a file | 44 ms | 219 ms | 613 ms |
| `sass --watch`: from an edit until the CSS is written | 44 ms | 260 ms | 322 ms |
| Memory after 40 compiles | 20 MB | 42 MB | 265 MB |
| A call of a function that `functions` has | 7 µs | 60 µs | **1 µs** |

In the last row `sass` is faster, since a call here goes to another thread and back. That is felt from about a thousand calls on.

| In a browser | sass-rs | `sass` |
|---|---:|---:|
| Bootstrap in Chromium, Firefox | 12, 16 ms | 181, 385 ms |
| USWDS in Chromium, Firefox | 56, 84 ms | 3,677, 8,459 ms |
| The first compile of a page, in Chromium, Firefox | 178, 232 ms | 130, 265 ms |

[These commands](https://github.com/IHIutch/sass-rs/blob/main/parity/README.md#run-them) print the first table, and
[this one](https://github.com/IHIutch/sass-rs/blob/main/package/INTERNALS.md#commands) with `--times` the second.

## What is different

[2,351 of 2,496 comparisons](https://github.com/IHIutch/sass-rs/blob/main/package/INTERNALS.md#commands) with `sass` give the same CSS, errors, warnings and source maps. The others are listed
[with a reason each](https://github.com/IHIutch/sass-rs/blob/main/package/test/known.json). On top of that sass-spec passes, and 500 of the most used stylesheets on npm give the same. This is what you may notice:

**Missing.** Each of these throws an error that names it:

- The old API: `render`, `renderSync` and `types`.
- `new SassFunction()`: functions that JavaScript makes and Sass calls through a variable.
- A few rare kinds of Sass, such as calls that are nested more than 400 deep, and some combinations of `@import` in a block with `@forward`.
  [The whole list](https://github.com/IHIutch/sass-rs/blob/main/engine/README.md#what-it-leaves-out)

**In the API:**

- Deprecations of the JavaScript classes, such as `color.red`, go to the console instead of to your `logger`.
- An importer is asked about an `@import` in a block when the file is read, not when the block runs. So the order can differ.
- An error about a loaded file that isn't UTF-8 shows the line that loads it, not the place in that file.
- If a stylesheet is broken in two ways, the error can be about the other one.

**In the command**, where [165 of 165 situations](https://github.com/IHIutch/sass-rs/tree/main/parity/cli) and all 50 flags are the same:

- `--trace` adds nothing to an error.
- `--indented` with a file that ends in `.scss` doesn't warn about `fs-importer-cwd`.
- After an error, `--update` only knows the files up to that error.
- `--interactive` prints the `>>` elsewhere in a terminal, accepts a `;` at the end, and words a few errors in another way.
- `--watch` compiles a file that was moved into place with an old date. `sass` keeps the old CSS then.

**Not tested:** build tools other than Vite 8, such as webpack.

**In WebAssembly on Windows** it can't read from network drives (`\\server\folder`).

## License

MIT. It has parts of Dart Sass and of other projects:
[THIRD-PARTY-LICENSES.md](https://github.com/IHIutch/sass-rs/blob/main/package/THIRD-PARTY-LICENSES.md).
[The source](https://github.com/IHIutch/sass-rs) says how to build it.
