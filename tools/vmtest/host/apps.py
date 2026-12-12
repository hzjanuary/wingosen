"""The places the kit types into: how to open each one, focus its text field
and empty it. `ready()` returns only when the field's process has the keys."""
import time
from pathlib import Path

from vm import click, foreground, gput, key, maximize, read_all, u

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
    def __init__(self, name, proc, launch, wait, prep=None, field=(0.35, 0.3), addr=False, setup=None,
                 whole_change=False, read=None, clear=None):
        self.name, self.proc, self.launch, self.wait = name, proc, launch, wait
        # Fields that Ctrl+A, Ctrl+C cannot read or Ctrl+A, Backspace cannot
        # empty (a spreadsheet cell) bring their own.
        self.read, self.clear = read, clear
        self.prep, self.field, self.addr = prep, field, addr
        # Latency watches every area that typing changes, not only the top one:
        # a sheet shows the text in the formula bar and in the cell.
        self.whole_change = whole_change
        # Host-side step before launch, e.g. copying files into the VM.
        self.setup = setup


ELECTRON_APP = Path(__file__).resolve().parent.parent / 'electron-app'
JAVA_PROBE = Path(__file__).resolve().parent.parent / 'java-probe' / 'SwingProbe.java'


def _put_java_probe():
    gput(r'C:\t\SwingProbe.java', JAVA_PROBE.read_bytes())


def _swing(kind):
    # A JDK unpacked to C:\t\jdk runs the probe straight from source.
    return App('swing' + kind, 'javaw', r"Start-Process C:\t\jdk\bin\javaw.exe 'C:\t\SwingProbe.java %s'" % kind, 6,
               setup=_put_java_probe)


# Caret blinking, smooth caret movement and animated scrolling show up as
# screen changes in latency runs.
IDEA_EDITOR = ('<application><component name="EditorSettings">'
               '<option name="IS_CARET_BLINKING" value="false" />'
               '<option name="IS_SMOOTH_CARET_BLINKING" value="false" />'
               '<option name="IS_SMOOTH_CARET_MOVEMENT" value="false" />'
               '<option name="IS_ANIMATED_SCROLLING" value="false" />'
               '</component></application>')
IDEA = (r"$o = Get-ChildItem $env:APPDATA\JetBrains -Directory -Filter IntelliJIdea* | Select-Object -First 1; "
        r"if ($o) { Set-Content (Join-Path $o.FullName 'options\editor.xml') '" + IDEA_EDITOR + r"' }; "
        r'New-Item -Force -ItemType Directory C:\t\ij | Out-Null; Set-Content C:\t\ij\probe.txt $null; '
        r'Start-Process C:\t\idea\bin\idea64.exe C:\t\ij\probe.txt')


# The public test sheet anyone may edit; its second tab is kept empty.
GSHEET = ('https://docs.google.com/spreadsheets/d/1yaSjXDYO2bRCwV2DR8DatN1QGBowzmo67J7LrkAmHF0/edit')


def _gsheet_prep():
    click(308 / 1600, 883 / 900)
    time.sleep(1.5)


def _idea_prep():
    # Each start opens a "Trial" tab over the file and a toast at the top
    # right; close both. With neither shown, the clicks land on empty space.
    click(0.8888, 0.1733)
    time.sleep(1)
    click(0.4588, 0.07)
    time.sleep(2)


def _put_electron_app():
    u(r'New-Item -Force -ItemType Directory C:\t\eapp | Out-Null')
    for f in ELECTRON_APP.iterdir():
        gput('C:\\t\\eapp\\' + f.name, f.read_bytes())


# A vault with one empty note, opened at start. CodeMirror draws its own
# blinking caret; a CSS snippet stops it.
OBSIDIAN = r"""
$v = 'C:\t\vault'
Remove-Item $v -Recurse -Force -ea 0
New-Item -Force -ItemType Directory "$v\.obsidian\snippets" | Out-Null
New-Item -Force -ItemType File "$v\probe.md" | Out-Null
Set-Content "$v\.obsidian\snippets\noblink.css" '.cm-cursor, .cm-dropCursor { animation: none !important; }'
Set-Content "$v\.obsidian\appearance.json" '{"enabledCssSnippets":["noblink"]}'
Set-Content "$v\.obsidian\app.json" '{"spellcheck":false}'
Set-Content "$v\.obsidian\workspace.json" '{"main":{"id":"m","type":"split","children":[{"id":"t","type":"tabs","children":[{"id":"l","type":"leaf","state":{"type":"markdown","state":{"file":"probe.md","mode":"source","source":false}}}]}],"direction":"vertical"},"active":"l","lastOpenFiles":["probe.md"]}'
New-Item -Force -ItemType Directory "$env:APPDATA\obsidian" | Out-Null
Set-Content "$env:APPDATA\obsidian\obsidian.json" '{"vaults":{"wgprobe000000001":{"path":"C:\\t\\vault","ts":1733300000000,"open":true}}}'
Start-Process "$env:LOCALAPPDATA\Programs\Obsidian\Obsidian.exe"
"""


OFFICE = r'C:\Program Files\Microsoft Office\root\Office16'
WPS = r'$env:LOCALAPPDATA\Kingsoft\"WPS Office"\12.2.0.23196\office6\wps.exe'


def _excel_prep():
    key('CTRL', 'n')
    time.sleep(3)


def _cell_read():
    """Enter keeps the cell; the copied cell ends with a line break."""
    key('\n')
    time.sleep(0.3)
    key('UP')
    time.sleep(0.3)
    got = read_copy()
    key('ESC')
    time.sleep(0.2)
    return got


def _cell_clear():
    key('ESC')
    time.sleep(0.2)
    key('DEL')
    time.sleep(0.3)


def read_copy():
    """Ctrl+C alone (the selection is already the whole field)."""
    u("Set-Clipboard 'NOCOPY'")
    key('CTRL', 'c')
    time.sleep(0.25)
    return u("$n=0; do{ $c=Get-Clipboard -Raw; if($c -cne 'NOCOPY' -and $c){break}; sleep -m 100; $n++ }while($n -lt 30); $c")


def _pptx_prep():
    # Blank Presentation on the start screen.
    click(0.1575, 0.233)
    time.sleep(5)


def _wps_prep():
    # WPS can take half a minute to show its window: Ctrl+N anywhere else
    # opens a new Explorer window.
    for _ in range(40):
        if u("(Get-Process wps -ea 0 | ?{$_.MainWindowTitle}).MainWindowTitle"):
            break
        time.sleep(1)
    time.sleep(3)
    maximize('wps')
    time.sleep(1)
    # The title bar, which WPS fills with its tabs.
    click(0.5, 0.012)
    time.sleep(0.5)
    if foreground() != 'wps':
        raise RuntimeError(f'wps: window not in front, {foreground()!r} is')
    # New, then Blank under Docs.
    key('CTRL', 'n')
    time.sleep(5)
    click(0.2175, 0.25)
    time.sleep(6)


def _lowriter_prep():
    # The first-start welcome box.
    key('ESC')
    time.sleep(1)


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
    App('electronta', 'electron', r"Start-Process C:\t\electron\electron.exe 'C:\t\eapp'", 5,
        setup=_put_electron_app),
    App('electronce', 'electron', r"Start-Process C:\t\electron\electron.exe 'C:\t\eapp --ce'", 5,
        setup=_put_electron_app),
    # The first body line sits just under the note title.
    App('obsidian', 'Obsidian', OBSIDIAN, 8, field=(0.45, 0.19)),
    App('marktext', 'marktext', r'Start-Process $env:LOCALAPPDATA\Programs\marktext\marktext.exe', 8),
    # Windows PowerShell's PSReadLine: Ctrl+A selects the line, Ctrl+C copies it.
    App('terminal', 'WindowsTerminal', 'Start-Process wt.exe', 5),
    # The VM has no OpenGL: Mesa's opengl32.dll sits next to alacritty.exe
    # and draws in software.
    # Warp types into its own editor at the bottom; the shell gets the line
    # on Enter. Onboarding was skipped by hand once ("Skip", "Skip for now").
    App('warp', 'warp', r'Start-Process "$env:LOCALAPPDATA\Programs\Warp\warp.exe"', 10, field=(0.6, 0.93)),
    App('alacritty', 'alacritty',
        r"$env:GALLIUM_DRIVER='llvmpipe'; Start-Process C:\t\alacritty\alacritty.exe", 6),
    # IntelliJ IDEA from the Windows zip, unpacked to C:\t\idea. First start was
    # walked through by hand (agreement, no statistics, skip import).
    App('idea', 'idea64', IDEA, 25, prep=_idea_prep, field=(0.65, 0.4)),
    # Kiosk with a profile of its own: the VM's default Edge profile is signed in.
    App('gsheet', 'msedge', r"Remove-Item C:\t\gs-profile -Recurse -Force -ea 0; Start-Process msedge.exe "
        r"'--kiosk %s --edge-kiosk-type=fullscreen --no-first-run --user-data-dir=C:\t\gs-profile'" % GSHEET, 15,
        prep=_gsheet_prep, field=(96 / 1600, 176 / 900), whole_change=True),
    # Office and other editors people write Vietnamese in. First starts were
    # gone through once by hand where they asked something.
    App('word', 'WINWORD', rf"Start-Process '{OFFICE}\WINWORD.EXE' '/q /w'", 10, field=(0.5, 0.3)),
    App('excel', 'EXCEL', rf"Start-Process '{OFFICE}\EXCEL.EXE' '/e'", 10, prep=_excel_prep,
        field=(0.065, 0.276), read=_cell_read, clear=_cell_clear),
    App('pptx', 'POWERPNT', rf"Start-Process '{OFFICE}\POWERPNT.EXE'", 12, prep=_pptx_prep, field=(0.59, 0.52)),
    App('firefox', 'firefox', r"Start-Process 'C:\Program Files\Mozilla Firefox\firefox.exe' 'file:///C:/t/p.html'", 8),
    App('wps', 'wps', f'Start-Process {WPS}', 14, prep=_wps_prep, field=(0.5, 0.35)),
    App('lowriter', 'soffice.bin', r"Start-Process 'C:\Program Files\LibreOffice\program\soffice.exe' '--writer --norestore'",
        10, prep=_lowriter_prep, field=(0.5, 0.3)),
    _swing('area'),
    _swing('field'),
    _swing('pane'),
]}

# Zalo starts with Windows and raises its window over the app under test.
ALL_PROCS = ('Notepad,notepad++,Code,msedge,chrome,wpfprobe,electron,Obsidian,marktext,Zalo,WindowsTerminal,alacritty,warp,'
             'javaw,idea64,WINWORD,EXCEL,POWERPNT,firefox,wps,soffice,soffice.bin')


# WPS reopens every document of a killed session as a tab; the list is here.
WPS_TABS = r'$env:APPDATA\kingsoft\office6\synccfg\default\head\workarea.cfg'


def kill_all():
    u(r'Get-Process %s -ea 0 | Stop-Process -Force -ea 0; Remove-Item %s -ea 0' % (ALL_PROCS, WPS_TABS))
    time.sleep(1.5)


def clear(app):
    if app.clear:
        app.clear()
        return
    if app.addr:
        key('CTRL', 'l')
        time.sleep(0.4)
    key('CTRL', 'a')
    time.sleep(0.15)
    key('BS')
    time.sleep(0.3)


def read(app):
    """The field's whole text."""
    return app.read() if app.read else read_all()


def ready(name):
    """Open the app maximized, click into its field and check it has the keys."""
    app = APPS[name]
    kill_all()
    if 'p.html' in app.launch:
        gput(PAGE, PAGE_HTML)
    if app.setup:
        app.setup()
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
