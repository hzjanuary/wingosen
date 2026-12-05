// A bare Electron window with one text field, to tell Electron's own input
// handling apart from the editors apps build on top of it.
// --ce gives a contenteditable div (chat apps) instead of a textarea.
const { app, BrowserWindow } = require('electron');

app.whenReady().then(() => {
  const win = new BrowserWindow({ width: 1200, height: 800 });
  win.removeMenu();
  win.loadFile('index.html', { query: { field: process.argv.includes('--ce') ? 'ce' : 'ta' } });
});
app.on('window-all-closed', () => app.quit());
