"""Type whole sentences and check the text the field ends up with.

  python3 tools/vmtest/host/correct.py --apps notepad,npp --gap 0.08 --label inplace
  python3 tools/vmtest/host/correct.py --apps chrome --roll 3,8 --cases words

--roll FLIGHT,DWELL types with overlapping keys instead of one at a time: a key
goes down every FLIGHT ms and stays down DWELL ms. 3,8 is a burst, as a VM
window sends after a stall; 60,100 is fast typing.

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
from cases import CARET_SENTENCES, ENGLISH_SENTENCES, SENTENCES, VNI_SENTENCES, WORDS
from vm import caret_blink, click, press, read_all, roll, shot


def same_text(got, want):
    # Some apps end the copied text with a line break; the typed text never does.
    return got.rstrip('\r\n') == want


def rescore(run):
    """Score a finished run again from results.jsonl (after a scoring fix)."""
    from pathlib import Path
    run = Path(run)
    rows = [json.loads(line) for line in (run / 'results.jsonl').read_text().splitlines()]
    caret = json.loads((run / 'meta.json').read_text()).get('cases') == 'caret'
    controls = {r['app']: same_text(r['got'], r['want']) for r in rows if r['sentence'] == 0}
    totals = {}
    for r in rows:
        r['ok'] = same_text(r['got'], r['want'])
        if caret:
            # As at run time: a click case counts only next to a passing control.
            r['inconclusive'] = r['sentence'] > 0 and not controls.get(r['app'], False)
            r['ok'] = r['ok'] and not r['inconclusive']
        good, n = totals.get(r['app'], (0, 0))
        totals[r['app']] = (good + r['ok'], n + 1)
    (run / 'results.jsonl').write_text(''.join(json.dumps(r, ensure_ascii=False) + '\n' for r in rows))
    gap = json.loads((run / 'meta.json').read_text()).get('gap', 0)
    summary = ''.join(f'{app:9} {g}/{n} at {int(gap * 1000)} ms/key\n' for app, (g, n) in totals.items())
    (run / 'summary.txt').write_text(summary + '(rescored)\n')
    return summary


def main():
    if len(sys.argv) > 2 and sys.argv[1] == '--rescore':
        for run in sys.argv[2:]:
            print(run)
            print(rescore(run))
        return 0
    ap = argparse.ArgumentParser()
    ap.add_argument('--apps', required=True)
    ap.add_argument('--gap', type=float, default=0.08, help='seconds between keys')
    ap.add_argument('--roll', metavar='FLIGHT,DWELL', help='overlapping keys, in ms (replaces --gap)')
    ap.add_argument('--cases', choices=['sentences', 'words', 'vni', 'english', 'caret'], default='sentences')
    ap.add_argument('--label', default='')
    ap.add_argument('--topic', default='wingosen-correct')
    ap.add_argument('--set', action='append', metavar='NAME=VALUE',
                    help='wingosen setting written before the apps open (empty value removes it)')
    a = ap.parse_args()

    if a.cases == 'caret' and any(apps.APPS[n].addr for n in a.apps.split(',')):
        # CLICK clicks the app's field, not an address bar.
        ap.error('--cases caret needs apps typed into their field, not an address bar')
    if a.cases == 'caret' and any(v.split('=')[0].lower() != 'log' for v in a.set or []):
        # Its controls expect each app's installed route to restore words;
        # any other setting (Mode, Console, per-app lists) may change it.
        ap.error('--cases caret takes no --set but Log')
    if a.cases == 'caret':
        # Values left by an earlier run would change the route as well.
        # The installer writes these ($TestSettings in installer/common.ps1);
        # anything else, per-app lists included, is a different route.
        left = sorted(ime.route_settings().split())
        if left != ['Console=del', 'ConsoleProcs=alacritty.exe', 'Route=emulated', 'Transitory=messagechars']:
            ap.error(f'--cases caret runs on the installed routes only; the VM has {left}')
    settings = ime.parse_settings(a.set)
    # Each suite is written for one input method; a value left on the VM by an
    # earlier run would score it against the wrong keys.
    want_method = 'VNI' if a.cases == 'vni' else None
    if settings.get('InputMethod', want_method) != want_method:
        ap.error(f'--cases {a.cases} needs InputMethod={want_method or "(unset)"}')
    settings['InputMethod'] = want_method
    if settings:
        ime.settings(**settings)
    if a.roll:
        flight, dwell = (float(v) for v in a.roll.split(','))
        pace = f'roll {flight:g}/{dwell:g} ms'
        type_keys = lambda keys: roll(keys, flight, dwell)  # noqa: E731
    else:
        pace = f'{int(a.gap * 1000)} ms/key'
        type_keys = lambda keys: press(keys, a.gap)  # noqa: E731
    cases = {'words': WORDS, 'vni': VNI_SENTENCES, 'english': ENGLISH_SENTENCES, 'caret': CARET_SENTENCES}.get(a.cases, SENTENCES)
    run = runlog.new_run(a.topic, f'correct-{a.label or "run"}-{pace.replace(" ", "").replace("/", "-")}',
                         {'gap': a.gap, 'roll': a.roll, 'cases': a.cases, 'label': a.label, 'set': settings})
    print(run, flush=True)
    lines = []
    out = None
    # Caret apps whose no-click control failed: their click cases prove nothing.
    inconclusive = []
    # Caret cases that failed next to a passing control: a regression.
    caret_failed = False
    # Stays nonzero unless every app ran through.
    status = 1
    try:
        caret_blink(False)
        out = open(run / 'results.jsonl', 'w')
        # The input method is global: set it where it is known to work.
        ime.ensure(apps.ready('notepad'), 'wingosen')
        for name in a.apps.split(','):
            app = apps.ready(name)
            probe_text = ime.probe_text(app)
            print(name, 'probe typed', repr(probe_text), flush=True)
            probe.cmd('band 0 0 1 1')
            good = 0
            for i, (keys, want) in enumerate(cases):
                apps.clear(app)
                probe.cmd('start')
                # 'CLICK' clicks the app's field between runs of keys.
                parts = [keys] if isinstance(keys, str) else keys
                run_keys = []
                for k in parts + ['CLICK-END']:
                    if k in ('CLICK', 'CLICK-END'):
                        if run_keys:
                            type_keys(run_keys)
                            run_keys = []
                        if k == 'CLICK':
                            time.sleep(0.3)
                            click(*app.field)
                    else:
                        run_keys.append(k)
                time.sleep(0.5)
                events = probe.fetch(f'{name}-s{i}', run / 'keys', images=False)
                injected = sum(1 for e in events if e[1] == 'key' and e[4] == 'inj')
                got = read_all()
                ok = same_text(got, want)
                if i == 0:
                    first_ok = ok
                # A click case passes only next to a control that restored.
                unproven = a.cases == 'caret' and i > 0 and not first_ok
                if unproven:
                    ok = False
                good += ok
                caret_failed |= a.cases == 'caret' and not ok and not unproven
                if not ok:
                    shot(str(run / f'{name}-s{i}.png'))
                row = {'app': name, 'sentence': i, 'want': want, 'got': got, 'ok': ok, 'injected': injected,
                       'probe_text': probe_text, 'inconclusive': unproven if a.cases == 'caret' else False}
                out.write(json.dumps(row, ensure_ascii=False) + '\n')
                out.flush()
                verdict = 'N/A' if a.cases == 'caret' and unproven else ('OK ' if ok else 'BAD')
                print(name, i, verdict, repr(got), f'inj={injected}', flush=True)
            note = ''
            if a.cases == 'caret' and not first_ok:
                # Without a word end that restores, a click has nothing to stop.
                note = ' (control s0 failed: click cases inconclusive)'
                inconclusive.append(name)
            lines.append(f'{name:9} {good}/{len(cases)} {a.cases} at {pace}{note}')
            apps.kill_all()
        # Caret runs gate on their result: a failure exits 4, a failed
        # control (nothing proven) exits 3.
        status = 4 if caret_failed else 3 if inconclusive else 0
    finally:
        if want_method:
            # Other tools probe with Telex keys: leave the VM on Telex. A
            # failure here must not keep the run from being recorded.
            try:
                # The agent answers TIMEOUT rather than raising: confirm it.
                if not ime.clear_input_method():
                    raise RuntimeError('InputMethod removal not confirmed')
            except Exception as e:  # noqa: BLE001
                print(f'could not put the VM back on Telex: {e}', file=sys.stderr)
                lines.append(f'VM may still be on {want_method}: {e}')
                status = status or 2
        if out:
            out.close()
        summary = '\n'.join(lines) + '\n'
        runlog.finish(run, summary, status)
        print(summary)
    return status


if __name__ == '__main__':
    sys.exit(main())
