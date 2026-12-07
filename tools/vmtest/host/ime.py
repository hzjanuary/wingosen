"""Input method state, checked by typing: log lines and keyboard layout
handles cannot tell which input method a window uses (every process logs, and
the layout reads the same under wingosen and the plain keyboard)."""
import time

from vm import key, read_all, type_, u

# What "aa1" becomes under each state.
PROBE = {'wingosen': 'â1', 'plain': 'aa1'}


def probe_text(app):
    from apps import clear
    clear(app)
    type_('aa1', 0.08)
    time.sleep(0.4)
    got = read_all().strip()
    clear(app)
    return got


def ensure(app, state, tries=4):
    """Press Win+Space until typing gives the state's probe result."""
    want = PROBE[state]
    got = ''
    for _ in range(tries):
        got = probe_text(app)
        if got == want:
            return
        key('WIN', ' ')
        time.sleep(1.5)
    raise RuntimeError(f'{app.name}: cannot reach {state!r}; probe typed {got!r}')


def settings(**values):
    """HKCU\\Software\\wingosen values, read when the service activates in an app:
    set them before opening the app. Strings are REG_SZ, ints DWORD."""
    # New-Item -Force on an existing key would wipe the other values.
    lines = ['if (-not (Test-Path HKCU:\\Software\\wingosen)) { New-Item HKCU:\\Software\\wingosen | Out-Null }']
    for name, value in values.items():
        if value is None:
            lines.append(f"Remove-ItemProperty HKCU:\\Software\\wingosen {name} -ea 0")
        elif isinstance(value, int):
            lines.append(f"Set-ItemProperty HKCU:\\Software\\wingosen {name} {value} -Type DWord")
        else:
            lines.append(f"Set-ItemProperty HKCU:\\Software\\wingosen {name} '{value}' -Type String")
    return u('; '.join(lines))


def parse_settings(pairs):
    """['Transitory=message', 'Log=2'] -> {'Transitory': 'message', 'Log': 2}."""
    out = {}
    for pair in pairs or []:
        name, _, value = pair.partition('=')
        out[name] = int(value) if value.isdigit() else (value or None)
    return out


def installed_dll():
    return u(r"(Get-ItemProperty 'Registry::HKEY_CLASSES_ROOT\CLSID\{FEF335C1-45C7-4881-BD3F-EFF4DE739B68}\InprocServer32' -ea 0).'(default)'")
