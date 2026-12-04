"""Type whole sentences and check the text the field ends up with.

  python3 tools/vmtest/host/correct.py --apps notepad,npp --gap 0.08 --label inplace

A wrong result gets a screenshot. The probe records injected keys during each
sentence, so a variant that sends fake keys shows up here too.
"""
import argparse
import json
import sys
import time

import apps
import ime
import probe
import runlog
from cases import SENTENCES
from vm import caret_blink, press, read_all, shot


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--apps', required=True)
    ap.add_argument('--gap', type=float, default=0.08, help='seconds between keys')
    ap.add_argument('--label', default='')
    ap.add_argument('--topic', default='wingosen-correct')
    a = ap.parse_args()

    run = runlog.new_run(a.topic, f'correct-{a.label or "run"}-{int(a.gap * 1000)}ms', {'gap': a.gap, 'label': a.label})
    print(run, flush=True)
    caret_blink(False)
    lines = []
    out = open(run / 'results.jsonl', 'w')
    try:
        # The input method is global: set it where it is known to work.
        ime.ensure(apps.ready('notepad'), 'wingosen')
        for name in a.apps.split(','):
            app = apps.ready(name)
            probe.cmd('band 0 0 1 1')
            good = 0
            for i, (keys, want) in enumerate(SENTENCES):
                apps.clear(app)
                probe.cmd('start')
                press(keys, a.gap)
                time.sleep(0.5)
                events = probe.fetch(f'{name}-s{i}', run / 'keys', images=False)
                injected = sum(1 for e in events if e[1] == 'key' and e[4] == 'inj')
                got = read_all()
                ok = got.rstrip('\r\n') == want.rstrip()
                good += ok
                if not ok:
                    shot(str(run / f'{name}-s{i}.png'))
                row = {'app': name, 'sentence': i, 'want': want, 'got': got, 'ok': ok, 'injected': injected}
                out.write(json.dumps(row, ensure_ascii=False) + '\n')
                out.flush()
                print(name, i, 'OK ' if ok else 'BAD', repr(got), f'inj={injected}', flush=True)
            lines.append(f'{name:9} {good}/{len(SENTENCES)} at {int(a.gap * 1000)} ms/key')
            apps.kill_all()
    finally:
        out.close()
        summary = '\n'.join(lines) + '\n'
        runlog.finish(run, summary)
        print(summary)


if __name__ == '__main__':
    sys.exit(main())
