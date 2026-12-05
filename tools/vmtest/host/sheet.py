"""Type Telex into web spreadsheets in Edge, moving between cells, and check
what the cells hold.

  python3 tools/vmtest/host/sheet.py [--pages handsontable,univer] [--cases down,enter] [--runs 3]

The pages are Ngó Sen's misc/sheet-test/pages (set SHEET_PAGES to another
copy). This host serves them on the libvirt bridge; each page posts its
cells back to /r, so nothing is read from the screen. Edge runs in kiosk
mode, so the cell positions a page reports are screen positions.
"""
import argparse
import functools
import http.server
import json
import os
import threading
import time
from pathlib import Path

import apps
import ime
import runlog
from vm import click, key, shot, u

PAGES = Path(os.environ.get('SHEET_PAGES', Path.home() / 'projects/ngosen/code/misc/sheet-test/pages'))
HOST = os.environ.get('SHEET_HOST', '192.168.122.1')
PORT = 8766
ALL_PAGES = 'handsontable,jspreadsheet,xspreadsheet,aggrid,luckysheet,univer'

# "_" Down, "^" Enter, "~" Tab, "<" Backspace, "*" click on A3. Same cases as run.sh.
CASES = {
    'down': ('tieengs_vieetj_nhaanj_ddaay_laf_caau_', 'tiếng|việt|nhận|đây|là|câu'),
    'enter': ('tieengs^vieetj^nhaanj^ddaay^laf^caau^', 'tiếng|việt|nhận|đây|là|câu'),
    'tab': ('tieengs~vieetj~nhaanj~ddaay~laf^', 'tiếng|việt|nhận|đây|là'),
    'fast': ('tieengs^vieetj^nhaanj^ddaay^laf^caau^', 'tiếng|việt|nhận|đây|là|câu'),
    'click': ('tieengs*vieetj^', 'tiếng|việt'),
    'back': ('toan <s^', 'toán'),
    'plainclick': ('abc*xyz^', 'abc|xyz'),
}
DEFAULT_CASES = 'down,enter,tab,fast,click,back'
NAMED = {'_': 'DOWN', '^': '\n', '~': 'TAB', '<': 'BS'}

last = {}


class Handler(http.server.SimpleHTTPRequestHandler):
    def do_POST(self):
        body = self.rfile.read(int(self.headers.get('Content-Length', 0)))
        try:
            data = json.loads(body)
            data['at'] = time.time()
            last.clear()
            last.update(data)
        except ValueError:
            pass
        self.send_response(204)
        self.end_headers()

    def end_headers(self):
        self.send_header('Cache-Control', 'no-store')
        super().end_headers()

    def log_message(self, *args):
        pass


def serve():
    server = http.server.ThreadingHTTPServer((HOST, PORT), functools.partial(Handler, directory=str(PAGES)))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


def screen_size():
    w, h = u(r'Add-Type -AssemblyName System.Windows.Forms; $b=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds; "$($b.Width) $($b.Height)"').split()
    return int(w), int(h)


def open_page(page):
    apps.kill_all()
    u(r"Remove-Item C:\t\sheet-profile -Recurse -Force -ea 0")
    old = last.get('id')
    u(r"Start-Process msedge.exe '--kiosk http://%s:%d/%s.html --edge-kiosk-type=fullscreen --no-first-run "
      r"--user-data-dir=C:\t\sheet-profile'" % (HOST, PORT, page))
    end = time.time() + 40
    while time.time() < end:
        if last.get('id') and last.get('id') != old and not str(last.get('t', '')).startswith('ERR'):
            return True
        time.sleep(0.5)
    return False


def click_cell(name, size):
    at = (last.get('click') or {}).get(name)
    if not at:
        return False
    click(at[0] / size[0], at[1] / size[1])
    return True


def type_case(keys, gap, size):
    # Keys stay down for half the gap, as in run.sh: a release lost on the
    # way back can make a browser ignore the next Enter.
    hold = max(15, int(gap * 500))
    for ch in keys:
        if ch == '*':
            time.sleep(0.3)
            click_cell('a3', size)
            time.sleep(0.3)
            continue
        key(NAMED.get(ch, ch), hold=hold)
        time.sleep(gap)


def settle(timeout=4.0):
    """The report once it has stopped changing for a second."""
    end = time.time() + timeout
    seen, since = None, time.time()
    while time.time() < end:
        t = last.get('t')
        if t != seen:
            seen, since = t, time.time()
        elif time.time() - since > 1.0:
            break
        time.sleep(0.1)
    return seen or ''


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--pages', default=ALL_PAGES)
    ap.add_argument('--cases', default=DEFAULT_CASES)
    ap.add_argument('--runs', type=int, default=1)
    ap.add_argument('--gap', type=float, default=0.12, help='seconds between keys; "fast" uses 0.03')
    ap.add_argument('--ime', default='wingosen', help='input method state for ime.ensure')
    ap.add_argument('--label', default='')
    ap.add_argument('--topic', default='wingosen-sheets')
    a = ap.parse_args()

    run = runlog.new_run(a.topic, f'sheet-{a.label or a.ime}',
                         {'pages': a.pages, 'cases': a.cases, 'runs': a.runs, 'gap': a.gap, 'ime': a.ime,
                          'pages_dir': str(PAGES)})
    print(run, flush=True)
    server = serve()
    size = screen_size()
    out = open(run / 'results.jsonl', 'w')
    totals = {}
    try:
        ime.ensure(apps.ready('notepad'), a.ime)
        for page in a.pages.split(','):
            for case in a.cases.split(','):
                keys, want = CASES[case]
                for n in range(a.runs):
                    row = {'page': page, 'case': case, 'run': n, 'want': want}
                    if not open_page(page):
                        row.update(got='', result='NOPAGE')
                    elif case == 'down' and not last.get('arrows'):
                        row.update(got='', result='skip')
                    elif not click_cell('a1', size):
                        row.update(got=last.get('t', ''), result='NOCELL')
                    else:
                        time.sleep(0.5)
                        type_case(keys, 0.03 if case == 'fast' else a.gap, size)
                        got = settle()
                        row.update(got=got, result='ok' if got == want else 'FAIL')
                    if row['result'] not in ('ok', 'skip'):
                        shot(str(run / f'{page}-{case}-{n}.png'))
                    out.write(json.dumps(row, ensure_ascii=False) + '\n')
                    out.flush()
                    print(f"{page}\t{case}\t{want}\t{row['got']}\t{row['result']}", flush=True)
                    if row['result'] != 'skip':
                        good, total = totals.get(page, (0, 0))
                        totals[page] = (good + (row['result'] == 'ok'), total + 1)
    finally:
        out.close()
        apps.kill_all()
        server.shutdown()
    summary = ''.join(f'{p:13} {g}/{t}\n' for p, (g, t) in totals.items())
    print(summary, end='')
    runlog.finish(run, summary)
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
