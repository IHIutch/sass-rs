# sass-rs

`sass-rs` is a fast Sass compiler written in Rust. Compile Sass to CSS from JavaScript or the command line.

## Install

### Install `sass-rs`

```bash
npm install -D sass-rs
pnpm add -D sass-rs
yarn add -D sass-rs
```

### Install as `sass`

If your project already imports `sass`, you can keep those imports by installing `sass-rs` under that name.
For npm with Vite, skip to [Vite setup](#vite-setup).

```bash
npm install -D sass@npm:sass-rs
pnpm add -D sass@npm:sass-rs
yarn add -D "sass@npm:sass-rs@^0.1.0"
```

### Vite setup

Vite looks for `sass`. With pnpm or Yarn, use the alias above.
With npm, merge these entries into `package.json` and run `npm install`.

```json
{
  "devDependencies": { "sass": "npm:sass-rs@^0.1.0" },
  "overrides": { "vite": { "sass": "$sass" } }
}
```

Remove `sass-embedded` if it's installed. Vite prefers it over `sass`.

## Use

### JavaScript

```js
import * as sass from 'sass-rs';

const {css} = sass.compile('style.scss');
```

If you installed the `sass` alias, only the import changes.

```js
import * as sass from 'sass';
```

### Command line

Both installation options provide the `sass` command.

```bash
npx sass style.scss style.css
npx sass --watch src:dist
```

### Vite

Import a stylesheet in your app. No changes to `vite.config.js` are needed.

```js
import './style.scss';
```

[Sass JavaScript API](https://sass-lang.com/documentation/js-api/) · [Command line reference](https://sass-lang.com/documentation/cli/dart-sass/)

## Performance

| Library | `sass` | `sass-embedded` | `sass-rs` native | `sass-rs` WASM (Chromium) | Native speedup vs. `sass` |
|---|---:|---:|---:|---:|---:|
| Bootstrap | 309.0 ms | 238.7 ms | 7.5 ms | 13.5 ms | **41.2×** |
| Bulma | 1,145.0 ms | 533.7 ms | 9.6 ms | 17.5 ms | **119.3×** |
| Font Awesome | 54.7 ms | 79.7 ms | 2.4 ms | 3.9 ms | **22.8×** |
| Quasar | 210.1 ms | 165.9 ms | 8.3 ms | 14.2 ms | **25.3×** |
| Vuetify | 225.4 ms | 159.7 ms | 6.2 ms | 10.9 ms | **36.4×** |
| USWDS | 4,215.8 ms | 3,087.4 ms | 43.6 ms | 69.3 ms | **96.7×** |

Median compile times for five full builds on an Apple M1 Pro. Node.js 24 read files from disk. Chromium used files in memory.

## Peak memory

| Library | `sass` | `sass-embedded` | `sass-rs` native | `sass-rs` WASM (Chromium) | Native savings vs. `sass` |
|---|---:|---:|---:|---:|---:|
| Bootstrap | 230.9 MB | 155.8 MB | 55.4 MB | 136.5 MB | **76% less** |
| Bulma | 287.7 MB | 171.5 MB | 60.8 MB | 145.8 MB | **79% less** |
| Font Awesome | 177.3 MB | 135.4 MB | 52.8 MB | 121.7 MB | **70% less** |
| Quasar | 221.3 MB | 151.4 MB | 54.1 MB | 137.8 MB | **76% less** |
| Vuetify | 224.4 MB | 154.6 MB | 54.0 MB | 129.0 MB | **76% less** |
| USWDS | 358.9 MB | 195.4 MB | 79.4 MB | 168.9 MB | **78% less** |

Each number is the median peak memory use across five fresh builds. Node.js figures include child processes.
The browser column covers the Chromium renderer running Sass.

## Where it runs

Node.js 20.19 or later uses native builds on macOS and Linux (arm64 and x64) and Windows (x64).
Linux supports musl and glibc 2.17 or later. Other platforms use WebAssembly.

Browsers and Cloudflare Workers use WebAssembly. Use `compileString()` for stylesheets in memory.

## Compatibility

`sass-rs` targets the Dart Sass 1.109.0 JavaScript API. It doesn't support `render`, `renderSync` or `new SassFunction()`.
[See all differences](https://github.com/IHIutch/sass-rs/blob/main/package/INTERNALS.md#differences-from-sass).

## License

[MIT](https://github.com/IHIutch/sass-rs/blob/main/LICENSE.md) · [Third-party notices](https://github.com/IHIutch/sass-rs/blob/main/THIRD-PARTY-NOTICES.md)
