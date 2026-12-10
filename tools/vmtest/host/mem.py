"""Private memory of each app with wingosen typing in it.

  PYTHONPATH=tools/vmtest/host python3 tools/vmtest/host/mem.py [--topic T] [--label L] [--no-store] [app ...]

Opens each app, makes sure wingosen types there, waits for the background
loads, and records the private commit (PrivateMemorySize64) of the process that
owns the window, read twice. Use commit, not the working set: the working set
counts pages shared with other processes, such as a mapped table, and private
working set moves by a few MiB between two reads of the same idle process.
A probe that read a 12 MB file into memory showed +11.7 MiB here; one that
mapped it, +0.02. Commit still moves between launches of the same app (up to
24 MiB for Notepad), so compare medians of several runs.

A reading counts only once the app's log says the Đoán dấu store opened (Log
is set to 1 for that); --no-store measures a build from before the store.
Exits 1 when any app has no reading.
"""
import argparse
import json
import sys
import time

import apps
import ime
import runlog
from vm import u

DEFAULT = ['notepad', 'npp', 'chrome', 'vscode']
# Invariant culture: the guest may write decimal commas.
COMMIT = (r"$p = Get-Process {proc} -ea 0 | ?{{ $_.MainWindowHandle -ne 0 }} | select -First 1; "
          r"[string]::Format([Globalization.CultureInfo]::InvariantCulture, '{{0}} {{1:F2}}', $p.Id, $p.PrivateMemorySize64/1MB)")


LOG = r'$env:LOCALAPPDATA\NgoSen\ime.log'


def commit(proc):
    pid, mib = u(COMMIT.format(proc=proc)).split()
    return pid, float(mib)


def log_lines():
    """How many lines the log has now; later checks read only what follows."""
    n = u(rf"if (Test-Path {LOG}) {{ (Get-Content {LOG} | measure).Count }} else {{ 0 }}").strip()
    if not n.isdigit():
        raise LookupError('log not readable')
    return int(n)


def store_opened(pid, after):
    """Whether process `pid` logged, after line `after`, that it opened the store."""
    found = u(rf"(Get-Content {LOG} | select -Skip {after} | ?{{ $_ -like '*:{pid}] diacritics store: opened*' }} | measure).Count").strip()
    return found.isdigit() and int(found) > 0


def wait_store(pid, after, seconds=15):
    end = time.time() + seconds
    while time.time() < end:
        if store_opened(pid, after):
            return
        time.sleep(1)
    raise LookupError('no "store opened" line for this process')


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('apps', nargs='*', default=DEFAULT)
    ap.add_argument('--topic', default='wingosen-mem')
    ap.add_argument('--label', default='')
    ap.add_argument('--no-store', action='store_true', help='the build has no Đoán dấu store')
    a = ap.parse_args()
    ime.use_method(ime.input_method())
    if not a.no_store:
        ime.settings(Log=1)
    run = runlog.new_run(a.topic, f'mem-{a.label or "run"}', {'label': a.label})
    print(run, flush=True)
    lines = [f'installed DLL: {ime.installed_dll()}']
    failed = 0
    with open(run / 'results.jsonl', 'w') as out:
        for name in a.apps:
            row = {'app': name}
            try:
                after = 0 if a.no_store else log_lines()
                app = apps.ready(name)
                ime.ensure(app, 'wingosen')
                pid, _ = commit(app.proc)
                if not a.no_store:
                    wait_store(pid, after)
                # Other background loads settle too.
                time.sleep(4)
                pid1, first = commit(app.proc)
                time.sleep(2)
                pid2, second = commit(app.proc)
                if not pid == pid1 == pid2:
                    raise LookupError('the window moved to another process while measuring')
                row.update(pid=pid, commit_mib=[first, second])
                lines.append(f'{name:8} commit MiB {first:.2f} {second:.2f}')
            except Exception as e:
                failed += 1
                # Only the kind: a probe's message may quote text read from the field.
                reason = str(e) if isinstance(e, LookupError) else type(e).__name__
                row['error'] = reason
                lines.append(f'{name:8} FAILED {reason}')
            out.write(json.dumps(row) + '\n')
            print(lines[-1], flush=True)
    apps.kill_all()
    status = 1 if failed else 0
    runlog.finish(run, '\n'.join(lines) + '\n', status)
    return status


if __name__ == '__main__':
    sys.exit(main())
