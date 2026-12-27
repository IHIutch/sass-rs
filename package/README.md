# sass-rs

A fast Sass compiler written in Rust. It takes the place of [`sass`](https://www.npmjs.com/package/sass), with the same JavaScript API, the
same command and the same CSS as Dart Sass 1.109.0. It works in Node.js, Vite, browsers and Cloudflare Workers.

## Install

Install it under the name `sass`, so that Vite, your code and your scripts find it:

```bash
npm install -D sass@npm:sass-rs
pnpm add -D sass@npm:sass-rs
yarn add -D "sass@npm:sass-rs@^0.1.0"
```

With npm and Vite, put this in `package.json` first, since Vite asks for a version of `sass` from 1.70 on:

```json
{
  "devDependencies": { "sass": "npm:sass-rs@^0.1.0" },
  "overrides": { "vite": { "sass": "$sass" } }
}
```

`npx sass --version` prints `1.109.0 compiled with sass-rs 0.1.0`. Vite prefers `sass-embedded` if that is installed too, so remove it.

To go back, write `"sass": "^1.109.0"`, remove the `overrides`, and run `npm install`.

## Use

In Vite there is nothing to set up. Import a `.scss` file as before.

```js
import * as sass from 'sass';

const {css} = sass.compile('style.scss');

// Compiles again after an edit in a fraction of the time, since it keeps what didn't change.
const compiler = await sass.initAsyncCompiler();
await compiler.compileAsync('style.scss');
await compiler.dispose();
```

```bash
npx sass style.scss style.css
npx sass --watch src:dist
```

[The documentation of Sass](https://sass-lang.com/documentation/js-api/) describes the API and the command.

## Performance

Medians with Bootstrap 5.3.9, on a Mac with an M1 Pro and Node.js 24:

| | sass-rs | `sass-embedded` | `sass` |
|---|---:|---:|---:|
| **Vite's dev server**: from an edit until the page has the style | 182 ms | 272 ms | 1,104 ms |
| Of that after Vite saw the edit | 64 ms | 212 ms | 1,009 ms |
| `compileString` | 7 ms | 207 ms | 287 ms |
| `compileStringAsync` | 7 ms | 186 ms | 991 ms |
| An edit, with a compiler that stays | 2.4 ms | 161 ms | 1,000 ms |
| `sass` in a terminal, to a file | 44 ms | 219 ms | 613 ms |
| `sass --watch`: from an edit until the CSS is written | 44 ms | 260 ms | 322 ms |
| A call of a function that `functions` has | 7 µs | 60 µs | 1 µs |

| In a browser | sass-rs | `sass` |
|---|---:|---:|
| Bootstrap in Chromium, Firefox | 12, 16 ms | 181, 385 ms |
| USWDS in Chromium, Firefox | 56, 84 ms | 3,677, 8,459 ms |
| The first compile of a page, in Chromium, Firefox | 178, 232 ms | 130, 265 ms |

## Memory

The memory of Node.js and all that it started, with Bootstrap again:

| | sass-rs | `sass-embedded` | `sass` |
|---|---:|---:|---:|
| After 40 compiles | 20 MB | 42 MB | 265 MB |
| A compiler that stays, after an edit in each of 10 entries | 105 MB | 102 MB | 286 MB |
| The same with 50 entries | 198 MB | 98 MB | 336 MB |
| After its `dispose()` | 33 MB | 41 MB | 336 MB |

A compiler that stays keeps up to about 256 MB of earlier compiles, which is what makes edits fast. `dispose()` gives it back.

[These commands](https://github.com/IHIutch/sass-rs/blob/main/parity/README.md#run-them) measure all of it, and
[this one](https://github.com/IHIutch/sass-rs/blob/main/package/INTERNALS.md#commands) with `--times` the browsers.

## Where it runs

| | Processor | |
|---|---|---|
| macOS | arm64, x64 | |
| Linux, also Alpine | x64, arm64 | With glibc 2.17 or newer, or musl |
| Windows | x64 | |
| Any other system with Node.js, such as Windows on ARM | | In WebAssembly |
| Browsers and Cloudflare Workers | | In WebAssembly |

It needs Node.js 20.19 or newer. In browsers and Workers, `import * as sass from 'sass'` is all, and everything works that needs no files.

## Compatibility

All 14,497 cases of [sass-spec](https://github.com/sass/sass-spec) pass, and 500 of the most used stylesheets on npm give the same CSS as with `sass`.
The old API (`render`, `renderSync`) and `new SassFunction()` are not included.
[All differences from `sass`](https://github.com/IHIutch/sass-rs/blob/main/package/INTERNALS.md#differences-from-sass)

## License

MIT. [The parts by others](https://github.com/IHIutch/sass-rs/blob/main/package/THIRD-PARTY-LICENSES.md) have their own licenses.
