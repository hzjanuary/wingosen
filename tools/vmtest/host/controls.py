"""Checks that the probe sees what it is meant to see, before any number from
it is trusted. Run after deploying a new probe or changing the VM.

  injected  SendKeys in the user's session must show as injected (>= 1);
            a key from libvirt must not (0).
  multi     x, Backspace, y sent 60 ms apart must show at least 3 band states
            (x, empty, y): a state that lasts a few frames is not missed.
"""
import json
import sys
import time

import apps
import probe
import runlog
from vm import caret_blink, key, u


def count_injected(events):
    return sum(1 for e in events if e[1] == 'key' and e[4] == 'inj')


def main():
    run = runlog.new_run('wingosen-controls', 'controls')
    caret_blink(False)
    app = apps.ready('notepad')
    results = {}

    probe.cmd('band 0 0 1 1')
    probe.cmd('start')
    key('x')
    time.sleep(0.4)
    results['hw_injected'] = count_injected(probe.fetch('hw', run, images=False))

    probe.cmd('start')
    u("Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.SendKeys]::SendWait('y')")
    time.sleep(0.4)
    results['sendkeys_injected'] = count_injected(probe.fetch('sendkeys', run, images=False))

    apps.clear(app)
    from latency import calibrate
    calibrate(app, run)
    probe.cmd('start')
    key('x')
    time.sleep(0.06)
    key('BS')
    time.sleep(0.06)
    key('y')
    time.sleep(0.6)
    events = sorted(probe.fetch('multi', run), key=lambda e: e[0])
    seq = []
    for e in events:
        if e[1] == 'frame' and (not seq or seq[-1] != e[2]):
            seq.append(e[2])
    results['multi_states'] = seq

    verdict = {
        'injected': results['hw_injected'] == 0 and results['sendkeys_injected'] >= 1,
        'multi': len(seq) >= 3,
    }
    text = json.dumps({'results': results, 'pass': verdict}, indent=1) + '\n'
    runlog.finish(run, text, 0 if all(verdict.values()) else 1)
    apps.kill_all()
    print(run)
    print(text)
    return 0 if all(verdict.values()) else 1


if __name__ == '__main__':
    sys.exit(main())
