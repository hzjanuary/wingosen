---
name: Ngó Sen settings (Windows)
description: A Windows 11 settings window in the system's Fluent look, with the same few Ngó Sen marks as the Linux window.
colors:
  enamel: "#1c6b5f"
  enamel-dark: "#247b6c"
  on-enamel: "#f0f5ee"
  saved-bg: "#e1efe9"
  saved-bg-dark: "#183a33"
  saved-border: "#1c6b5f"
  saved-border-dark: "#3f9c8b"
typography:
  family: "system font (Segoe UI Variable)"
  wordmark: "26px, regular"
  page-title: "28px, semibold"
  typed: "17px"
---

# Design: Ngó Sen settings window on Windows

The Linux window's design (`DESIGN.md` in ngosen/ngosen) carried over to Windows: the window looks
like Windows 11 Settings, and Ngó Sen shows itself only in four marks. WPF UI 4 supplies the Fluent
controls, Mica backdrop and light/dark switching; this file says what differs from its defaults.

Mockup the layout was approved from: <https://claude.ai/artifact/HYtXRRyDcL3CJYPvzT8ATr>.

## Rules

1. **Native first.** WPF UI's controls and theme dictionaries, no restyled combo boxes or text
   boxes. The window follows the system's light, dark and high-contrast themes
   (`SystemThemeWatcher`, accents not updated).
2. **Enamel is the accent.** `App.ApplyAccent` sets enamel (enamel-dark in the dark theme) as the
   accent whatever accent Windows uses; high contrast keeps the system's colours.
3. **Four brand marks.**
   - The app icon in the title bar (`ngosen.ico`, `ngosen-256.png`, from the Linux icon).
   - The wordmark "Ngó Sen" at the top of the navigation pane, 26px, with diacritics, never bold.
   - The typing mode (Tự chọn, Gõ Sen, Gạch chân) as a segmented row; the checked button is filled
     enamel with `on-enamel` text (system highlight colours in high contrast). Gạch chân chosen here
     shows the underline; compositions the input method picks by itself (Chromium, Word) do not.
     WPF UI would pick black text on enamel-dark (4.1:1); on-enamel gives 4.6:1 there and 5.7:1 on
     enamel.
   - Typed text at 17px: the keys-to-result example under Kiểu gõ and the Gõ thử field.
4. **Changes save at once.** No OK or Apply. A change writes `HKCU\Software\wingosen`, then bumps
   a global TSF compartment so every running copy of the input method reads its settings again.
   A message over the bottom of the page says "Đã lưu “<setting>”." with Hoàn tác (`saved-*`
   colours); it leaves after 5 seconds unless the pointer or focus is on it. Ctrl+Z undoes the
   last change while the window is open, since Tab cannot reach the message in time.
5. **One table of settings.** `keys.tsv` lists each setting the window edits, with its type,
   default and values. The window embeds it; a Linux test checks the input method reads the same
   names and defaults.

## Layout

- Window 1040×700 (min 900×480: the navigation pane and the mode row both fit), title bar 40px,
  navigation pane 288px.
- Pages: Gõ chữ now; Gõ tắt, Phím, Giao diện, Kiểm tra máy, Giới thiệu come with later changes.
- Page: title, then one card per setting (label, one line of help or an example, the control on
  the right). Gõ thử sits apart below the settings.

## Keyboard

- Tab: navigation item, mode row (one stop, at the checked button), Kiểu gõ, Cách bỏ dấu, Gõ thử.
  Cards are not stops.
- Arrows in the mode row move and choose, wrapping around, like Windows' radio groups.
- Focused mode button: a 2px ring outside the button in the text colour; the library's thin ring
  does not show on the enamel fill.

## Not here

The tray menu opens the window ("Cài đặt…") except in app-container processes such as Start
search, which may not start programs; the item is left out there.
