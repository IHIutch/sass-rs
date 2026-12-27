// Compiles 500 of the most used stylesheets on npm with `sass` and with a package, printed
// normally and compressed, and compares the CSS, source map, loaded files, errors and messages.
//   node run.mjs [PACKAGE_DIR]
// stylesheets.txt has them, by how often their packages were loaded in December 2026, and
// packages.json the versions. They go to PARITY_WORK, and none of their scripts run.
import {execFileSync, fork} from 'node:child_process';
import fs from 'node:fs';
import {createRequire} from 'node:module';
import os from 'node:os';
import path from 'node:path';

const here = import.meta.dirname;
const work = process.env.PARITY_WORK ?? path.join(os.homedir(), '.cache/sass-rs');
const folder = path.join(work, 'npm');
const [ours = path.join(here, '../../package'), worker] = process.argv.slice(2);
const workers = 6;

if (worker === undefined) {
  if (!fs.existsSync(path.join(folder, 'node_modules'))) {
    fs.mkdirSync(folder, {recursive: true});
    const dependencies = JSON.parse(fs.readFileSync(path.join(here, 'packages.json'), 'utf8'));
    fs.writeFileSync(path.join(folder, 'package.json'), JSON.stringify({private: true, dependencies}));
    const args = ['install', '--ignore-scripts', '--legacy-peer-deps', '--silent', '--no-audit', '--no-fund'];
    execFileSync('npm', args, {cwd: folder, stdio: 'inherit', shell: process.platform === 'win32'});
  }
  const counts = await Promise.all(
    Array.from({length: workers}, (_, i) => new Promise((resolve, reject) => {
      const child = fork(import.meta.filename, [path.resolve(ours), i]);
      let got;
      child.on('message', message => (got = message));
      child.on('exit', () => (got ? resolve(got) : reject(new Error('a process crashed'))));
    })),
  );
  const [same, all, messages] = [0, 1, 2].map(i => counts.reduce((sum, count) => sum + count[i], 0));
  console.log(`${same} of ${all} the same, with ${messages} messages`);
  process.exit(same === all && all === 1000 ? 0 : 1);
}

const require = createRequire(import.meta.url);
const [sass, mine] = [path.join(work, 'dart/node_modules/sass'), ours].map(name => require(name));
const root = path.join(fs.realpathSync(folder), 'node_modules');
function answer(compiler, file, own, style) {
  const said = [];
  const logger = {
    warn: (message, {deprecationType, stack, span}) => said.push([message, deprecationType?.id, stack, span?.start.line, span?.start.column]),
    debug: message => said.push([message]),
  };
  const options = {style, loadPaths: [own, root], sourceMap: true, sourceMapIncludeSources: true, verbose: true, logger};
  try {
    const {css, sourceMap, loadedUrls} = compiler.compile(file, options);
    return {css, 'source map': JSON.stringify(sourceMap), 'loaded files': loadedUrls.join('\n'), messages: JSON.stringify(said), count: said.length};
  } catch (error) {
    return {error: error.message, messages: JSON.stringify(said), count: said.length};
  }
}
const count = [0, 0, 0];
fs.readFileSync(path.join(here, 'stylesheets.txt'), 'utf8').trim().split('\n').forEach((name, i) => {
  if (i % workers !== +worker) return;
  const own = path.join(root, ...name.split('/').slice(0, name.startsWith('@') ? 2 : 1));
  for (const style of ['expanded', 'compressed']) {
    const [a, b] = [sass, mine].map(compiler => answer(compiler, path.join(root, name), own, style));
    const wrong = Object.keys({...a, ...b}).filter(key => a[key] !== b[key]);
    if (wrong.length > 0) console.log(`${name}, ${style}: ${wrong.join(', ')}`);
    count[0] += wrong.length === 0;
    count[1]++;
    count[2] += a.count;
  }
});
process.send(count);
