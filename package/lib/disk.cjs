// Files for the engine in WebAssembly, which has none of its own. Its paths look like
// those of URLs on all systems: `/C:/a` is `C:\a`.
const fs = require('node:fs');
const path = require('node:path');

const isWindows = process.platform === 'win32';

/** A path as the engine has it. */
const inside = file => (isWindows ? `/${path.resolve(file).replaceAll('\\', '/')}` : file);
/** The same for the system. `C:` alone would be the current directory of that drive. */
const outside = file => (isWindows ? file.replace(/^\/(?=[a-z]:)/i, '').replace(/^[a-z]:$/i, '$&/').replaceAll('/', '\\') : file);

/** What there is at a path, or nothing if the system doesn't say, as in a folder that can't be read. */
const kind = file => {
  try {
    return fs.statSync(outside(file), {throwIfNoEntry: false});
  } catch {
    return undefined;
  }
};

const drives = Array.from({length: 26}, (_, i) => [`${String.fromCharCode(65 + i)}:`, false]);

/** What the engine can ask. */
const questions = {
  /** The names in a directory, and whether each is a file, or null for what else there is. */
  names(directory) {
    if (isWindows && directory === '/') return drives;
    try {
      const all = fs.readdirSync(outside(directory), {withFileTypes: true});
      return all.map(one => [one.name, one.isFile() || (one.isDirectory() ? false : null)]);
    } catch (error) {
      return error.code === 'ENOENT' ? [] : null;
    }
  },
  /** The name of a file that Windows also has a short one for, such as `PROGRA~1`. */
  longName(file) {
    try {
      return isWindows ? path.basename(fs.realpathSync.native(outside(file))) : null;
    } catch {
      return null;
    }
  },
  isFile: file => kind(file)?.isFile() ?? false,
  isDirectory: file => kind(file)?.isDirectory() ?? false,
  /** An error, or the text with a character of its own for what is not UTF-8. */
  read(file) {
    try {
      return [null, fs.readFileSync(outside(file), 'utf8')];
    } catch (error) {
      return [error.message.replace(/^\w+: |, \w+( '.*')?$/gs, ''), null];
    }
  },
  directory: () => inside(process.cwd()),
};

module.exports = {
  isWindows,
  /** Whether names that differ in upper and lower case mean the same file. */
  isBlind: isWindows || process.platform === 'darwin',
  inside,
  answer: (question, file) => questions[question](file),
};
