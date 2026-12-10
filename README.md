# wingosen

A Vietnamese input method for Windows, built as a Text Services Framework (TSF)
text service. Windows lists it as "Ngó Sen": wingosen is only the repository name.
Words are corrected in place, without an underlined composition, wherever the app
allows it; where a composition is needed it is drawn without an underline.

Status: test builds. x64 and x86 DLLs (32-bit apps such as WPS Office load the x86 one).

## Typing

- Input methods: Telex, VNI, Telex + VNI, Telex + VNI + VIQR, VIQR and Microsoft layout.
  Tones go in the modern place by default (`hoà`, `thuý`); the old style is a setting.
- Ctrl+Shift tapped on their own switches between Vietnamese and English, as does a click
  on the taskbar icon (V / E). The installer turns off Windows' own Ctrl+Shift layout
  hotkey and the uninstaller puts it back. The mode is remembered across sign-ins.
- Lock key: a tap of Ctrl alone (or Shift, or off) keeps the word being typed as shown,
  so the next keys do not combine with it. Where words are rewritten in place (Notepad,
  WPF apps), each further tap swaps the word between its keys and its marks (`tiếng`,
  `tieengs`, `tiếng`), and a word shown as its keys (`tunx`) gets its marks at the first
  tap.
- Space and punctuation end a word, and an English word the keys turned Vietnamese comes
  back (`issue`, not `isue`). Where Backspace can take it back (not in terminals or Zalo,
  for example), Space also drops extra keys (`dduowjcd` gives `được `) and splits a kept
  word (`coongty` gives `công ty `); Backspace right after that Space brings the typed
  keys back.
- Macros (Gõ tắt): an abbreviation followed by Space or punctuation becomes its text,
  by default in the case the abbreviation was typed in. Enter expands it too where the
  word is rewritten in place or in a composition (Notepad, browsers, Electron apps);
  Enter itself cannot be taken back. Macros do not reach Start search
  and other app-container apps, which may not read the table.
- Chat abbreviations: common ones such as `ko` → `không` and `dc` → `được` expand,
  on by default. They expand only where Backspace can take them back (not in terminals
  or Zalo, for example), and only at Space, Enter or sentence punctuation: inside
  `ae@x` or `ko_x` they stay as typed. Shift+Space is left to the app. Backspace right after brings the abbreviation back; taken back
  twice, it stays as typed from then on (listed in
  `%LOCALAPPDATA%\NgoSen\kept-chat-shorthand`). A macro with the same abbreviation wins.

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

- Gõ chữ: input method, tone placement, a field to try them.
- Gõ tắt: macros on/off, capitalization, chat abbreviations on/off and the list of kept
  ones, and the macro table with search, import and export.
- Phím: the lock key; shows the Ctrl+Shift switch.
- Giao diện: colour icons or plain V / E letters in the taskbar.
- Kiểm tra máy: checks what the installer set up, the Log switch, and a copyable report.
- Giới thiệu: version, website, where to report a problem, credits.

The settings live in `HKCU\Software\NgoSen` (`settings/keys.tsv` lists the ones the window
edits); the macro table is in its `Macros` subkey.

`Log` (DWORD): `0` off (default), `1` writes events to `%LOCALAPPDATA%\NgoSen\ime.log`,
`2` adds one line per key decision. The log holds events and counts, never typed text or
macro lines.

`Mode` (string, not in the window): `auto` (default), `inplace` or `composition` forces
one way of editing in every app.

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
tools/package.sh                # both DLLs, settings window and scripts in dist/ngosen-<version>-<stamp>/
```

## Install a test build

Copy the `dist/ngosen-…` folder to Windows and run `install.cmd`. It asks for
administrator rights, installs to `C:\Program Files\NgoSen` (the x86 DLL to
`C:\Program Files (x86)\NgoSen`), registers the DLLs as `ngosen-tsf-*.dll` and adds
Ngó Sen to the Vietnamese input methods of the current user. Each build has a new DLL
name, since a DLL loaded in a running app cannot be overwritten. Switch with Win+Space.
`uninstall.cmd` removes it.

On a machine without Vietnamese in the language list, restart Windows (or sign out and in)
once after installing: until then Windows keeps the Vietnamese keyboard layout under
Ngó Sen and the number row types Vietnamese letters.

## License

GPL-3.0-only. The typing core comes from `ngosen-bamboo` in
[ngosen/ngosen](https://github.com/ngosen/ngosen) (LGPL-2.1-or-later), which builds on
[bamboo-core](https://github.com/bamboo-vi/bamboo-core) (MIT).
