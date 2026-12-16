# wingosen

I only **vibecode** this project.

A Vietnamese input method for Windows, built as a Text Services Framework (TSF)
text service. Windows lists it as "Ngó Sen": wingosen is only the repository name.
Words are corrected in place, without an underlined composition, wherever the app
allows it. Where a composition is needed it asks for no underline, though some apps
draw their own.

Status: test builds, for 64-bit Windows. Both an x64 and an x86 DLL are installed: 32-bit
apps such as WPS Office load the x86 one.

## Typing

- Input methods: Telex, VNI, Telex + VNI, Telex + VNI + VIQR, VIQR and Microsoft layout.
  Tones go in the modern place by default (`hoà`, `thuý`); the old style is a setting.
- Ctrl+Shift tapped on their own switches between Vietnamese and English, as does a click
  on the taskbar icon (V / E). Alt+Z or Ctrl+Space can switch instead (page Phím), or no key
  at all; the app in front then no longer gets that key. The installer turns off Windows'
  own Ctrl+Shift layout hotkey and the uninstaller puts it back. The mode is remembered
  across sign-ins.
- Cứu chữ: text typed in English by mistake (`tieengs vieetj`) is typed again with marks
  (`tiếng việt`) when the switch key turns Vietnamese on; Esc within 5 seconds puts
  it back. Only when every word takes marks and none is a common English word (`check
  this` stays), only up to a click, a shortcut or a key such as an arrow or Enter, and only
  where the text can be read back (Notepad, browsers): not in terminals, code editors
  such as VS Code, Notepad++, Zalo, Java apps, nor in password, number or address fields,
  nor with VIQR, nor after a switch from the taskbar. Off
  with the DWORD `RetypeAfterSwitch` = 0. The keys are kept in memory only.
- Lock key: a tap of Ctrl alone (or Shift, or off) keeps the word being typed as shown,
  so the next keys do not combine with it. Where words are rewritten in place (Notepad,
  WPF apps), taps in a row swap a word typed with letters only between its keys and its
  marks (`tiếng`, `tieengs`, `tiếng`); a word shown as its keys (`tunx`) gets its marks
  at the first tap. Any other key ends the swapping.
- Space and punctuation that types no mark end a word, and an English word the keys
  turned Vietnamese comes back (`issue`, not `isue`). In terminals Enter brings it back
  too (`less`, not `les`), with no macro or abbreviation. Where Backspace can take it back
  (not in terminals or Zalo, for example), Space also drops extra keys (`dduowjcd` gives
  `được `) and splits a kept word (`coongty` gives `công ty `); Backspace right after
  that Space brings back the word as it was shown before the Space (`đượcd`, `côngty`).
- Macros (Gõ tắt): an abbreviation followed by Space or punctuation becomes its text,
  by default in the case the abbreviation was typed in. Enter expands it too where the
  word is rewritten in place or in a composition (Notepad, browsers, Electron apps), not in
  terminals, Notepad++ or other apps rewritten through their window.
  Macros do not reach Start search and other app-container apps, which may not read the
  table.
- Chat abbreviations: common ones such as `ko` → `không` and `dc` → `được` expand,
  on by default, only where Backspace can take them back (not in terminals or Zalo, for
  example). They expand at Space, Enter or sentence punctuation; inside `ae@x` or `ko_x`
  they stay as typed, and Shift+Space does not expand them. Backspace right after the
  Space that expanded one brings the abbreviation back; after Enter or punctuation it
  only deletes that key. To keep one as typed for good, pick it in the settings window's
  list (stored in `%LOCALAPPDATA%\NgoSen\kept-chat-shorthand`). A macro with the same
  abbreviation wins.
- Code editors built from VS Code (VS Code, Cursor, Windsurf, Antigravity and others with
  its files): their integrated terminal is treated as a console. A field there counts as
  the terminal until it shows a key it was given (a digit, punctuation, a Backspace that
  deletes, or text after the caret), so commands never get chat abbreviations, guesses,
  dropped keys or macros at Enter; the editor's own fields may miss these for their first
  words.

## Apps

The input method picks how to rewrite a word for each app:

- Apps that expose their text to TSF (Notepad): edited in place, then read back.
- Word and PowerPoint: a composition from the first letter, so a word undoes in one step.
- Chromium windows (browsers, Electron apps, WebView2): a composition.
- IMM32 apps that report their text: rewritten through the app's window, with editor
  commands in Notepad++ and other Scintilla editors, Backspace and characters elsewhere.
- IMM32 apps that do not (Java apps, LibreOffice, WPS Office): a composition.
- Consoles (Windows Terminal, conhost, Alacritty): words rewritten with DEL characters.
- Zalo: Backspace and characters sent to its window.

## Settings window

"Ngó Sen" in the Start menu, or "Cài đặt…" in the taskbar icon's menu. Changes save at
once and reach running apps. Pages:

- Gõ chữ: input method, tone placement, where `w` types `ư` and `[ ]` type `ơ ư`, whether a
  word that starts with `/` is typed as it is, two Spaces typing ". " and `--` typing `—`, capitals
  after `. ! ?` and at the start of a line (all off, as on Linux), a field to try them.
- Gõ tắt: macros on/off, capitalization, chat abbreviations on/off with a list where each
  can be kept as typed, and the macro table with search, import and export.
- Chuyển mã: converts pasted text between Vietnamese charsets (TCVN3, VNI Windows,
  VISCII, …, to Unicode by default), with letter case and diacritic removal, and copies the
  result. A key (Ctrl+Shift+F9 or Ctrl+Alt+F9, off by default) converts the text selected in
  an app in place: in Word letter by letter, each keeping its style; elsewhere through the
  clipboard, which it gives back afterwards.
- Phím: the lock key and the switch key.
- Giao diện: colour icons or plain V / E letters in the taskbar.
- Kiểm tra máy: checks what the installer set up, warns about another Vietnamese keyboard
  in the language list or a Vietnamese typing program running (UniKey, EVKey, OpenKey,
  GoTiengViet), the Log switch, and a copyable report.
- Giới thiệu: version, website, where to report a problem, credits.

The settings live in `HKCU\Software\NgoSen` (`settings/keys.tsv` lists the ones the window
edits); the macro table is in its `Macros` subkey.

`Log` (DWORD): `0` off (default), `1` writes events to `%LOCALAPPDATA%\NgoSen\ime.log`,
`2` adds one line per key decision. The log holds events and counts, never typed text or
macro lines.

`Mode` (string, not in the window): `auto` (default), `inplace` or `composition` picks
how TSF edits a word. Terminals and the apps rewritten through their window keep their
own route.

## Layout

- `crates/wingosen-typing`: platform-independent word tracking, macros and settings rules;
  tested on Linux.
- `crates/wingosen-tsf`: the TSF DLL (Windows only).
- `settings/`: the settings window (WPF, .NET Framework 4.8).
- `installer/`: install/uninstall scripts for test builds.
- `tools/build/`: containers that cross-compile the DLL with llvm-mingw and build the
  settings window with the .NET SDK.
- `tools/vmtest/`, `crates/vmtest-probe`: measurement kit for a Windows VM.

## Build

Needs Docker for the DLLs and the settings window.

```sh
cargo test -p wingosen-typing   # on Linux
tools/build/build.sh x64        # DLL only: x64, x86 or all, into dist/
tools/package.sh                # both DLLs, settings window and scripts in dist/ngosen-<version>-<stamp>/,
                                # and dist/NgoSen-Setup-<version>.exe built from that folder
```

## Install a test build

Run `NgoSen-Setup-<version>.exe` from the account that will type with it, without
administrator rights (`/S` runs it without its window; the exit code is the scripts' own: 0
done, 3010 sign out or restart first, 2 refused before anything changed, 1 failed). It
runs the same scripts as `install.cmd` in the `dist/ngosen-…` folder, which still works
on its own. The install has two parts:
- The part for the computer asks for administrator rights. It installs to
  `C:\Program Files\NgoSen` (the x86 DLL to `C:\Program Files (x86)\NgoSen`) and
  registers the DLLs as `ngosen-tsf-*.dll` (x64) and `ngosen-tsf32-*.dll` (x86).
- The part for the user runs as you. It adds Ngó Sen to your Vietnamese input methods,
  with your settings, Ctrl+Shift and the Start menu entry.

A standard user who types another account's password at the prompt still gets Ngó Sen in
their own account. A second user on the same computer runs `install.cmd` too: when this
build is installed already, it asks for no rights. Each build has a new DLL name, since a
DLL loaded in a running app cannot be overwritten. Switch with Win+Space.

Settings > Apps lists Ngó Sen; removing it there (or with `uninstall.cmd`) works the same
way: your part first, then the computer's. Removing it from Settings > Apps keeps the words
Ngó Sen learned, for a later install; `uninstall.cmd` forgets them too. Right after an
uninstall, the next install waits for a restart: files the old DLL still had open are
deleted then.

Other keyboards the user already had under Vietnamese (Windows' own Telex, Number Key or
Vietnamese layout, or another input method) are taken off the list at install, so
Win+Space cannot land on one by mistake; if one was the default input method, Ngó Sen
becomes the default. Uninstalling puts them and the default back. Programs that hook the
keyboard themselves, such as UniKey or EVKey, cannot be turned off this way: the check page
warns while one runs.

On a machine without Vietnamese in the language list, restart Windows (or sign out and in)
once after installing: until then Windows keeps the Vietnamese keyboard layout under
Ngó Sen and the number row types Vietnamese letters.

## License

GPL-3.0-only. The typing core comes from `ngosen-bamboo` in
[ngosen/ngosen](https://github.com/ngosen/ngosen) (LGPL-2.1-or-later), which builds on
[bamboo-core](https://github.com/bamboo-vi/bamboo-core) (MIT).
