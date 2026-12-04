"""The places the kit types into: how to open each one, focus its text field
and empty it. `ready()` returns only when the field's process has the keys."""
import time

from vm import click, foreground, gput, key, maximize, u

PAGE = r'C:\t\p.html'
PAGE_HTML = (b'<!doctype html><meta charset="utf-8"><title>probe</title>'
             b'<textarea id="t" style="width:90vw;height:60vh;font:24px Arial" autofocus></textarea>')
VSCODE = r'C:\Program Files\Microsoft VS Code\Code.exe'
NPP_CONFIG = ('<?xml version="1.0" encoding="UTF-8" ?><NotepadPlus><GUIConfigs>'
              '<GUIConfig name="Caret" width="1" blinkRate="0" /></GUIConfigs></NotepadPlus>')
# Settings that keep VS Code's own animations out of the measured band.
VSCODE_SETTINGS = ('{"editor.cursorBlinking":"solid","editor.quickSuggestions":{"other":false},'
                   '"editor.wordBasedSuggestions":"off","editor.suggestOnTriggerCharacters":false,'
                   '"workbench.startupEditor":"none","editor.fontSize":20,"window.restoreWindows":"none",'
                   '"chat.disableAIFeatures":true%s}')


def _vscode(extra=''):
    return (r"New-Item -Force -ItemType Directory $env:APPDATA\Code\User | Out-Null; "
            r"Set-Content $env:APPDATA\Code\User\settings.json '" + VSCODE_SETTINGS % extra + r"'; "
            r'Set-Content C:\t\v.txt ""; Start-Process "' + VSCODE +
            r'" "--disable-workspace-trust --disable-extensions C:\t\v.txt"')


class App:
    def __init__(self, name, proc, launch, wait, prep=None, field=(0.35, 0.3), addr=False):
        self.name, self.proc, self.launch, self.wait = name, proc, launch, wait
        self.prep, self.field, self.addr = prep, field, addr


def _vscode_prep():
    # First start shows a sign-in dialog; Escape closes it.
    key('ESC')
    time.sleep(0.5)
    key('ESC')
    time.sleep(0.5)


APPS = {a.name: a for a in [
    App('notepad', 'Notepad', 'Start-Process notepad.exe', 4),
    # Notepad++ blinks its caret on its own timer; a config with only the caret
    # entry turns that off (the rest falls back to defaults).
    App('npp', 'notepad++',
        r"New-Item -Force -ItemType Directory $env:APPDATA\Notepad++ | Out-Null; "
        r"Set-Content $env:APPDATA\Notepad++\config.xml '" + NPP_CONFIG + r"'; "
        r"Start-Process 'C:\Program Files\Notepad++\notepad++.exe' '-multiInst -nosession -notabbar'", 5),
    App('vscode', 'Code', _vscode(), 12, prep=_vscode_prep),
    # The editor's older input path: a hidden textarea instead of EditContext.
    App('vscodeta', 'Code', _vscode(',"editor.editContext":false,"editor.experimentalEditContextEnabled":false'), 12, prep=_vscode_prep),
    App('edgeweb', 'msedge', r"Start-Process msedge.exe '--no-first-run --start-maximized file:///C:/t/p.html'", 5),
    App('edgeaddr', 'msedge', r"Start-Process msedge.exe '--no-first-run --start-maximized file:///C:/t/p.html'", 5, addr=True),
    App('chrome', 'chrome', r"Start-Process 'C:\Program Files\Google\Chrome\Application\chrome.exe' "
        r"'--no-first-run --no-default-browser-check --start-maximized file:///C:/t/p.html'", 12),
    App('wpf', 'wpfprobe', r'Start-Process C:\t\wpfprobe.exe', 4),
]}

ALL_PROCS = 'Notepad,notepad++,Code,msedge,chrome,wpfprobe'


def kill_all():
    u(r'Get-Process %s -ea 0 | Stop-Process -Force -ea 0' % ALL_PROCS)
    time.sleep(1.5)


def clear(app):
    if app.addr:
        key('CTRL', 'l')
        time.sleep(0.4)
    key('CTRL', 'a')
    time.sleep(0.15)
    key('BS')
    time.sleep(0.3)


def ready(name):
    """Open the app maximized, click into its field and check it has the keys."""
    app = APPS[name]
    kill_all()
    if 'p.html' in app.launch:
        gput(PAGE, PAGE_HTML)
    u(app.launch)
    time.sleep(app.wait)
    maximize(app.proc)
    time.sleep(0.8)
    if app.prep:
        app.prep()
    click(*app.field)
    time.sleep(0.3)
    fg = foreground()
    if fg != app.proc:
        raise RuntimeError(f'{name}: keys go to {fg!r}, not {app.proc!r}')
    clear(app)
    return app
