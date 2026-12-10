"""Private memory of each app with wingosen typing in it.

  PYTHONPATH=tools/vmtest/host python3 tools/vmtest/host/mem.py [app ...]

Opens each app, makes sure wingosen types there, waits for the background
loads, and prints the private commit (PrivateMemorySize64) of the process that
owns the window, read twice. Use commit, not the working set: the working set
counts pages shared with other processes, such as a mapped table, and private
working set moves by a few MiB between two reads of the same idle process.
A probe that read a 12 MB file into memory showed +11.7 MiB here; one that
mapped it, +0.02.
"""
import sys
import time

import apps
import ime
from vm import u

DEFAULT = ['notepad', 'npp', 'chrome', 'vscode']
# Invariant culture: the guest may write decimal commas.
COMMIT = (r"$p = Get-Process {proc} -ea 0 | ?{{ $_.MainWindowHandle -ne 0 }} | select -First 1; "
          r"[string]::Format([Globalization.CultureInfo]::InvariantCulture, '{{0}} {{1:F2}}', $p.Id, $p.PrivateMemorySize64/1MB)")


def commit(proc):
    pid, mib = u(COMMIT.format(proc=proc)).split()
    return pid, float(mib)


def main(names):
    print('installed DLL:', ime.installed_dll())
    for name in names:
        try:
            app = apps.ready(name)
            ime.ensure(app, 'wingosen')
            time.sleep(4)
            pid, first = commit(app.proc)
            time.sleep(2)
            pid2, second = commit(app.proc)
            same = '' if pid == pid2 else ' (pid changed)'
            print(f'{name:8} commit MiB {first:.2f} {second:.2f}{same}')
        except Exception as e:
            print(f'{name:8} FAILED {e}')
    apps.kill_all()


if __name__ == '__main__':
    main(sys.argv[1:] or DEFAULT)
