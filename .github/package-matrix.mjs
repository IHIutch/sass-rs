// Manual runs can select test platforms by prefix. Every source build includes WebAssembly.
import {readFileSync} from 'node:fs';

const mac = 'macos-15-intel';
const linux = 'ubuntu-latest';
const arm = 'ubuntu-24.04-arm';
const windows = 'windows-latest';

// The Intel runner cross-compiles both macOS addons. Linux x64 also builds WebAssembly.
const builds = [
  {name: 'macos', runner: mac, targets: 'aarch64-apple-darwin,x86_64-apple-darwin'},
  {name: 'windows', runner: windows, targets: 'x86_64-pc-windows-msvc'},
  {
    name: 'linux-x64', runner: linux, processor: 'x86_64', targets: 'wasm32-unknown-unknown',
    gnu: 'quay.io/pypa/manylinux2014_x86_64@sha256:f81113e126974508e12937930bb5a5bcee46584068c63bad39b0c2f55b9ed302',
    musl: 'quay.io/pypa/musllinux_1_2_x86_64@sha256:5fdd4aec2d1a380ca260a4de3be54caefd5630548d7c1cf1fdeec3d9226d9d7e',
  },
  {
    name: 'linux-arm64', runner: arm, processor: 'aarch64',
    gnu: 'quay.io/pypa/manylinux2014_aarch64@sha256:e4d7d26b1d37a6b0d7a81375578c40f30caeed714f4c4e4ef0d2bce2468dc8db',
    musl: 'quay.io/pypa/musllinux_1_2_aarch64@sha256:7181a1cba349a129528a5c38e6a5444c433817d136af19be11bd634b7a2fbdf6',
  },
];

const debian = {
  oldest: 'node:20.19.0-bullseye@sha256:592d1ea2f45d8c96067f81d3a4a6f0d36349c5dab97c14357333e74bf31f1a7d',
  newest: 'node:26.15.1-bookworm@sha256:46b1474ea201f33d5e7e48161021d9951de265d886ec0e638ebfb430ac3e84be',
};
const alpine = {
  oldest: 'node:20.19.0-alpine@sha256:8bda036ddd59ea51a23bc1a1035d3b5c614e72c01366d989f4120e8adca196d4',
  newest: 'node:26.15.1-alpine@sha256:5f34ae846dc28d3666d2929d94301a3cf79ca946c36f467525ee869dfb171e33',
};

const tests = [
  {name: 'macos-arm64', runner: 'macos-15', processor: 'arm64', build: 'macos'},
  {name: 'macos-x64', runner: mac, processor: 'x64', build: 'macos'},
  {name: 'windows-x64', runner: windows, processor: 'x64', build: 'windows'},
  {name: 'linux-x64', runner: linux, ...debian, build: 'linux-x64'},
  {name: 'linux-x64-musl', runner: linux, ...alpine, build: 'linux-x64'},
  {name: 'linux-arm64', runner: arm, ...debian, build: 'linux-arm64'},
  {name: 'linux-arm64-musl', runner: arm, ...alpine, build: 'linux-arm64'},
  {name: 'linux-x64-wasm', runner: linux, processor: 'x64', wasm: '--wasm'},
  {name: 'windows-x64-wasm', runner: windows, processor: 'x64', wasm: '--wasm'},
  {name: 'linux-x64-engine', runner: linux, engine: true},
];

const {GITHUB_REF, ONLY = '', PUBLISHED} = process.env;
const {version} = JSON.parse(readFileSync('package/package.json', 'utf8'));
if (GITHUB_REF?.startsWith('refs/tags/') && GITHUB_REF !== `refs/tags/v${version}`) {
  throw new Error(`Expected tag v${version}, got ${GITHUB_REF}`);
}

const prefixes = ONLY.split(/[,\s]+/).filter(Boolean);
for (const prefix of prefixes) {
  if (!tests.some(test => test.name.startsWith(prefix))) throw new Error(`Unknown platform: ${prefix}`);
}
const selected = tests.filter(test => !prefixes.length || prefixes.some(prefix => test.name.startsWith(prefix)));
const required = new Set(['linux-x64', ...selected.map(test => test.build)]);
const jobs = PUBLISHED ? [] : builds.filter(build => required.has(build.name));
console.log(`builds=${JSON.stringify(jobs)}`);
console.log(`tests=${JSON.stringify(selected)}`);
