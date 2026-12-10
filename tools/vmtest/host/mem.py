"""Private memory of each app with wingosen typing in it.

  PYTHONPATH=tools/vmtest/host python3 tools/vmtest/host/mem.py [--topic T] [--label L] [app ...]

Opens each app, makes sure wingosen types there, waits for the background
loads, and records the private commit (PrivateMemorySize64) of the process that
owns the window, read twice. Use commit, not the working set: the working set
counts pages shared with other processes, such as a mapped table, and private
working set moves by a few MiB between two reads of the same idle process.
A probe that read a 12 MB file into memory showed +11.7 MiB here; one that
mapped it, +0.02. Commit still moves between launches of the same app (up to
24 MiB for Notepad), so compare medians of several runs.
"""
import argparse
import json
import time

import apps
import ime
import runlog
from vm import u

DEFAULT = ['notepad', 'npp', 'chrome', 'vscode']
# Invariant culture: the guest may write decimal commas.
COMMIT = (r"$p = Get-Process {proc} -ea 0 | ?{{ $_.MainWindowHandle -ne 0 }} | select -First 1; "
          r"[string]::Format([Globalization.CultureInfo]::InvariantCulture, '{{0}} {{1:F2}}', $p.Id, $p.PrivateMemorySize64/1MB)")


def commit(proc):
    pid, mib = u(COMMIT.format(proc=proc)).split()
    return pid, float(mib)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('apps', nargs='*', default=DEFAULT)
    ap.add_argument('--topic', default='wingosen-mem')
    ap.add_argument('--label', default='')
    a = ap.parse_args()
    ime.use_method(ime.input_method())
    run = runlog.new_run(a.topic, f'mem-{a.label or "run"}', {'label': a.label})
    print(run, flush=True)
    lines = [f'installed DLL: {ime.installed_dll()}']
    failed = 0
    with open(run / 'results.jsonl', 'w') as out:
        for name in a.apps:
            row = {'app': name}
            try:
                app = apps.ready(name)
                ime.ensure(app, 'wingosen')
                time.sleep(4)
                pid, first = commit(app.proc)
                time.sleep(2)
                pid2, second = commit(app.proc)
                row.update(pid=pid, commit_mib=[first, second], same_pid=pid == pid2)
                lines.append(f'{name:8} commit MiB {first:.2f} {second:.2f}' + ('' if pid == pid2 else ' (pid changed)'))
            except Exception as e:
                failed += 1
                row['error'] = str(e)
                lines.append(f'{name:8} FAILED {e}')
            out.write(json.dumps(row) + '\n')
            print(lines[-1], flush=True)
    apps.kill_all()
    runlog.finish(run, '\n'.join(lines) + '\n', 1 if failed else 0)


if __name__ == '__main__':
    main()
