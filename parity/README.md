# Is it the same as Dart Sass?

These checks compare the package with `sass` 1.109.0 where the [checks of the engine](../engine/README.md#checks) don't look: the
JavaScript API, the command, build tools and other people's stylesheets. What `sass` does is what counts as correct.

| Folder | What it compares |
|---|---|
| [js-api](js-api) | The 3,099 tests of the JavaScript API in sass-spec. [package.csv](js-api/results/package.csv) says which ones the package passes, and [sass.csv](js-api/results/sass.csv) which ones `sass` does |
| [cli](cli) | 165 situations of the command, which cover all its 50 flags: exit codes, what it prints and the files it writes. [expected.json](cli/expected.json) has what `sass` does |
| [tools](tools) | Vite with a small project that has Bootstrap, a Vue component and own files: a build, and 12 edits on the dev server |
| [npm](npm) | 500 of the most used stylesheets on npm, from 74 packages |
| [engine](engine) | `probe.mjs`: options about messages, and errors. `measure.mjs`: times and memory |

What the package does differently is in [INTERNALS.md](../package/INTERNALS.md#differences-from-sass).

## Run them

Everything they fetch goes to `$PARITY_WORK`, or `~/.cache/sass-rs`. It takes about 1 GB. PACKAGE_DIR is a folder with a
package that has the API of `sass`, ours if it is missing. Those that time something take the lock that builds take too.

```bash
./setup.sh                                        # fetches sass-spec, `sass`, `sass-embedded` and Vite; first of all
../package/build.sh                               # builds the package; needs `rustup`
node js-api/run.mjs ../package [--failures]       # the tests of the API
node cli/run.mjs ../package/sass.js               # the situations of the command, for any program
node npm/run.mjs [PACKAGE_DIR]                    # the 500 stylesheets
node engine/probe.mjs [PACKAGE_DIR]
node tools/use.mjs sass FILE.tgz                  # Vite, with what npm installs from a file of `npm pack`
node tools/use.mjs --functions sass FILE.tgz      # the same with functions and `pkg:` URLs

lockf -k /tmp/grass-heavy.lock node engine/measure.mjs [--memory]
lockf -k /tmp/grass-heavy.lock node cli/times.mjs [PROGRAM...]
lockf -k /tmp/grass-heavy.lock node tools/use.mjs --times sass sass-embedded FILE.tgz
```
