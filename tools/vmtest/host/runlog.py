"""Where a run's raw output goes, and what it records about itself.

Raw output lives outside git: $WINGOSEN_LOGS (default ~/projects/ngosen/logs)
/<date>-<topic>/<time>-<kind>/. Every run writes meta.json first, so a run
that dies halfway still says what it was.
"""
import datetime
import json
import os
import subprocess
import sys
from pathlib import Path

from vm import DOMAIN, u

ROOT = Path(os.environ.get('WINGOSEN_LOGS', Path.home() / 'projects/ngosen/logs'))
REPO = Path(__file__).resolve().parents[3]

APP_VERSIONS = r'''@{
 notepadpp=(Get-Item 'C:\Program Files\Notepad++\notepad++.exe' -ea 0).VersionInfo.ProductVersion;
 vscode=(Get-Item 'C:\Program Files\Microsoft VS Code\Code.exe' -ea 0).VersionInfo.ProductVersion;
 edge=(Get-Item 'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe' -ea 0).VersionInfo.ProductVersion;
 chrome=(Get-Item 'C:\Program Files\Google\Chrome\Application\chrome.exe' -ea 0).VersionInfo.ProductVersion;
 notepad=(Get-AppxPackage Microsoft.WindowsNotepad -ea 0).Version;
 obsidian=(Get-Item "$env:LOCALAPPDATA\Programs\Obsidian\Obsidian.exe" -ea 0).VersionInfo.ProductVersion;
 marktext=(Get-Item "$env:LOCALAPPDATA\Programs\marktext\marktext.exe" -ea 0).VersionInfo.ProductVersion;
 electron=(Get-Item 'C:\t\electron\electron.exe' -ea 0).VersionInfo.ProductVersion;
 windows=(Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion').CurrentBuild;
 wingosen_dll=(Get-ItemProperty 'Registry::HKEY_CLASSES_ROOT\CLSID\{FEF335C1-45C7-4881-BD3F-EFF4DE739B68}\InprocServer32' -ea 0).'(default)';
 wingosen_settings=((Get-ItemProperty HKCU:\Software\wingosen -ea 0 | Select Mode,Log,Transitory,Route,IgnoreAfterCaret,IgnoreAfterCaretProcs | ConvertTo-Json -Compress))
} | ConvertTo-Json -Compress'''


def git(*args):
    return subprocess.run(['git', '-C', str(REPO), *args], capture_output=True, text=True).stdout.strip()


def new_run(topic, kind, extra=None):
    now = datetime.datetime.now()
    run = ROOT / f'{now:%Y-%m-%d}-{topic}' / f'{now:%H%M%S}-{kind}'
    run.mkdir(parents=True, exist_ok=False)
    try:
        versions = json.loads(u(APP_VERSIONS))
    except (ValueError, TypeError):
        versions = 'unreadable'
    meta = {
        'command': sys.argv,
        'started': now.isoformat(timespec='seconds'),
        'vm': DOMAIN,
        'commit': git('rev-parse', 'HEAD'),
        'dirty': bool(git('status', '--porcelain')),
        'versions': versions,
        **(extra or {}),
    }
    (run / 'meta.json').write_text(json.dumps(meta, indent=1, ensure_ascii=False))
    return run


def finish(run, summary_text, exit_code=0):
    (run / 'summary.txt').write_text(summary_text)
    meta = json.loads((run / 'meta.json').read_text())
    meta['finished'] = datetime.datetime.now().isoformat(timespec='seconds')
    meta['exit_code'] = exit_code
    (run / 'meta.json').write_text(json.dumps(meta, indent=1, ensure_ascii=False))
