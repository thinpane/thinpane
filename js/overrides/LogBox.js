// Shows no errors in the window. React Native's keeps them from the terminal, even
// when it has no window of its own to show them in.

const LogBox = {
  install() {},
  uninstall() {},
  isInstalled: () => false,
  ignoreLogs() {},
  ignoreAllLogs() {},
  clearAllLogs() {},
  addLog() {},
  addConsoleLog() {},
  addException() {},
};

export default LogBox;
