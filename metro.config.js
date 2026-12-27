// Lets the apps in this repository import `thinpane`, which isn't in their `node_modules`.
module.exports = {resolver: {extraNodeModules: {thinpane: __dirname}}};
