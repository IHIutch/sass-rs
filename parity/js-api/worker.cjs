// Run one sass-spec JavaScript API test file for run.mjs. Emit one JSON record per test
// with its result and the package exports and options it used.
const fs = require('fs');
const path = require('path');
const [suite, packageLink, file, out] = process.argv.slice(2);
process.chdir(suite);
const from = require('module').createRequire(path.join(suite, 'x.js'));
process.env.TS_NODE_TRANSPILE_ONLY = '1';
from('ts-node/register');

const used = new Set();
global.__sassUsed = name => used.add(name);

const lines = [];
const note = line => lines.push(JSON.stringify({file, ...line}));
const Jasmine = from('jasmine');
const jasmine = new Jasmine({projectBaseDir: suite});
jasmine.loadConfig({
  spec_dir: 'js-api-spec',
  spec_files: [file],
  helpers: ['../node_modules/jasmine-expect/index.js', 'setup.ts'],
  random: false,
});
jasmine.clearReporters();
// What a test shares with the others of its `describe`, which ran before.
const loading = [];
jasmine.addReporter({
  jasmineStarted() {
    loading.push(...used);
  },
  specStarted() {
    used.clear();
  },
  specDone(spec) {
    note({name: spec.fullName, status: spec.status, used: [...used], error: spec.failedExpectations[0]?.message});
  },
  jasmineDone(all) {
    const failed = all.failedExpectations.map(e => e.message);
    note({loading, failedToLoad: failed.length > 0 ? failed[0] : undefined});
    fs.writeFileSync(out, lines.join('\n'));
  },
});
jasmine.exitOnCompletion = true;
void jasmine.execute();
