// Publishes the packed package to a registry on this computer, as 0.1.0 and with the number
// of Dart Sass, and installs it from there into empty projects with Vite, as people do:
//   node test/registry.mjs TOOLS PACKAGE.tgz
// TOOLS is a directory outside of the repository after `npm install verdaccio@7.2.0 pnpm@12 yarn@1
// @yarnpkg/cli-dist@4` in it. Nothing leaves the computer: npm gets settings of its own here,
// which only know this registry.
import {execFile, spawn} from 'node:child_process';
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import {promisify} from 'node:util';

const [tools, packed] = process.argv.slice(2).map(name => path.resolve(name));
const dartSass = JSON.parse(fs.readFileSync(path.join(import.meta.dirname, '../../dart-sass.json'), 'utf8')).version;
const root = path.join(tools, 'registry');
const port = 4873;
const url = `http://localhost:${port}/`;
fs.rmSync(root, {recursive: true, force: true});
fs.mkdirSync(root, {recursive: true});

function write(folder, files) {
  for (const [name, text] of Object.entries(files)) {
    fs.mkdirSync(path.dirname(path.join(folder, name)), {recursive: true});
    fs.writeFileSync(path.join(folder, name), typeof text === 'string' ? text : JSON.stringify(text, null, 2));
  }
}
write(root, {
  'config.yaml': `storage: ./storage
auth: {htpasswd: {file: ./htpasswd}}
uplinks: {npmjs: {url: 'https://registry.npmjs.org/', maxage: 1h}}
packages:
  sass-rs: {access: $all, publish: $authenticated, unpublish: $authenticated}
  '**': {access: $all, proxy: npmjs}
log: {type: stdout, level: error}
`,
  npmrc: `registry=${url}\n`,
});
const env = {
  PATH: process.env.PATH,
  HOME: root,
  npm_config_userconfig: path.join(root, 'npmrc'),
  npm_config_globalconfig: path.join(root, 'none'),
  npm_config_registry: url,
  npm_config_cache: path.join(root, 'cache'),
  YARN_NPM_REGISTRY_SERVER: url,
  YARN_UNSAFE_HTTP_WHITELIST: 'localhost',
  YARN_ENABLE_TELEMETRY: '0',
  // Yarn 4 refuses what is younger than a day.
  YARN_NPM_MINIMAL_AGE_GATE: '0',
  CI: '1',
  NO_COLOR: '1',
};
const run = async (cwd, program, ...args) => {
  const done = promisify(execFile)(program, args, {cwd, env, maxBuffer: 2 ** 28});
  return done.then(({stdout}) => stdout).catch(error => Promise.reject(new Error(`${error.stdout}${error.stderr}`)));
};
const bin = name => path.join(tools, 'node_modules', name);

const server = spawn(process.execPath, [bin('verdaccio/bin/verdaccio'), '--config', path.join(root, 'config.yaml'), '--listen', String(port)], {cwd: root, env, stdio: 'inherit'});
process.on('exit', () => server.kill());
while (!(await fetch(url).then(answer => answer.ok, () => false))) await new Promise(resolve => setTimeout(resolve, 100));

// Someone who may publish there.
const answer = await fetch(`${url}-/user/org.couchdb.user:test`, {
  method: 'PUT',
  headers: {'content-type': 'application/json'},
  body: JSON.stringify({name: 'test', password: 'test-only', type: 'user'}),
});
const {token} = await answer.json();
fs.appendFileSync(path.join(root, 'npmrc'), `//localhost:${port}/:_authToken=${token}\n`);

/** The same package with another number. */
async function numbered(version) {
  const folder = path.join(root, `as-${version}`);
  fs.mkdirSync(folder);
  await run(folder, 'tar', '-xzf', packed);
  const file = path.join(folder, 'package/package.json');
  fs.writeFileSync(file, fs.readFileSync(file, 'utf8').replace(/"version": "[^"]*"/, `"version": "${version}"`));
  await run(folder, 'npm', 'pack', './package', '--silent');
  return path.join(folder, `sass-rs-${version}.tgz`);
}
const own = JSON.parse(await run(root, 'tar', '-xzOf', packed, 'package/package.json')).version;
for (const file of [packed, await numbered(dartSass)]) await run(root, 'npm', 'publish', file, '--registry', url);
// npm must get back what it was given.
const same = Buffer.from(await (await fetch(`${url}sass-rs/-/sass-rs-${own}.tgz`)).arrayBuffer()).equals(fs.readFileSync(packed));
console.log(`${same ? 'ok   ' : 'WRONG'} the registry gives the packed file byte for byte`);
if (!same) process.exitCode = 1;

const files = {
  'index.html': '<!doctype html><link rel="stylesheet" href="/style.scss"><script type="module" src="/main.js"></script>',
  'main.js': "import './other.scss';",
  '_theme.scss': '$main: #0b57d0 !default;\n@mixin card($pad: 1rem) { padding: $pad; &:hover { color: $main; } }',
  'style.scss': "@use 'sass:color';\n@use 'sass:math';\n@use 'theme' with ($main: #345);\n.card { @include theme.card(math.div(10px, 3)); border: 1px solid color.scale(theme.$main, $lightness: 20%); }",
  'other.scss': "@use 'theme';\n@each $n in 1, 2, 3 { .m-#{$n} { margin: $n * 4px; @extend %all; } }\n%all { @include theme.card; }",
};
const vite = '8.4.6';
const managers = {
  npm: ['npm', 'install', '--no-audit', '--no-fund'],
  pnpm: [process.execPath, bin('pnpm/bin/pnpm.mjs'), 'install', '--no-frozen-lockfile'],
  'yarn 1': [process.execPath, bin('yarn/bin/yarn.js'), 'install', '--no-lockfile', '--cache-folder', '.yarn-cache'],
  'yarn 4': [process.execPath, bin('@yarnpkg/cli-dist/bin/yarn.js'), 'install', '--no-immutable'],
};
let count = 0;
async function project(name, manager, sass, more) {
  const folder = path.join(root, `project-${count++}`);
  write(folder, {...files, 'package.json': {private: true, type: 'module', devDependencies: {vite, sass}, ...more}});
  if (manager === 'yarn 4') write(folder, {'.yarnrc.yml': 'nodeLinker: node-modules\n', 'yarn.lock': ''});
  const result = {name, refused: null, css: null};
  const [program, ...args] = managers[manager];
  try {
    await run(folder, program, ...args);
  } catch (error) {
    return {...result, refused: String(error.message)};
  }
  const installed = JSON.parse(fs.readFileSync(path.join(folder, 'node_modules/sass/package.json'), 'utf8'));
  await run(folder, process.execPath, 'node_modules/vite/bin/vite.js', 'build', '--logLevel', 'warn');
  const assets = path.join(folder, 'dist/assets');
  result.css = fs.readdirSync(assets).filter(file => file.endsWith('.css')).map(file => file + fs.readFileSync(path.join(assets, file), 'utf8')).join('\n');
  return {...result, installed: `${installed.name} ${installed.version}`};
}
const override = {overrides: {vite: {sass: '$sass'}}};
const first = await project('sass', 'npm', dartSass);
if (!first.css) throw new Error(first.refused);
const ours = `npm:sass-rs@${own.startsWith('0.') ? `^${own}` : own}`;
const full = `npm:sass-rs@^${dartSass}`;
const all = await Promise.all([
  project(`npm, ${own} without an override`, 'npm', ours).then(result => ({...result, isRefused: own.startsWith('0.')})),
  project(`npm, ${own} with the override`, 'npm', ours, override),
  ...['pnpm', 'yarn 1', 'yarn 4'].map(manager => project(`${manager}, ${own}`, manager, ours)),
  ...Object.keys(managers).map(manager => project(`${manager}, ${dartSass}`, manager, full)),
]);
for (const {name, refused, css, installed, isRefused} of all) {
  const isRight = isRefused ? /ERESOLVE/.test(refused) : css === first.css && installed.startsWith('sass-rs ');
  if (!isRight) process.exitCode = 1;
  console.log(`${isRight ? 'ok   ' : 'WRONG'} ${name}: ${refused ? (isRefused ? 'refused' : refused) : `${installed}, ${css === first.css ? 'the CSS of sass' : 'other CSS'}`}`);
}
server.kill();
if (process.exitCode !== 1 && !process.env.KEEP) fs.rmSync(root, {recursive: true, force: true});
