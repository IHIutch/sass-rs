// Writes THIRD-PARTY-LICENSES.md, which npm packs too: every part of the package that is not
// ours, with its license.
//   node licenses.mjs           writes it, after a change of Cargo.lock, Rust or Dart Sass
//   node licenses.mjs --check   only says whether it is still right
// Needs the pinned Rust with its documentation (`rustup component add rust-docs`).
import {execFileSync} from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

const here = import.meta.dirname;
const file = path.join(here, 'THIRD-PARTY-LICENSES.md');
const run = (program, ...args) => execFileSync(program, args, {cwd: path.join(here, 'native'), encoding: 'utf8', maxBuffer: 2 ** 28});
const read = (...names) => fs.readFileSync(path.join(...names), 'utf8');
const rust = run('rustc', '-V').split(' ')[1];
const documents = path.join(run('rustc', '--print', 'sysroot').trim(), 'share/doc/rust');

const words = text => text.toLowerCase().replace(/[^a-z0-9]+/g, ' ').trim();
const mit = read(documents, 'licenses/MIT.txt').split(/\n\s*\n/).filter(part => !/^(MIT License|Copyright)/.test(part)).join('\n\n').trim();
/** Whether a text is only the MIT license, after a title and who has the rights. */
const isMit = text => words(text).endsWith(words(mit)) && words(text).length < words(mit).length + 200;

/** What a license text says about who has the rights, and the rest if it isn't the MIT license. */
function split(texts) {
  const owners = new Set();
  const others = [];
  for (const text of texts) {
    if (!isMit(text)) others.push(text.trim());
    else for (const [line] of text.matchAll(/^[ \t]*Copyright .*/gim)) owners.add(line.trim());
  }
  return {owners: [...owners], others};
}

// NAPI-RS has its license only in its repository.
const napi = 'Copyright (c) 2020-present LongYinan\nCopyright (c) 2018 GitHub\n\n' + mit;
const withoutText = {'napi': napi, 'napi-sys': napi};
/** Of several licenses to choose from, we choose MIT. */
const chosen = name => /^licen[sc]e[-_]?mit|^licen[sc]e(\.txt|\.md)?$/i.test(name);

const targets = ['aarch64-apple-darwin', 'x86_64-apple-darwin', 'x86_64-unknown-linux-gnu', 'aarch64-unknown-linux-gnu', 'x86_64-unknown-linux-musl', 'aarch64-unknown-linux-musl', 'x86_64-pc-windows-msvc'];
/** The names and versions of the crates that end up in a file. */
const crates = target =>
  run('cargo', 'tree', '--locked', '--target', target, '-e', 'normal,no-proc-macro', '--prefix', 'none', '--format', '{p}|{l}')
    .split('\n')
    .filter(line => line && !line.includes('('))
    .map(line => line.replace(' v', '|').replace(/ \(\*\)$/, '').split('|'));
const wasm = new Map(crates('wasm32-unknown-unknown').map(all => [all[0], all]));
const native = new Map(targets.flatMap(crates).map(all => [all[0], all]));

const packages = JSON.parse(run('cargo', 'metadata', '--locked', '--format-version', '1')).packages;
function folder(name, version) {
  return path.dirname(packages.find(all => all.name === name && all.version === version).manifest_path);
}

const problems = [];
function part(name, version, license, texts, where) {
  const {owners, others} = split(texts);
  if (texts.length === 0) problems.push(`${name} has no license text`);
  const says = [`**${name}** ${version} (${license})${where ? `, ${where}` : ''}`, ...owners.map(line => `  - ${line.replace(/([<>])/g, '\\$1')}`)];
  for (const text of others) says.push('', text.replace(/^/gm, '      ').replace(/ +$/gm, ''), '');
  return `- ${says.join('\n')}`;
}

function crate([name, version, license]) {
  const root = folder(name, version);
  const texts = withoutText[name] ? [withoutText[name]] : fs.readdirSync(root).filter(chosen).map(file => read(root, file));
  if (name === 'libmimalloc-sys') texts.push(read(root, 'c_src/mimalloc/v2/LICENSE'), read(root, 'c_src/mimalloc/v3/LICENSE'));
  if (!/\b(MIT|ISC)\b/.test(license)) problems.push(`${name} has the license ${license}`);
  const where = !wasm.has(name) ? 'only in the addons' : !native.has(name) ? 'only in the WebAssembly' : '';
  return part(name, version, license, texts, where);
}

// What Rust's standard library contains for our systems. `addr2line` is missing in its list.
const inRust = ['adler2', 'cfg-if', 'dlmalloc', 'gimli', 'hashbrown', 'libc', 'libm', 'memchr', 'miniz_oxide', 'object', 'rustc-demangle'];
const unescape = text => text.replace(/&#(\d+);/g, (_, code) => String.fromCharCode(code)).replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"').replace(/&amp;/g, '&');
const ofRust = read(documents, 'COPYRIGHT-library.html').split('<h3>📦 ').slice(1);
function inStandardLibrary(name) {
  // Those for the tests of Rust come in other versions. The text is the same.
  const text = ofRust.findLast(text => text.replace(/<[^]*/, '').replace(/-\d+\.\d.*/, '') === name);
  if (!text) return problems.push(`Rust has no ${name}`);
  const license = unescape(/License:<\/b>([^<]*)/.exec(text)[1].trim());
  const texts = [...text.matchAll(/<summary><code>([^<]*)<\/code><\/summary>\s*<pre>([^]*?)<\/pre>/g)].filter(([, file]) => chosen(file)).map(all => unescape(all[2]));
  return part(name, '', license, texts, '').replace('**  (', '** (');
}

const dartSass = /^Copyright.*/m.exec(read(here, 'types/LICENSE'))[0];
const embedded = /^Copyright.*/m.exec(read(here, 'lib/value/LICENSE'))[0];
if (!isMit(read(here, 'types/LICENSE')) || !isMit(read(here, 'lib/value/LICENSE'))) problems.push('Dart Sass has another license');
const text = `<!-- Written by licenses.mjs. -->
# Parts by others

This package contains the following parts that are not ours. All but those with a text of their own here
have the MIT license, which stands [at the end](#the-mit-license). Where a part offers a choice of licenses, we chose that one.
What npm installs next to this package, such as \`immutable\`, brings its own license.

## From Dart Sass

- **Dart Sass** (MIT): the files in \`types\`, the help text of the command, and the words of errors and warnings
  - ${dartSass}
- **sass-embedded** (MIT): the files in \`lib/value\`
  - ${embedded}

## Rust libraries in the addons and in the WebAssembly

${[...new Map([...native, ...wasm]).values()].sort(([a], [b]) => (a < b ? -1 : 1)).map(crate).join('\n')}

## Rust's standard library

- **Rust** ${rust} (MIT OR Apache-2.0)
  - Copyright (c) The Rust Project Contributors
  - The memory functions and arithmetic in \`compiler_builtins\` come partly from LLVM (Apache-2.0 WITH LLVM-exception),
    Copyright (c) 2003-2019 University of Illinois at Urbana-Champaign. The exception allows compiled code without that text.
- **addr2line** (Apache-2.0 OR MIT)
  - Copyright (c) 2016-2018 The gimli Developers
${inRust.map(inStandardLibrary).join('\n')}
- **Tables of Unicode** (Unicode-3.0)

${read(documents, 'licenses/Unicode-3.0.txt').replace('<year> <owner>', '1991-2024 Unicode, Inc.').trim().replace(/^/gm, '      ').replace(/ +$/gm, '')}

The addon for Windows also contains the C library of Microsoft, as every program does that brings it along.

## The MIT license

${mit.replace(/^/gm, '> ').replace(/ +$/gm, '')}
`;
if (problems.length > 0) {
  console.error(problems.join('\n'));
  process.exit(1);
}
if (!process.argv.includes('--check')) fs.writeFileSync(file, text);
else if (!fs.existsSync(file) || read(file) !== text) {
  console.error('THIRD-PARTY-LICENSES.md is not up to date: run node licenses.mjs');
  process.exit(1);
}
