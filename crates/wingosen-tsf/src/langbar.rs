//! The V/E button in the taskbar's input indicator: it shows the mode, a left
//! click switches it, and a right click opens a small menu.
use windows::Win32::Foundation::{E_INVALIDARG, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::HBITMAP;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::System::Ole::{CONNECT_E_ADVISELIMIT, CONNECT_E_CANNOTCONNECT, CONNECT_E_NOCONNECTION};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetActiveWindow, GetFocus};
use windows::Win32::UI::TextServices::{
    GUID_LBI_INPUTMODE, ITfLangBarItem_Impl, ITfLangBarItemButton, ITfLangBarItemButton_Impl, ITfLangBarItemSink,
    ITfMenu, ITfSource_Impl, TF_LANGBARITEMINFO, TF_LBI_CLK_LEFT, TF_LBI_CLK_RIGHT, TF_LBI_ICON,
    TF_LBI_STYLE_BTN_BUTTON, TF_LBI_STYLE_BTN_MENU, TF_LBI_STYLE_SHOWNINTRAY, TF_LBI_TEXT, TF_LBI_TOOLTIP,
    TF_LBMENUF_CHECKED, TF_LBMENUF_RADIOCHECKED, TF_LBMENUF_SEPARATOR, TF_LBMENUF_SUBMENU, TfLBIClick,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CheckMenuRadioItem, CreateIconFromResourceEx, GA_PARENT, GetAncestor, GetDesktopWindow, GetWindowThreadProcessId, CreatePopupMenu, DestroyMenu, GetSystemMetrics, HICON,
    KillTimer, LR_DEFAULTCOLOR, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MESSAGEBOX_STYLE, MF_BYCOMMAND, MF_CHECKED, MF_POPUP, MF_SEPARATOR, MF_STRING,
    MessageBoxW, PostMessageW, SM_CXSMICON, SetForegroundWindow, SetTimer, TPM_NONOTIFY, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TrackPopupMenuEx, WM_NULL,
};
use windows_core::{BSTR, GUID, HSTRING, IUnknown, Interface, PCWSTR, Ref, Result, implement, w};

use crate::sta::Sta;
use crate::{CLSID_WINGOSEN, config, guard};

const MENU_SWITCH: u32 = 1;
const MENU_ABOUT: u32 = 2;
const MENU_SETTINGS: u32 = 3;
const MENU_MACROS: u32 = 4;
const MENU_CAP_SENTENCE: u32 = 5;
const MENU_CAP_LINE: u32 = 6;
/// "Kiểu gõ" items: this plus the input method's place in the list.
const MENU_METHOD: u32 = 100;

/// One line that names the mode a click goes to.
fn switch_label(english: bool) -> &'static str {
    if english { "Chuyển sang tiếng Việt" } else { "Chuyển sang tiếng Anh" }
}

/// Cookie handed out for the one sink TSF advises.
const SINK_COOKIE: u32 = 1;

const SIZES: [i32; 6] = [16, 20, 24, 32, 40, 48];

/// CreateIconFromResourceEx wants its buffer DWORD-aligned; include_bytes!
/// promises no alignment.
#[repr(C, align(4))]
struct Aligned<B: ?Sized>(B);

macro_rules! aligned {
    ($path:expr) => {{
        static A: &Aligned<[u8]> = &Aligned(*include_bytes!($path));
        &A.0
    }};
}

macro_rules! icon_set {
    ($name:literal) => {
        [
            aligned!(concat!("../icons/", $name, "-16.png")),
            aligned!(concat!("../icons/", $name, "-20.png")),
            aligned!(concat!("../icons/", $name, "-24.png")),
            aligned!(concat!("../icons/", $name, "-32.png")),
            aligned!(concat!("../icons/", $name, "-40.png")),
            aligned!(concat!("../icons/", $name, "-48.png")),
        ]
    };
}

// Ngo Sen's colour logos, the default.
static V_COLOUR: [&[u8]; 6] = icon_set!("v");
static E_COLOUR: [&[u8]; 6] = icon_set!("e");
// Plain letters (TrayIcon=letters), one colour as Windows draws its own.
static V_WHITE: [&[u8]; 6] = icon_set!("v-white");
static V_BLACK: [&[u8]; 6] = icon_set!("v-black");
static E_WHITE: [&[u8]; 6] = icon_set!("e-white");
static E_BLACK: [&[u8]; 6] = icon_set!("e-black");

#[implement(ITfLangBarItemButton, windows::Win32::UI::TextServices::ITfSource, Agile = false)]
pub struct ModeButton {
    state: Sta<State>,
}

struct State {
    english: bool,
    sink: Option<ITfLangBarItemSink>,
    /// Switches the mode; set by the text service, cleared when it stops
    /// so the two do not keep each other alive.
    on_switch: Option<Box<dyn Fn(bool)>>,
    /// The window of the field being typed in, to hold the menu.
    window: Option<Box<dyn Fn() -> Option<HWND>>>,
    detached: bool,
}

impl ModeButton {
    pub fn new(english: bool, on_switch: Box<dyn Fn(bool)>, window: Box<dyn Fn() -> Option<HWND>>) -> Self {
        let state = State { english, sink: None, on_switch: Some(on_switch), window: Some(window), detached: false };
        Self { state: Sta::new(state) }
    }

    fn english(&self) -> bool {
        self.state.borrow().english
    }

    /// Shows the new mode in the taskbar.
    pub fn set_english(&self, english: bool) {
        let sink = {
            let mut st = self.state.borrow_mut();
            if std::mem::replace(&mut st.english, english) == english {
                return;
            }
            st.sink.clone()
        };
        let updated = sink.map(|sink| unsafe { sink.OnUpdate(TF_LBI_ICON | TF_LBI_TEXT | TF_LBI_TOOLTIP) });
        config::detail(&format!("button: now {}, update {updated:?}", if english { "E" } else { "V" }));
    }

    /// Asks the taskbar for the icon again, after TrayIcon changed.
    pub fn redraw_icon(&self) {
        let sink = self.state.borrow().sink.clone();
        // The tooltip names the switch key, which a settings change may change.
        let updated = sink.map(|sink| unsafe { sink.OnUpdate(TF_LBI_ICON | TF_LBI_TOOLTIP) });
        config::detail(&format!("button: icon redrawn, update {updated:?}"));
    }

    pub fn detach(&self) {
        let mut st = self.state.borrow_mut();
        st.on_switch = None;
        st.window = None;
        st.sink = None;
        st.detached = true;
    }

    fn switch_to(&self, english: bool) {
        if english == self.english() {
            return;
        }
        // Taken out while it runs: it calls set_english back.
        let f = self.state.borrow_mut().on_switch.take();
        if let Some(f) = f {
            f(english);
            // Not put back if detach ran meanwhile.
            let mut st = self.state.borrow_mut();
            if !st.detached {
                st.on_switch = Some(f);
            }
        }
    }

    fn label(&self) -> &'static str {
        if self.english() { "Tiếng Anh" } else { "Tiếng Việt" }
    }

    fn select(&self, id: u32) {
        match id {
            MENU_SWITCH => self.switch_to(!self.english()),
            MENU_ABOUT => show_about_later(),
            MENU_SETTINGS => run_settings(&[]),
            // The settings app flips it: two quick clicks give two flips.
            MENU_MACROS => run_settings(&["--menu-toggle", "Macros"]),
            MENU_CAP_SENTENCE => run_settings(&["--menu-toggle", "AutoCapitalizeAfterPunctuation"]),
            MENU_CAP_LINE => run_settings(&["--menu-toggle", "CapitalizeStartOfText"]),
            id if id >= MENU_METHOD => {
                if let Some(name) = wingosen_typing::offered_input_methods().nth((id - MENU_METHOD) as usize) {
                    run_settings(&["--menu-set", "InputMethod", name]);
                }
            }
            _ => {}
        }
    }

    /// Windows 11 no longer asks for the menu (InitMenu); a right click
    /// shows it here instead.
    fn popup_menu(&self, pt: &POINT) {
        // The taskbar has the focus now, so this thread's active window is
        // gone; the focused field's window is still known to TSF.
        let window = self.state.borrow_mut().window.take();
        let found = window.as_ref().and_then(|f| f());
        {
            let mut st = self.state.borrow_mut();
            if !st.detached {
                st.window = window;
            }
        }
        let me = unsafe { GetCurrentThreadId() };
        let own = |w: HWND| !w.0.is_null() && unsafe { GetWindowThreadProcessId(w, None) } == me;
        let owner = [found, Some(unsafe { GetActiveWindow() }), Some(unsafe { GetFocus() })]
            .into_iter()
            .flatten()
            .find(|&w| own(w))
            .map(highest_own_window);
        let Some(owner) = owner else {
            config::log("menu: no window to hold it");
            return;
        };
        let Ok(menu) = (unsafe { CreatePopupMenu() }) else { return };
        let switch = match crate::service::switch_key_label() {
            Some(key) => format!("{}\t{key}", switch_label(self.english())),
            None => switch_label(self.english()).to_string(),
        };
        let switch = HSTRING::from(switch);
        unsafe {
            let _ = AppendMenuW(menu, MF_STRING, MENU_SWITCH as usize, &switch);
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            // An app container can neither save a setting nor start the window.
            if !sandboxed() {
                if let Ok(methods) = CreatePopupMenu() {
                    let current = config::input_method();
                    let mut checked = None;
                    for (i, name) in wingosen_typing::offered_input_methods().enumerate() {
                        let id = MENU_METHOD + i as u32;
                        let _ = AppendMenuW(methods, MF_STRING, id as usize, &HSTRING::from(name));
                        if name == current {
                            checked = Some(id);
                        }
                    }
                    if let Some(id) = checked {
                        let _ = CheckMenuRadioItem(methods, MENU_METHOD, id, id, MF_BYCOMMAND.0);
                    }
                    // Once attached, DestroyMenu below takes the submenu with it.
                    if AppendMenuW(menu, MF_POPUP, methods.0 as usize, w!("Kiểu gõ")).is_err() {
                        let _ = DestroyMenu(methods);
                    }
                }
                let macros = if config::macros_on() { MF_STRING | MF_CHECKED } else { MF_STRING };
                let _ = AppendMenuW(menu, macros, MENU_MACROS as usize, w!("Gõ tắt"));
                if let Ok(caps) = CreatePopupMenu() {
                    let on = config::capital_options();
                    for (id, text, checked) in [
                        (MENU_CAP_SENTENCE, w!("Sau . ! ? và Enter"), on.after_punctuation),
                        (MENU_CAP_LINE, w!("Đầu dòng"), on.start_of_text),
                    ] {
                        let flags = if checked { MF_STRING | MF_CHECKED } else { MF_STRING };
                        let _ = AppendMenuW(caps, flags, id as usize, text);
                    }
                    // Once attached, DestroyMenu below takes the submenu with it.
                    if AppendMenuW(menu, MF_POPUP, caps.0 as usize, w!("Viết hoa tự động")).is_err() {
                        let _ = DestroyMenu(caps);
                    }
                }
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                let _ = AppendMenuW(menu, MF_STRING, MENU_SETTINGS as usize, w!("Cài đặt…"));
            }
            let _ = AppendMenuW(menu, MF_STRING, MENU_ABOUT as usize, w!("Giới thiệu Ngó Sen"));
            // Without it the menu stays open after a click elsewhere.
            let _ = SetForegroundWindow(owner);
            let id = TrackPopupMenuEx(
                menu,
                (TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON).0,
                pt.x,
                pt.y,
                owner,
                None,
            );
            let _ = PostMessageW(Some(owner), WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(menu);
            let err = windows::Win32::Foundation::GetLastError();
            config::detail(&format!("menu: owner {:?}, closed with {} ({err:?})", owner.0, id.0));
            if id.0 > 0 {
                self.select(id.0 as u32);
            }
        }
    }
}

impl ITfLangBarItem_Impl for ModeButton_Impl {
    fn GetInfo(&self, info: *mut TF_LANGBARITEMINFO) -> Result<()> {
        guard("GetInfo", || {
            let Some(info) = (unsafe { info.as_mut() }) else { return Err(E_INVALIDARG.into()) };
            info.clsidService = CLSID_WINGOSEN;
            info.guidItem = GUID_LBI_INPUTMODE;
            info.dwStyle = TF_LBI_STYLE_BTN_BUTTON | TF_LBI_STYLE_BTN_MENU | TF_LBI_STYLE_SHOWNINTRAY;
            info.ulSort = 0;
            info.szDescription = [0; 32];
            for (d, s) in info.szDescription.iter_mut().zip("Ngó Sen".encode_utf16()) {
                *d = s;
            }
            Ok(())
        })
    }

    fn GetStatus(&self) -> Result<u32> {
        Ok(0)
    }

    fn Show(&self, _show: windows_core::BOOL) -> Result<()> {
        Ok(())
    }

    fn GetTooltipString(&self) -> Result<BSTR> {
        guard("GetTooltipString", || {
            let tip = match crate::service::switch_key_label() {
                Some(key) => format!("Ngó Sen: {} ({key} để đổi)", self.label()),
                None => format!("Ngó Sen: {}", self.label()),
            };
            Ok(BSTR::from(tip))
        })
    }
}

impl ITfLangBarItemButton_Impl for ModeButton_Impl {
    fn OnClick(&self, click: TfLBIClick, pt: &POINT, _area: *const RECT) -> Result<()> {
        guard("OnClick", || {
            config::detail(&format!("button: click {} at {},{}", click.0, pt.x, pt.y));
            if click == TF_LBI_CLK_LEFT {
                self.switch_to(!self.english());
            } else if click == TF_LBI_CLK_RIGHT {
                self.popup_menu(pt);
            }
            Ok(())
        })
    }

    fn InitMenu(&self, menu: Ref<ITfMenu>) -> Result<()> {
        guard("InitMenu", || {
            let Some(menu) = menu.as_ref() else { return Ok(()) };
            let english = self.english();
            let add = |id: u32, flags: u32, text: &str| {
                let text: Vec<u16> = text.encode_utf16().collect();
                unsafe { menu.AddMenuItem(id, flags, HBITMAP::default(), HBITMAP::default(), &text, std::ptr::null_mut()) }
            };
            add(MENU_SWITCH, 0, switch_label(english))?;
            add(0, TF_LBMENUF_SEPARATOR, "")?;
            if !sandboxed() {
                let name: Vec<u16> = "Kiểu gõ".encode_utf16().collect();
                let mut sub = None;
                unsafe {
                    menu.AddMenuItem(0, TF_LBMENUF_SUBMENU, HBITMAP::default(), HBITMAP::default(), &name, &mut sub)?
                };
                if let Some(sub) = sub {
                    let current = config::input_method();
                    for (i, m) in wingosen_typing::offered_input_methods().enumerate() {
                        let flags = if m == current { TF_LBMENUF_RADIOCHECKED } else { 0 };
                        let text: Vec<u16> = m.encode_utf16().collect();
                        unsafe {
                            sub.AddMenuItem(
                                MENU_METHOD + i as u32,
                                flags,
                                HBITMAP::default(),
                                HBITMAP::default(),
                                &text,
                                std::ptr::null_mut(),
                            )?
                        };
                    }
                }
                add(MENU_MACROS, if config::macros_on() { TF_LBMENUF_CHECKED } else { 0 }, "Gõ tắt")?;
                let name: Vec<u16> = "Viết hoa tự động".encode_utf16().collect();
                let mut sub = None;
                unsafe {
                    menu.AddMenuItem(0, TF_LBMENUF_SUBMENU, HBITMAP::default(), HBITMAP::default(), &name, &mut sub)?
                };
                if let Some(sub) = sub {
                    let on = config::capital_options();
                    for (id, text, checked) in [
                        (MENU_CAP_SENTENCE, "Sau . ! ? và Enter", on.after_punctuation),
                        (MENU_CAP_LINE, "Đầu dòng", on.start_of_text),
                    ] {
                        let text: Vec<u16> = text.encode_utf16().collect();
                        let flags = if checked { TF_LBMENUF_CHECKED } else { 0 };
                        unsafe { sub.AddMenuItem(id, flags, HBITMAP::default(), HBITMAP::default(), &text, std::ptr::null_mut())? };
                    }
                }
                add(0, TF_LBMENUF_SEPARATOR, "")?;
                add(MENU_SETTINGS, 0, "Cài đặt…")?;
            }
            add(MENU_ABOUT, 0, "Giới thiệu Ngó Sen")?;
            Ok(())
        })
    }

    fn OnMenuSelect(&self, id: u32) -> Result<()> {
        guard("OnMenuSelect", || {
            self.select(id);
            Ok(())
        })
    }

    fn GetIcon(&self) -> Result<HICON> {
        guard("GetIcon", || {
            let english = self.english();
            let set = if !config::tray_letters() {
                if english { &E_COLOUR } else { &V_COLOUR }
            } else {
                match (english, light_taskbar()) {
                    (false, false) => &V_WHITE,
                    (false, true) => &V_BLACK,
                    (true, false) => &E_WHITE,
                    (true, true) => &E_BLACK,
                }
            };
            let want = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
            let i = SIZES.iter().position(|&s| s >= want).unwrap_or(SIZES.len() - 1);
            let size = SIZES[i];
            // The caller owns and destroys the icon.
            let icon = unsafe { CreateIconFromResourceEx(set[i], true, 0x0003_0000, size, size, LR_DEFAULTCOLOR) };
            config::detail(&format!("button: icon {} {size}px: {}", if self.english() { "E" } else { "V" }, icon.is_ok()));
            icon
        })
    }

    fn GetText(&self) -> Result<BSTR> {
        guard("GetText", || Ok(BSTR::from(self.label())))
    }
}

impl ITfSource_Impl for ModeButton_Impl {
    fn AdviseSink(&self, riid: *const GUID, unknown: Ref<IUnknown>) -> Result<u32> {
        guard("AdviseSink", || {
            if unsafe { riid.as_ref() } != Some(&ITfLangBarItemSink::IID) {
                return Err(CONNECT_E_CANNOTCONNECT.into());
            }
            if self.state.borrow().sink.is_some() {
                return Err(CONNECT_E_ADVISELIMIT.into());
            }
            let sink: ITfLangBarItemSink = unknown.ok()?.cast()?;
            // QueryInterface may have re-entered and advised another sink.
            let mut st = self.state.borrow_mut();
            if st.sink.is_some() {
                return Err(CONNECT_E_ADVISELIMIT.into());
            }
            st.sink = Some(sink);
            drop(st);
            config::detail("button: sink advised");
            Ok(SINK_COOKIE)
        })
    }

    fn UnadviseSink(&self, cookie: u32) -> Result<()> {
        guard("UnadviseSink", || {
            if cookie != SINK_COOKIE {
                return Err(CONNECT_E_NOCONNECTION.into());
            }
            self.state.borrow_mut().sink = None;
            Ok(())
        })
    }
}

/// Whether the taskbar is light, so the icon must be black.
fn light_taskbar() -> bool {
    let mut value = 0u32;
    let mut size = 4u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut value as *mut u32).cast()),
            Some(&mut size),
        )
    };
    // Unset: Windows 10 before 1903, whose taskbar is dark.
    rc.is_ok() && value == 1
}

/// The menu closes on an outside click only when held by a top-level
/// window, but it must belong to this thread: Windows 11 Notepad runs its
/// frame and its text field on different threads (ERROR_INVALID_PARAMETER).
fn highest_own_window(mut hwnd: HWND) -> HWND {
    let me = unsafe { GetCurrentThreadId() };
    loop {
        let parent = unsafe { GetAncestor(hwnd, GA_PARENT) };
        if parent.0.is_null() || parent == unsafe { GetDesktopWindow() } {
            return hwnd;
        }
        if unsafe { GetWindowThreadProcessId(parent, None) } != me {
            return hwnd;
        }
        hwnd = parent;
    }
}

/// Whether this process runs in an app container (Start search): it may
/// not start another program, so the menu leaves the settings out there
/// (measured 2026-12-09).
pub(crate) fn sandboxed() -> bool {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TokenIsAppContainer};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    let mut token = HANDLE::default();
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }.is_err() {
        return false;
    }
    let mut value = 0u32;
    let mut len = 0u32;
    let ok = unsafe {
        GetTokenInformation(token, TokenIsAppContainer, Some((&mut value as *mut u32).cast()), 4, &mut len)
    }
    .is_ok();
    unsafe {
        let _ = CloseHandle(token);
    }
    ok && value != 0
}

/// Whether this process runs with administrator rights (an app opened with
/// "Run as administrator"): it then leaves the user's learned files alone,
/// as an elevated writer in a folder the user controls could be pointed at
/// other files.
pub(crate) fn elevated() -> bool {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TokenElevation};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    let mut token = HANDLE::default();
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }.is_err() {
        // Unknown: taken as elevated, so nothing is written.
        return true;
    }
    let mut value = 0u32;
    let mut len = 0u32;
    let ok = unsafe {
        GetTokenInformation(token, TokenElevation, Some((&mut value as *mut u32).cast()), 4, &mut len)
    }
    .is_ok();
    unsafe {
        let _ = CloseHandle(token);
    }
    !ok || value != 0
}

/// The 64-bit Program Files folder, from the machine's registry: a host's
/// environment may lack or replace ProgramW6432.
fn program_files_64() -> Option<String> {
    use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RRF_SUBKEY_WOW6464KEY, RegGetValueW};
    use windows_core::w;
    let mut buf = [0u16; 512];
    let mut size = std::mem::size_of_val(&buf) as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion"),
            w!("ProgramFilesDir"),
            RRF_RT_REG_SZ | RRF_SUBKEY_WOW6464KEY,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if rc.is_err() {
        return None;
    }
    let len = (size as usize / 2).saturating_sub(1);
    Some(String::from_utf16_lossy(&buf[..len]))
}

/// Starts the settings window installed next to this DLL; a window already
/// open comes to the front instead (the window sees to that). With
/// "--menu-set <name> <value>" or "--menu-toggle <name>" it saves one
/// setting without a window, tells every app to read it, and says so when it
/// cannot. The menu saves through it rather than here: in a
/// packaged app (Notepad) Windows keeps registry writes in the package's own
/// copy, where they would hide later changes from that app, while the
/// window, started from it, runs outside the package (measured 2026-12-12).
fn run_settings(args: &[&str]) {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
    use windows::Win32::System::Threading::{
        CreateProcessW, PROCESS_CREATION_FLAGS, PROCESS_INFORMATION, STARTUPINFOW,
    };
    let mut buf = [0u16; 1024];
    let n = unsafe { GetModuleFileNameW(Some(crate::module().into()), &mut buf) } as usize;
    let dll = String::from_utf16_lossy(&buf[..n]);
    let Some(dir) = std::path::Path::new(&dll).parent() else { return };
    let mut exe = dir.join("NgoSen.Settings.exe");
    if !exe.exists()
        && let Some(pf64) = program_files_64()
    {
        exe = std::path::Path::new(&pf64).join("NgoSen").join("NgoSen.Settings.exe");
    }
    if !exe.exists() {
        crate::config::log("settings window not found");
        show_message_later("Không tìm thấy chương trình Cài đặt của Ngó Sen. Hãy cài lại Ngó Sen.");
        return;
    }
    let app: Vec<u16> = exe.as_os_str().to_string_lossy().encode_utf16().chain([0]).collect();
    let mut line = format!("\"{}\"", exe.display());
    for arg in args {
        // Names and values are the settings table's: no quotes inside.
        line.push_str(&format!(" \"{arg}\""));
    }
    let mut cmd: Vec<u16> = line.encode_utf16().chain([0]).collect();
    let si = STARTUPINFOW { cb: std::mem::size_of::<STARTUPINFOW>() as u32, ..Default::default() };
    let mut pi = PROCESS_INFORMATION::default();
    let started = unsafe {
        CreateProcessW(
            windows_core::PCWSTR(app.as_ptr()),
            Some(windows_core::PWSTR(cmd.as_mut_ptr())),
            None,
            None,
            false,
            PROCESS_CREATION_FLAGS(0),
            None,
            None,
            &si,
            &mut pi,
        )
    };
    match started {
        Ok(()) => unsafe {
            let _ = CloseHandle(pi.hProcess);
            let _ = CloseHandle(pi.hThread);
        },
        Err(e) => {
            config::log(&format!("menu: settings window did not start: {e:?}"));
            // Some hosts forbid child processes (Office can).
            show_message_later(if args.is_empty() {
                "Không mở được cửa sổ Cài đặt của Ngó Sen từ ứng dụng này."
            } else {
                "Không lưu được từ ứng dụng này. Hãy đổi trong cửa sổ Cài đặt của Ngó Sen."
            });
        }
    }
}

/// The click comes from the taskbar through a call that waits for it to
/// return; the box is shown once that call is done.
fn show_about_later() {
    let key = crate::service::switch_key_label().map(|k| format!("\n{k}: đổi Việt/Anh.")).unwrap_or_default();
    show_later(format!("Ngó Sen {}\n\nBộ gõ tiếng Việt cho Windows.{key}", env!("CARGO_PKG_VERSION")), MB_ICONINFORMATION);
}

fn show_message_later(text: &str) {
    show_later(text.to_string(), MB_ICONWARNING);
}

/// Shows a message box once the menu has closed.
fn show_later(text: String, icon: MESSAGEBOX_STYLE) {
    thread_local!(static PENDING: std::cell::RefCell<Option<(String, MESSAGEBOX_STYLE)>> = const { std::cell::RefCell::new(None) });
    unsafe extern "system" fn fire(_hwnd: HWND, _msg: u32, id: usize, _time: u32) {
        unsafe {
            let _ = KillTimer(None, id);
        }
        let Some((text, icon)) = PENDING.with(|p| p.borrow_mut().take()) else { return };
        unsafe {
            MessageBoxW(None, &HSTRING::from(text), w!("Ngó Sen"), MB_OK | icon | MB_SETFOREGROUND);
        }
    }
    PENDING.with(|p| *p.borrow_mut() = Some((text, icon)));
    unsafe {
        SetTimer(None, 0, 10, Some(fire));
    }
}
