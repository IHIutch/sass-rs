#!/usr/bin/env node
// The command `sass`.
const {UsageError, parse, usage} = require('./lib/command/options.cjs');

async function main() {
  const options = parse(process.argv.slice(2));
  if (options.version) {
    const {dartSass, ours} = require('./lib/version.cjs');
    return console.log(`${dartSass} compiled with ${ours}`);
  }
  if (options.interactive) return require('./lib/command/interactive.cjs').interact(options);
  options.check();
  if (options.watch) return require('./lib/command/watch.cjs').watch(options);
  await require('./lib/command/compile.cjs').compileAll(options, [...options.sources.values()], options.update);
}

main().catch(error => {
  if (error instanceof UsageError) {
    console.log(`${error.message}\n\n${usage()}`);
    process.exitCode = 64;
  } else {
    console.error(`Unexpected exception:\n${error?.stack ?? error}`);
    process.exitCode = 255;
  }
});
