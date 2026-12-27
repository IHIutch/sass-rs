// Refresh the notices in THIRD-PARTY-NOTICES.md after changing Cargo.lock, Rust or Dart Sass.
// Run node licenses.mjs --check to verify them without writing.
// Needs the pinned Rust with its documentation (`rustup component add rust-docs`).
import {execFileSync} from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

const here = import.meta.dirname;
const file = path.join(here, '../THIRD-PARTY-NOTICES.md');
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
const problems = [];
const details = [];

function part(name, version, license, texts, url) {
  const {owners, others} = split(texts);
  if (!texts.length) problems.push(`${name} has no license text`);
  const label = version ? `${name} ${version}` : name;
  for (const text of others) {
    details.push(['<details>', `<summary>${label} notices</summary>`, '', '```text', text, '```', '', '</details>'].join('\n'));
  }
  const terms = /\bMIT\b/.test(license) ? 'MIT' : license;
  const credits = owners.map(line => line.replace(/([<>])/g, '\\$1')).join(', ');
  return `- [${label}](${url}) (${terms})${credits ? ' ' + credits : ''}`;
}

function crate([name, version, license]) {
  const pkg = packages.find(pkg => pkg.name === name && pkg.version === version);
  const root = path.dirname(pkg.manifest_path);
  const texts = withoutText[name] ? [withoutText[name]] : fs.readdirSync(root).filter(chosen).map(file => read(root, file));
  if (name === 'libmimalloc-sys') texts.push(read(root, 'c_src/mimalloc/v2/LICENSE'), read(root, 'c_src/mimalloc/v3/LICENSE'));
  if (!/\b(MIT|ISC)\b/.test(license)) problems.push(`${name} has the license ${license}`);
  return part(name, version, license, texts, pkg.repository ?? `https://docs.rs/${name}/${version}/`);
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
  // libm offers MIT for the whole library. Keep the upstream attributions after the alternative terms.
  if (name === 'libm') {
    const start = texts[0].indexOf('This Rust library contains the following copyrights:');
    if (start < 0 || !texts[0].trimStart().startsWith('rust-lang/libm as a whole is available for use under the MIT license:')) {
      problems.push('Review the updated libm notices.');
    } else {
      texts[0] = texts[0].slice(start);
    }
  }
  return part(name, '', license, texts, `https://docs.rs/${name}/`);
}

const dartSass = /^Copyright.*/m.exec(read(here, 'types/LICENSE'))[0];
const embedded = /^Copyright.*/m.exec(read(here, 'lib/value/LICENSE'))[0];
if (!isMit(read(here, 'types/LICENSE')) || !isMit(read(here, 'lib/value/LICENSE'))) problems.push('Dart Sass has another license');
if (!isMit(read(here, '../LICENSE.md').replace(/^# /, ''))) problems.push('Review the project MIT license.');
const libraries = [...new Map([...native, ...wasm]).values()].sort(([a], [b]) => a.localeCompare(b, 'en'));
const standard = inRust.map(inStandardLibrary);
const unicode = read(documents, 'licenses/Unicode-3.0.txt').replace('<year> <owner>', '1991-2024 Unicode, Inc.');
const text = `# Third-party notices

The [MIT license](LICENSE.md) applies to components marked MIT.

## Sass

- [Dart Sass](https://github.com/sass/dart-sass) (MIT) ${dartSass}
- [sass-embedded](https://github.com/sass/embedded-host-node) (MIT) ${embedded}

## Rust dependencies

${libraries.map(crate).join('\n')}

The Windows addon also includes the [Microsoft C runtime](https://learn.microsoft.com/en-us/cpp/c-runtime-library/).

## Rust standard library

- [Rust ${rust}](https://github.com/rust-lang/rust) (MIT) Copyright (c) The Rust Project Contributors
- [LLVM](https://github.com/llvm/llvm-project) ([Apache-2.0 WITH LLVM-exception](https://llvm.org/LICENSE.txt)) Copyright (c) 2003-2019 University of Illinois at Urbana-Champaign.
- [addr2line](https://github.com/gimli-rs/addr2line) (MIT) Copyright (c) 2016-2018 The gimli Developers
${standard.join('\n')}
${part('Unicode tables', '', 'Unicode-3.0', [unicode], 'https://www.unicode.org/ucd/')}

${details.join('\n\n')}
`;
if (problems.length > 0) {
  console.error(problems.join('\n'));
  process.exit(1);
}
if (!process.argv.includes('--check')) fs.writeFileSync(file, text);
else if (!fs.existsSync(file) || read(file) !== text) {
  console.error('THIRD-PARTY-NOTICES.md is out of date. Run node package/licenses.mjs from the repository root.');
  process.exit(1);
}
