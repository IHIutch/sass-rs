// Our name and version are only in package.json, and that of Dart Sass only here.
const {name, version} = require('../package.json');

module.exports = {dartSass: '1.109.0', ours: `${name} ${version}`};
