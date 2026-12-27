// Times every project of projects.txt: CSS only, with warnings, and with warnings
// and a source map. Prints a table. Nothing else may run at the same time.
// usage: times.mjs [rounds] [project...]
import {execFileSync} from 'node:child_process';
import fs from 'node:fs';
import {fileURLToPath} from 'node:url';

const [rounds = '60', ...only] = process.argv.slice(2);
const here = name => fileURLToPath(new URL(name, import.meta.url));
const expected = here('../target/expected/');
const jobs = new Map(fs.readdirSync(expected).map(job => [fs.readFileSync(`${expected}${job}/job`, 'utf8').split('\n')[0], expected + job]));
const projects = fs.readFileSync(here('projects.txt'), 'utf8').split('\n').map(line => line.split(' ')[0])
  .filter(name => name && (!only.length || only.includes(name)));
const run = (what, project, rest, shift = 0) => execFileSync('lockf', ['-k', '/tmp/grass-heavy.lock', here('../target/release/compare'), what,
  '--job', jobs.get(`${project}, expanded`), ...rest], {encoding: 'utf8', env: {...process.env, SHIFT: 'x'.repeat(shift)}});
const median = list => {
  const sorted = [...list].sort((a, b) => a - b), half = sorted.length >> 1;
  return sorted.length % 2 ? sorted[half] : (sorted[half - 1] + sorted[half]) / 2;
};

console.log('| | | Median | p95 | M instructions | Memory (MiB) |\n|---|---|---:|---:|---:|---:|');
for (const [mode, title] of [['quiet', 'CSS only'], ['messages', 'with warnings'], ['map', 'with warnings and map']]) {
  projects.forEach((project, i) => {
    // The size of the environment decides where the stack starts, and that alone
    // can make a small project 8% slower. So the rounds run at five places.
    const texts = [0, 1, 2, 3, 4].map(i => run('time', project, ['--rounds', `${Math.ceil(rounds / 5)}`, '--mode', mode], i * 3100));
    const rows = texts.map(text => text.match(/median +([\d.]+) ms +p95 +([\d.]+) ms +([\d.]+) M/).slice(1).map(Number));
    const [time, p95, count] = [0, 1, 2].map(i => median(rows.map(row => row[i])));
    const memory = run('peak', project, ['--mode', mode]).match(/grew ([\d.]+)/)[1];
    console.log(`| ${i ? '' : title} | ${project} | ${time.toFixed(2)} ms | ${p95.toFixed(2)} ms | ${count.toFixed(1)} | ${(+memory).toFixed(1)} |`);
  });
}
