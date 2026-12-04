"""Host side of probe.exe (crates/vmtest-probe): deploy, command, fetch."""
import itertools
import os
import time
from pathlib import Path

import libvirt

from vm import ga, gget, gput, u

GUEST_DIR = r'C:\t\probe'
REPO = Path(__file__).resolve().parents[3]
_seq = itertools.count(int(time.time() * 1000) % 1_000_000)


def deploy(exe=None):
    """Copy probe.exe into the VM and (re)start it in the user's session."""
    exe = Path(exe or REPO / 'dist' / 'probe.exe')
    u(r'Get-Process probe,WindowsTerminal -ea 0 | Stop-Process -Force -ea 0; sleep -m 300')
    gput(r'C:\t\probe.exe', exe.read_bytes())
    return u(r'Start-Process C:\t\probe.exe %s; sleep 2; (Get-Process probe).PriorityClass' % GUEST_DIR)


def cmd(command, timeout=10):
    seq = next(_seq)
    gput(GUEST_DIR + r'\cmd.txt', f'{seq} {command}'.encode())
    end = time.time() + timeout
    path = GUEST_DIR + rf'\ack-{seq}.txt'
    while time.time() < end:
        try:
            result = gget(path).decode()
        except libvirt.libvirtError:
            time.sleep(0.02)
            continue
        ga('guest-exec', path='cmd.exe', arg=['/c', 'del', path])
        return result
    raise TimeoutError(f'probe did not answer {command!r}')


def fetch(name, outdir, images=True):
    """Dump the record as <name> and copy it to outdir. Returns the parsed events."""
    result = cmd(f'dump {name}')
    if not result.startswith('ok'):
        raise RuntimeError(f'probe dump: {result}')
    outdir = Path(outdir)
    outdir.mkdir(parents=True, exist_ok=True)
    tsv = gget(GUEST_DIR + rf'\{name}.tsv').decode()
    (outdir / f'{name}.tsv').write_text(tsv)
    n_states = int(result.split()[3])
    if images:
        from PIL import Image
        import io
        for i in range(n_states):
            bmp = gget(GUEST_DIR + rf'\{name}-{i}.bmp')
            Image.open(io.BytesIO(bmp)).convert('RGB').save(outdir / f'{name}-{i}.png')
    u(r'Remove-Item %s\%s* -ea 0' % (GUEST_DIR, name))
    return parse(tsv)


def parse(tsv):
    """Events as (t_us, kind, fields...)."""
    out = []
    for line in tsv.splitlines()[1:]:
        parts = line.split('\t')
        if len(parts) >= 2:
            out.append((int(parts[0]), parts[1], *parts[2:]))
    return out
