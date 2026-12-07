const path = require('path');
const { getDefaultConfig } = require('expo/metro-config');

const config = getDefaultConfig(__dirname);
// the shared self-test lives next to this app, in ../selftest
config.watchFolders = [path.resolve(__dirname, '../selftest')];

module.exports = config;
