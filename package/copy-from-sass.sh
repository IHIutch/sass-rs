#!/bin/bash
# Copies what this package takes from Dart Sass, for the version in ../dart-sass.json:
# the classes of values from `sass-embedded`, and from `sass` the types and the text of
# `--help`. Both have the MIT license. Do this again for each new version, after
# ../parity/setup.sh, which fetches them:
#   ./copy-from-sass.sh
# It changes the few lines that can't stay, and fails if one of them isn't there any more.
set -e
from=${PARITY_WORK:-$HOME/.cache/sass-rs}/dart/node_modules
cd "$(dirname "$0")"
version=$(node -p 'require("../dart-sass.json").version')
for name in sass sass-embedded; do
  [ "$(node -p 'require(process.argv[1]).version' "$(cd "$from/$name" && pwd)/package.json")" = "$version" ] ||
    { echo "$from has another version of $name. Run ../parity/setup.sh"; exit 1; }
done

# The classes load two other files of `sass-embedded`: here one of our own.
rm -rf lib/value types
mkdir lib/value
for file in "$from"/sass-embedded/dist/lib/src/value/*.js; do
  sed -E 's#require\("\.\./(utils|deprecations)"\)#require("../for-values.cjs")#' "$file" > "lib/value/$(basename "$file")"
done
{ printf 'The files in this folder are those of sass-embedded %s. See ../../copy-from-sass.sh.\n\n' "$version"; cat "$from/sass-embedded/LICENSE"; } > lib/value/LICENSE

cp -R "$from/sass/types" types
rm -r types/legacy
{ printf 'The types are those of Dart Sass %s, without what this package lacks.\n\n' "$version"; echo "$(sed '/^-----/,$d' "$from/sass/LICENSE")"; } > types/LICENSE

# The first two lines are only for `--help`, and not for an error.
node "$from/sass/sass.js" --help | tail -n +3 > lib/command/usage.txt

node - "$version" <<'E2'
const fs = require('node:fs');
function change(file, old, text) {
  const all = fs.readFileSync(file, 'utf8');
  if (all.split(old).length !== 2) throw new Error(`${file} needs another change than before: look for ${old}`);
  fs.writeFileSync(file, all.replace(old, () => text));
}
// `change({alpha: 0.5})` of a color warned that it names a channel of another space.
change(
  'lib/value/color.js',
  /if \(space !== this\.space\)(?=\n *emitColor4ApiChangeSpaceDeprecation\(\);)/,
  'if (space && space !== this.space)',
);
// `new SassFunction()` is missing here.
change(
  'types/value/function.d.ts',
  /  \/\*\*(?:(?!\*\/)[^])*\*\/\s*constructor\([^)]*\)[^;]*;/,
  '  /** Only Sass can make one: this compiler has no functions made in JavaScript. */\n  private constructor();',
);
// So are `render` and all that belongs to it.
change('types/index.d.ts', /\/\/ Legacy APIs\n(?:export [^;]*;\n)+\n/, '');
// The types of a package that this one doesn't need.
change('types/compile.d.ts', "import {RawSourceMap} from 'source-map-js';\n\n", '');
change(
  'types/compile.d.ts',
  "from './options';\n",
  `from './options';

/** The one of the package \`source-map-js\`. */
interface RawSourceMap {
  file?: string;
  sourceRoot?: string;
  version: string;
  sources: string[];
  names: string[];
  sourcesContent?: string[];
  mappings: string;
}
`,
);
change('lib/version.cjs', /dartSass: '[^']*'/, `dartSass: '${process.argv[2]}'`);
change('package.json', /command of Dart Sass \d+\.\d+\.\d+/, `command of Dart Sass ${process.argv[2]}`);
E2
