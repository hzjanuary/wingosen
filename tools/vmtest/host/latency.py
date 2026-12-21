"""Key-to-screen latency, one key at a time.

For each app and each case in cases.KEYS: empty the field, type the prefix,
start the probe, press the measured key once, and record every frame that
changes the text band. Per trial it reports:
  latency  first frame that differs from the band before the key (ms)
  settle   last frame that changed the band within the window (ms)
  states   distinct band images shown after the key; 1 means no flicker
  injected keys the system saw as injected (fake key presses)
  text     field content afterwards, and whether it is the expected one

  python3 tools/vmtest/host/latency.py --apps notepad,npp --state wingosen --label inplace --trials 10
"""
import argparse
import json
import statistics
import sys
import time

import apps
import ime
import probe
import runlog
from cases import DEFAULT_KEYS, KEYS
from vm import VK, caret_blink, foreground_rect, key, read_all, type_

WINDOW_S = 0.8
# Apps where Đoán dấu writes the word end: in place, compositions, Scintilla.
GUESS_APPS = {'notepad', 'wpf', 'chrome', 'vscode', 'npp'}


def changed_rows(a, b, gap=6):
    """Groups of rows that differ between two images, as (y0, y1) inclusive."""
    from PIL import ImageChops
    diff = ImageChops.difference(a.convert('RGB'), b.convert('RGB')).convert('L')
    w, h = diff.size
    px = diff.load()
    rows = [y for y in range(h) if any(px[x, y] for x in range(0, w, 1))]
    groups = []
    for y in rows:
        if groups and y - groups[-1][1] <= gap:
            groups[-1][1] = y
        else:
            groups.append([y, y])
    return [tuple(g) for g in groups]


def calibrate(app, outdir):
    """Find the text line: type one letter with the whole window watched,
    then keep the topmost changed area that is not the window's title or tab
    strip (which shows the document name) or its status bar."""
    from PIL import Image
    left, top, right, bottom = foreground_rect()
    left, top = max(left, 0), max(top, 0)
    probe.cmd(f'band {left} {top} {right - left} {bottom - top}')
    probe.cmd('start')
    # The baseline can be stale: after an app closes, the screen may send no
    # frame until the next key. Compare the frames after two letters instead.
    type_('x', 0.1)
    time.sleep(0.4)
    type_('x', 0.1)
    time.sleep(0.5)
    probe.fetch('calib', outdir)
    apps.clear(app)
    states = sorted(outdir.glob('calib-*.png'), key=lambda p: int(p.stem.split('-')[1]))
    if len(states) < 3:
        raise RuntimeError(f'{app.name}: typing changed the screen {len(states) - 1} times, want 2')
    # Title bar and Notepad's tab strip end near 30 px; the bare Electron
    # window's first line starts at 48, Notepad++'s at 70.
    skip_top = 40
    # states[0] may be stale; states[1] is the first fresh one. Status bars
    # redraw in a frame of their own, so do not use only the last two.
    groups = [g for g in changed_rows(Image.open(states[1]), Image.open(states[-1]))
              if g[0] > skip_top and g[1] < (bottom - top) - 45]
    if not groups:
        raise RuntimeError(f'{app.name}: no text line found')
    y0, y1 = (groups[0][0], groups[-1][1]) if app.whole_change else groups[0]
    # Room above for marks and below for an underline, the whole line wide.
    band = (left + 4, top + max(y0 - 14, 0), right - left - 8, y1 - y0 + 1 + 34)
    probe.cmd('band %d %d %d %d' % band)
    return band


def analyse(events, measured_vk):
    events = sorted(events, key=lambda e: e[0])
    downs = [e for e in events if e[1] == 'key' and e[3] == 'down' and e[4] == 'hw' and int(e[2]) == measured_vk]
    injected = sum(1 for e in events if e[1] == 'key' and e[4] == 'inj')
    if not downs:
        return {'error': 'measured key not seen'}
    t0 = downs[0][0]
    before = '0'
    after = []
    for t, kind, *rest in events:
        if kind != 'frame':
            continue
        if t < t0:
            before = rest[0]
        else:
            after.append((t, rest[0]))
    seq = []
    for t, s in after:
        if not seq or seq[-1][1] != s:
            seq.append((t, s))
    changed = [(t, s) for t, s in seq if s != before]
    return {
        'latency_ms': round((changed[0][0] - t0) / 1000, 1) if changed else None,
        'settle_ms': round((seq[-1][0] - t0) / 1000, 1) if changed else None,
        'states': len(seq),
        'state_seq': [s for _, s in seq],
        'injected': injected,
    }


def summarize(rows):
    lines = []
    groups = {}
    for r in rows:
        groups.setdefault((r['app'], r['case']), []).append(r)
    for (app, case), rs in groups.items():
        lat = [r['latency_ms'] for r in rs if r.get('latency_ms') is not None]
        ok = sum(1 for r in rs if r['ok'])
        flick = max((r.get('states', 0) for r in rs), default=0)
        inj = sum(r.get('injected', 0) for r in rs)
        if lat:
            q = sorted(lat)
            stats = 'median %.1f  p90 %.1f  max %.1f ms' % (statistics.median(q), q[int(0.9 * (len(q) - 1))], q[-1])
        else:
            stats = 'no change seen'
        lines.append(f'{app:9} {case:10} ok {ok}/{len(rs)}  {stats}  max states {flick}  injected {inj}')
    return '\n'.join(lines) + '\n'


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--apps', required=True)
    ap.add_argument('--state', choices=sorted(ime.PROBE), default='wingosen')
    ap.add_argument('--label', default='', help='variant name recorded with the run')
    ap.add_argument('--trials', type=int, default=10)
    ap.add_argument('--cases', default=','.join(DEFAULT_KEYS))
    ap.add_argument('--images', type=int, default=3, help='trials per case whose frames are saved')
    ap.add_argument('--topic', default='wingosen-latency')
    ap.add_argument('--set', action='append', metavar='NAME=VALUE',
                    help='wingosen setting written before the apps open (empty value removes it)')
    a = ap.parse_args()

    cases = [k for k in KEYS if k[0] in a.cases.split(',')]
    if any(k[0] in ('end-guess', 'end-fix') for k in cases) and not set(a.apps.split(',')) <= GUESS_APPS:
        # Terminals and apps typed as keys keep the word as typed.
        ap.error(f'--cases end-guess and end-fix take these apps only: {",".join(sorted(GUESS_APPS))}')
    settings = ime.parse_settings(a.set)
    # A plain keyboard ignores the Đoán dấu settings.
    names = {k[0] for k in cases} if a.state == 'wingosen' else set()
    if names:
        # Đoán dấu adds marks only with GuessDiacritics on; with it on, end-fix
        # would get marks as well. Checked before anything is written, on what
        # the service will read: --set, else the VM's value and type. The
        # service reads the switches as DWORDs only.
        will = {}
        for name in ime.CHECKED_NAMES:
            if name in settings:
                v = settings[name]
                will[name] = ('', '') if v is None else (str(v), 'DWord' if isinstance(v, int) else 'String')
            else:
                will[name] = (ime.setting(name), ime.setting_kind(name))
        marks = will['GuessDiacritics'] == ('1', 'DWord')
        # Unset is off since settings version 1.
        fixing = will['FixTypos'] == ('1', 'DWord')
        if 'end-guess' in names and not marks:
            ap.error(f'--cases end-guess needs GuessDiacritics=1 (DWORD); it would be {will["GuessDiacritics"]}')
        if 'end-fix' in names and (marks or not fixing):
            ap.error(f'--cases end-fix needs marks off and fixing on; it would be {will}')
        if 'end-shorthand' in names and will['ChatShorthand'] != ('1', 'DWord'):
            ap.error(f'--cases end-shorthand needs ChatShorthand=1 (DWORD); it would be {will["ChatShorthand"]}')
    if settings:
        ime.settings(**settings)
    run = runlog.new_run(a.topic, f'latency-{a.label or a.state}',
                         {'state': a.state, 'label': a.label, 'set': settings})
    print(run, flush=True)
    caret_blink(False)
    rows = []
    out = open(run / 'results.jsonl', 'w')
    try:
        # The input method is global: set it where it is known to work, then
        # only record what the probe types in each app.
        ime.ensure(apps.ready('notepad'), a.state)
        for name in a.apps.split(','):
            try:
                # Latency saves whole frames and reads with Ctrl+A, Ctrl+C
                # against lowercase text: that suits no signed-in chat, no
                # field with its own reader, no app that capitalizes.
                target = apps.APPS[name]
                if target.signed_in or target.read or target.caps_first:
                    raise RuntimeError(f'{name}: not measured for latency')
                app = apps.ready(name)
                probe_text = ime.probe_text(app)
                print(name, 'probe typed', repr(probe_text), flush=True)
                band = calibrate(app, run / 'frames' / name)
            except RuntimeError as e:
                print('SKIP', e, flush=True)
                rows.append({'app': name, 'case': 'setup', 'error': str(e), 'ok': False})
                # A skipped app left open covers the next one.
                apps.kill_all()
                continue
            # Closed on failure too: a WPS document left open comes back as a tab.
            try:
                for trial in range(a.trials):
                    for case, prefix, measured, want_vi in cases:
                        want = want_vi if a.state == 'wingosen' else prefix + measured
                        apps.clear(app)
                        type_(prefix, 0.1)
                        time.sleep(0.5)
                        probe.cmd('start')
                        key(measured)
                        time.sleep(WINDOW_S)
                        tag = f'{name}-{case}-{trial}'
                        events = probe.fetch(tag, run / 'frames' / name, images=trial < a.images)
                        text = read_all().strip()
                        row = {'app': name, 'case': case, 'trial': trial, 'band': band, 'probe_text': probe_text,
                               **analyse(events, VK[measured]), 'text': text, 'ok': text == want.strip()}
                        rows.append(row)
                        out.write(json.dumps(row, ensure_ascii=False) + '\n')
                        out.flush()
                        print(tag, row.get('latency_ms'), row.get('states'), 'OK' if row['ok'] else f'BAD {text!r}', flush=True)
            finally:
                apps.kill_all()
    finally:
        out.close()
        summary = summarize(rows)
        runlog.finish(run, summary)
        print(summary)


if __name__ == '__main__':
    sys.exit(main())
