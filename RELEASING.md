# How to release

A tag such as `v0.1.1` releases that version. [The workflow](.github/workflows/package.yml) builds the package for all systems,
installs the packed file on each of them and runs the checks, and only then publishes exactly that file. Without a tag it
does everything but publish.

**Version numbers.** 0.1.0, 0.1.1 and so on, then 1.109.0. From then on the first two numbers are those of Dart Sass, and the last one is
100 times that of Dart Sass plus our own fixes: 1.109.1 is our first fix, and 1.109.100 is Dart Sass 1.109.1.

## A version

1. Set `version` in [package.json](package/package.json), commit it and push it to `main`.
2. Tag that commit, and watch the run, which takes about 20 minutes:

   ```bash
   git tag v0.1.1 && git push origin v0.1.1
   gh run watch "$(gh run list --workflow package.yml --limit 1 --json databaseId --jq '.[0].databaseId')"
   ```

3. Check what npm has now. This runs all checks with the file from npm:

   ```bash
   gh workflow run package.yml -f published=0.1.1
   ```

If a check fails, nothing is published. `gh run rerun RUN --failed` is for a runner that broke. After a fix in the code, delete the
tag (`git push --delete origin v0.1.1 && git tag -d v0.1.1`) and set it again.

After 1.109.0, npm refuses a version with a lower number, unless it gets a tag of its own (`--tag`).

## The first version

npm trusts a workflow only for a package that exists. So 0.1.0 goes there by hand, as the file that a run without a tag tested:

```bash
gh workflow run package.yml                       # and wait until it is done
gh run download RUN --name package --dir packed   # RUN is its number in `gh run list`
echo "sha512-$(openssl dgst -sha512 -binary packed/sass-rs-0.1.0.tgz | base64)"  # the job "pack" printed the same
npm login
npm publish ./packed/sass-rs-0.1.0.tgz --access public   # needs the `./`
npm view sass-rs@0.1.0 dist.integrity             # the same again
git tag v0.1.0 && git push origin v0.1.0          # its run finds the version on npm, and publishes nothing
```

Right before the second version, let npm trust the workflow. **npm drops this again if nothing is published within two days**:

```bash
npx npm@latest trust github sass-rs --file package.yml --repo IHIutch/sass-rs --allow-publish
```

Once that version is out, choose "Require two-factor authentication and disallow tokens" on npm, in the settings of the package under
"Publishing access". Then only this workflow or a person with the second factor can publish.

## Take a version back

Nobody can use the number of a version again, so the fix always gets a new one.

- **Within 72 hours**, if no other package on npm depends on it: `npm unpublish sass-rs@0.1.1`. New installs then get the version
  before it. Never unpublish the whole package: that blocks new versions for a day.
- **Otherwise** `npm deprecate sass-rs@0.1.1 "Wrong CSS with …, use 0.1.2"`. Whoever installs it sees that. It doesn't stop
  anyone from getting it, so release the fix, or first the old code again under a new number.

Those who have the bad version keep it until they update. They can go back to `sass` at any time:
[how](package/README.md#switch-and-switch-back).

## Follow a new Dart Sass

What Dart Sass does counts as correct, so the checks say what has to change.

1. **Set the pins** in [dart-sass.json](dart-sass.json): its version, the last commit of
   [sass-spec](https://github.com/sass/sass-spec/commits) before its release, and one of
   [sass/sass](https://github.com/sass/sass/commits) from the day after it, since the types there can come a few hours later. All 40
   characters of each.
2. **Copy what comes from it**, and store what it does now:

   ```bash
   parity/setup.sh
   package/copy-from-sass.sh             # the classes of values, the types, the text of --help and the number
   sass=${PARITY_WORK:-$HOME/.cache/sass-rs}/dart/node_modules/sass
   node parity/cli/run.mjs --save node $sass/sass.js
   node parity/js-api/run.mjs $sass --csv parity/js-api/results/sass.csv
   node engine/gates/answer.mjs          # our own cases of the engine
   git diff                              # says what is new; read the changelog of Dart Sass too
   ```

3. **See what fails:**

   ```bash
   package/build.sh
   engine/gates/corpus.sh corpus         # only if it isn't there
   engine/gates/all.sh "$PWD/corpus"     # sass-spec, the projects, the tests
   (cd package && npm pack)
   node package/test/installed.mjs package/sass-rs-*.tgz
   node parity/npm/run.mjs               # 500 stylesheets from npm
   ```

4. **Change the engine** until nothing fails. A new deprecation goes into [deprecated.rs](engine/src/values/deprecated.rs) and
   [deprecations.cjs](package/lib/deprecations.cjs). A new flag of the command goes into [options.cjs](package/lib/command/options.cjs), and into
   [cases.mjs](parity/cli/cases.mjs), which names flags without a case.
5. **Update the lists** of what passes: `engine/gates/spec.sh "" update`, and
   `node parity/js-api/run.mjs package --csv parity/js-api/results/package.csv`.
6. **Look for the old number** in texts: `git grep -nF 1.109.0`. Where it says when something was measured, it stays.
