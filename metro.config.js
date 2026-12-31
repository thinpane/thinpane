// Lets the apps in this repository import our packages, which aren't in their `node_modules`.
module.exports = {
  resolver: {
    extraNodeModules: {
      thinpane: __dirname,
      '@thinpane/file-system': `${__dirname}/packages/file-system`,
      '@thinpane/secure-store': `${__dirname}/packages/secure-store`,
    },
  },
};
