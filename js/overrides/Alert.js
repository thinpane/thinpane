// Shows no dialogs yet, and says so.

function report(title) {
  console.error(`Alerts aren't supported yet, so this one isn't shown: ${title ?? ''}`);
}

export default class Alert {
  static alert(title) {
    report(title);
  }

  static prompt(title) {
    report(title);
  }
}
