"""Input method state, checked by typing: log lines and keyboard layout
handles cannot tell which input method a window uses (every process logs, and
the layout reads the same under wingosen and the plain keyboard)."""
import base64
import time

from vm import key, read_all, type_, u

# What the probe keys become under each state.
PROBE = {'wingosen': 'â1', 'plain': 'aa1'}
PROBE_KEYS = 'aa1'
# Under VNI "aa1" stays as typed, which cannot tell wingosen from the plain keyboard.
VNI_PROBE = ('a61', {'wingosen': 'ấ', 'plain': 'a61'})


def use_method(name):
    """Probe with keys the input method `name` composes (InputMethod setting)."""
    global PROBE, PROBE_KEYS
    if name == 'VNI':
        PROBE_KEYS, PROBE = VNI_PROBE
    else:
        PROBE_KEYS, PROBE = 'aa1', {'wingosen': 'â1', 'plain': 'aa1'}


def probe_text(app):
    from apps import clear, read
    clear(app)
    type_(PROBE_KEYS, 0.08)
    time.sleep(0.4)
    got = read(app).strip()
    clear(app)
    return got


def ensure(app, state, tries=4):
    """Press Win+Space until typing gives the state's probe result."""
    want = PROBE[state]
    got = ''
    for _ in range(tries):
        got = probe_text(app)
        # Office capitalizes it ("Â1").
        if got.lower() == want.lower():
            return
        key('WIN', ' ')
        time.sleep(1.5)
    raise RuntimeError(f'{app.name}: cannot reach {state!r}; probe typed {got!r}')


KEPT_SHORTHAND = r'$env:LOCALAPPDATA\NgoSen\kept-chat-shorthand'


def empty_shorthand_counts():
    """Empties the chat abbreviation counts every app shares, in place: a
    packaged app reaches the installer's file only."""
    return u(f'[IO.File]::WriteAllText("{KEPT_SHORTHAND}", ""); "emptied"')


def save_shorthand_counts():
    """Copies the counts aside, for `restore_shorthand_counts`."""
    return u(f'Copy-Item "{KEPT_SHORTHAND}" "{KEPT_SHORTHAND}.vmtest" -Force; "saved"')


def restore_shorthand_counts():
    """Puts back the counts `save_shorthand_counts` copied, in place."""
    return u(f'$s = "{KEPT_SHORTHAND}.vmtest"; [IO.File]::WriteAllText("{KEPT_SHORTHAND}", [IO.File]::ReadAllText($s)); '
             'Remove-Item $s; "restored"')


def shorthand_counts():
    """The counts file as one line, tabs and line ends shown."""
    return u(f'[IO.File]::ReadAllText("{KEPT_SHORTHAND}")').replace('\t', ' ').replace('\r', '').replace('\n', '; ')


MACROS_KEY = r'HKCU:\Software\NgoSen\Macros'


BACKUP_VALUE = 'TableVmtestBackup'
ABSENT_VALUE = 'TableVmtestAbsent'


def save_macro_table():
    """Copies the VM user's macro table to another value of the same key,
    inside the guest: the key keeps the private access the installer gives
    it (the table may hold addresses or account numbers), and the table never
    passes through the agent's shared files. An absent table is marked as
    such. 'saved', 'absent', 'exists' (a backup an earlier run left, kept for
    `restore_macro_table`), 'type' (not a multi-string) or 'failed'."""
    return u(f"$ErrorActionPreference = 'Stop'; try {{ "
             f"if (-not (Test-Path '{MACROS_KEY}')) {{ New-Item '{MACROS_KEY}' | Out-Null }}; "
             f"$key = Get-Item '{MACROS_KEY}'; $names = $key.GetValueNames(); "
             f"if ($names -contains '{BACKUP_VALUE}' -or $names -contains '{ABSENT_VALUE}') {{ 'exists' }} "
             f"elseif ($names -notcontains 'Table') {{ Set-ItemProperty '{MACROS_KEY}' {ABSENT_VALUE} 1 -Type DWord; 'absent' }} "
             f"elseif ($key.GetValueKind('Table') -ne 'MultiString') {{ 'type' }} "
             f"else {{ Set-ItemProperty '{MACROS_KEY}' {BACKUP_VALUE} ([string[]]$key.GetValue('Table')) -Type MultiString; 'saved' }} "
             f"}} catch {{ 'failed' }}").strip()


def restore_macro_table():
    """Puts back what `save_macro_table` kept (an absent table removed, an
    empty one kept empty), reads it back, and only then removes the copy.
    True once done."""
    return u(f"$ErrorActionPreference = 'Stop'; try {{ "
             f"$key = Get-Item '{MACROS_KEY}'; $names = $key.GetValueNames(); "
             f"if ($names -contains '{ABSENT_VALUE}') {{ "
             f"Remove-ItemProperty '{MACROS_KEY}' Table -ea 0; "
             f"if ((Get-Item '{MACROS_KEY}').GetValueNames() -contains 'Table') {{ 'mismatch' }} "
             f"else {{ Remove-ItemProperty '{MACROS_KEY}' {ABSENT_VALUE}; 'restored' }} }} "
             f"elseif ($names -contains '{BACKUP_VALUE}') {{ "
             f"$b = [string[]]$key.GetValue('{BACKUP_VALUE}'); "
             f"Set-ItemProperty '{MACROS_KEY}' Table $b -Type MultiString; "
             f"$t = [string[]](Get-Item '{MACROS_KEY}').GetValue('Table'); "
             f"if (($t -join \"`0\") -ne ($b -join \"`0\")) {{ 'mismatch' }} "
             f"else {{ Remove-ItemProperty '{MACROS_KEY}' {BACKUP_VALUE}; 'restored' }} }} "
             f"else {{ 'nothing' }} "
             f"}} catch {{ 'failed' }}").strip() == 'restored'


def set_macro_table(lines):
    """Writes a table of the suite's own ('key\\ttext' lines) and reads it
    back in the same request. Returns True once it reads as written."""
    data = base64.b64encode('\0'.join(lines).encode('utf-8')).decode()
    back = u(f"if (-not (Test-Path '{MACROS_KEY}')) {{ New-Item '{MACROS_KEY}' | Out-Null }}; "
             f"$t = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{data}')) -split \"`0\"; "
             f"Set-ItemProperty '{MACROS_KEY}' Table ([string[]]$t) -Type MultiString; "
             f"[Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes(((Get-ItemProperty '{MACROS_KEY}').Table -join \"`0\")))").strip()
    return back == data


def settings(**values):
    """HKCU\\Software\\NgoSen values, read when the service activates in an app:
    set them before opening the app. Strings are REG_SZ, ints DWORD."""
    # New-Item -Force on an existing key would wipe the other values.
    if 'InputMethod' in values:
        use_method(values['InputMethod'])
    lines = ['if (-not (Test-Path HKCU:\\Software\\NgoSen)) { New-Item HKCU:\\Software\\NgoSen | Out-Null }']
    for name, value in values.items():
        if value is None:
            lines.append(f"Remove-ItemProperty HKCU:\\Software\\NgoSen {name} -ea 0")
        elif isinstance(value, int):
            lines.append(f"Set-ItemProperty HKCU:\\Software\\NgoSen {name} {value} -Type DWord")
        else:
            lines.append(f"Set-ItemProperty HKCU:\\Software\\NgoSen {name} '{value}' -Type String")
    return u('; '.join(lines))


def input_method():
    """The InputMethod value on the VM: '' when unset, TIMEOUT if the agent did not answer."""
    return u('(Get-ItemProperty HKCU:\\Software\\NgoSen -ea 0).InputMethod')


def route_settings():
    """The values on the VM that choose how text reaches an app (Mode, Route,
    Transitory, Console and every per-app *Procs list), as 'Name=value'
    lines; '' when none is set."""
    return u("$k = Get-Item HKCU:\\Software\\NgoSen -ea 0; if ($k) { $k.GetValueNames() | "
             "Where-Object { $_ -in 'Mode','Route','Transitory','Console' -or $_ -like '*Procs' } | "
             "ForEach-Object { \"$_=$($k.GetValue($_))\" } }").strip()


def chat_shorthand():
    """The ChatShorthand value on the VM: '' when unset."""
    return u('(Get-ItemProperty HKCU:\\Software\\NgoSen -ea 0).ChatShorthand').strip()


def lock_word_key():
    """The LockWordKey value on the VM: '' when unset (Ctrl), TIMEOUT if the
    agent did not answer."""
    return u('(Get-ItemProperty HKCU:\\Software\\NgoSen -ea 0).LockWordKey').strip()


def clear_setting(name):
    """Removes the value `name` and reads it back in the same request: a
    second request would replace this one if the agent were still busy.
    Returns True once it reads as unset; TIMEOUT or a value means unverified."""
    left = u(f'Remove-ItemProperty HKCU:\\Software\\NgoSen {name} -ea 0; '
             f'"[" + (Get-ItemProperty HKCU:\\Software\\NgoSen -ea 0).{name} + "]"')
    return left == '[]'


def setting(name):
    """The value `name` on the VM as text: '' when unset, TIMEOUT if the
    agent did not answer."""
    return u(f'(Get-ItemProperty HKCU:\\Software\\NgoSen -ea 0).{name}').strip()


def setting_kind(name):
    """The registry type of the value `name` on the VM (DWord, String...):
    '' when unset, TIMEOUT if the agent did not answer."""
    return u(f"$k = Get-Item HKCU:\\Software\\NgoSen -ea 0; "
             f"if ($k -and $k.GetValueNames() -contains '{name}') {{ $k.GetValueKind('{name}') }}").strip()


def restore_setting(name, value):
    """Puts back a DWORD value read with `setting` ('' removes it) and reads
    it back in the same request. Returns True once it reads as `value`."""
    if value == '':
        return clear_setting(name)
    left = u(f'Set-ItemProperty HKCU:\\Software\\NgoSen {name} {int(value)} -Type DWord; '
             f'"[" + (Get-ItemProperty HKCU:\\Software\\NgoSen -ea 0).{name} + "]"')
    return left == f'[{int(value)}]'


def clear_input_method():
    """Removes InputMethod, see `clear_setting`."""
    use_method(None)
    return clear_setting('InputMethod')


# Names the tools check: written as given they would slip past the checks,
# while the registry matches names without case.
CHECKED_NAMES = ('GuessDiacritics', 'FixTypos', 'ShortFinals', 'ShortOnsets', 'ChatShorthand')


def parse_settings(pairs):
    """['Transitory=message', 'Log=2'] -> {'Transitory': 'message', 'Log': 2}."""
    out = {}
    for pair in pairs or []:
        name, _, value = pair.partition('=')
        name = next((n for n in CHECKED_NAMES if n.lower() == name.lower()), name)
        out[name] = int(value) if value.isdigit() else (value or None)
    return out


def installed_dll():
    return u(r"(Get-ItemProperty 'Registry::HKEY_CLASSES_ROOT\CLSID\{FEF335C1-45C7-4881-BD3F-EFF4DE739B68}\InprocServer32' -ea 0).'(default)'")
