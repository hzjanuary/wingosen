# wingosen

A Vietnamese input method for Windows, built as a Text Services Framework (TSF)
text service. Words are corrected in place, without an underlined composition,
wherever the app allows it.

Status: first test build. Telex only, x64 only, no settings UI. Apps that only support
IMM32 (Notepad++, VS Code, other apps that get a transitory TSF context) do not work yet.

## Layout

- `crates/wingosen-typing` — platform-independent word tracking; tested on Linux.
- `crates/wingosen-tsf` — the TSF DLL (Windows only).
- `installer/` — install/uninstall scripts for test builds.
- `tools/build/` — container that cross-compiles the DLL with llvm-mingw.

## Build

```sh
cargo test -p wingosen-typing   # on Linux
tools/package.sh                               # DLL + scripts in dist/wingosen-<version>-<stamp>/
```

## Install a test build

Copy the `dist/wingosen-…` folder to Windows and run `install.cmd`. It asks for
administrator rights, registers the DLL and adds it to the Vietnamese
input methods of the current user. Windows lists it as "Ngó Sen": wingosen is only the
repository name. Switch with Win+Space. `uninstall.cmd` removes it.

Settings for testing live in `HKCU\Software\wingosen`:

- `Mode` (string): `auto` (default), `inplace` or `composition`.
- `Log` (DWORD): `1` writes events to `%LOCALAPPDATA%\wingosen\tsf.log`; `2` adds one line
  per key decision. Typed text is not logged except the word involved when an in-place edit
  cannot be read back.

On a machine without Vietnamese in the language list, restart Windows once after installing:
until then Windows keeps the Vietnamese keyboard layout under wingosen and the number row
types Vietnamese letters.

## License

GPL-3.0-only. The typing core comes from `ngosen-bamboo` in
[ngosen/ngosen](https://github.com/ngosen/ngosen) (LGPL-2.1-or-later), which builds on
[bamboo-core](https://github.com/bamboo-vi/bamboo-core) (MIT).
