"""Install or remove a wingosen test package in the VM, the way a user would
(install.ps1 elevated, as the signed-in user), and optionally reboot.

  python3 tools/vmtest/host/install.py install dist/ngosen-<version>-<stamp> [--reboot]
  python3 tools/vmtest/host/install.py uninstall
"""
import argparse
import io
import os
import sys
import tarfile
import time

from vm import VM_USER, gput, start_agent, sysps


def raise_error(e):
    raise e


def put_package(folder):
    # Checked before the guest's staging folder is cleared.
    if not os.path.isdir(folder):
        raise SystemExit(f'not a package folder: {folder}')
    # One archive: with a call for each file, some calls got lost.
    data = io.BytesIO()
    with tarfile.open(fileobj=data, mode='w:gz') as tar:
        tar.add(folder, arcname='.')
    sysps(r'mkdir C:\t -Force | Out-Null')
    gput(r'C:\t\pkg.tgz', data.getvalue())
    left = sysps(r'Remove-Item C:\t\pkg -Recurse -Force -ea 0; for($n=0; (Test-Path C:\t\pkg) -and $n -lt 100; $n++){ sleep -m 100 }; '
                 r'if (Test-Path C:\t\pkg) { "locked"; return }; [void](mkdir C:\t\pkg); tar -xf C:\t\pkg.tgz -C C:\t\pkg; '
                 r'if ($LASTEXITCODE) { "tar: $LASTEXITCODE"; return }; "files $(@(Get-ChildItem C:\t\pkg -Recurse -File).Count)"')
    want = sum(len(files) for _, _, files in os.walk(folder, onerror=raise_error))
    if left.split()[-2:] != ['files', str(want)]:
        raise SystemExit(f'the package did not arrive whole: {left.strip()} of {want} files')


def run_script(which, elevated=True):
    return sysps(r'''$a=New-ScheduledTaskAction -Execute powershell.exe -Argument '-NoProfile -ExecutionPolicy Bypass -Command "$env:NGOSEN_QUIET=1; $env:WINGOSEN_QUIET=1; & C:\t\pkg\%(w)s.ps1 *> C:\t\%(w)s.log; (''exit code: '' + $LASTEXITCODE) >> C:\t\%(w)s.log"'
$p=New-ScheduledTaskPrincipal -UserId %(user)s -LogonType Interactive -RunLevel %(level)s
Register-ScheduledTask -Force -TaskName wg-%(w)s -Action $a -Principal $p | Out-Null
Remove-Item C:\t\%(w)s.log -ea 0; Start-ScheduledTask wg-%(w)s
$n=0; do { sleep 1; $n++ } while ((Get-ScheduledTask wg-%(w)s).State -eq 'Running' -and $n -lt 120)
Unregister-ScheduledTask wg-%(w)s -Confirm:$false
Get-Content C:\t\%(w)s.log''' % {'w': which, 'user': VM_USER, 'level': 'Highest' if elevated else 'Limited'})


def uninstall():
    """As uninstall.cmd: the elevated uninstall, then what was learned, as the user."""
    return run_script('uninstall') + run_script('forget-learned', elevated=False)


def reboot():
    sysps('shutdown /r /t 0')
    time.sleep(90)
    print(start_agent())
    time.sleep(5)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('action', choices=['install', 'uninstall'])
    ap.add_argument('package', nargs='?')
    ap.add_argument('--reboot', action='store_true')
    a = ap.parse_args()
    if a.action == 'install':
        if not a.package:
            ap.error('install needs the package folder')
        put_package(a.package)
    print(run_script(a.action) if a.action == 'install' else uninstall())
    if a.reboot:
        reboot()


if __name__ == '__main__':
    sys.exit(main())
