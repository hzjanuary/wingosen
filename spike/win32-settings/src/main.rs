//! Step 0 of the settings window in Rust: every page on plain Windows calls, nothing saved.
//! win32-spike <light|dark|contrast|system> <0-6|learned|mine> [scale, 0 for the screen's] [state,state]
//! States: open (every group), dialog, toast, popup=<choice>, scroll=<n>, bench (all pages shown once).
#![windows_subsystem = "windows"]
mod access;
mod draw;
mod pages;
use draw::{Canvas, colorref};
use pages::*;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::DataExchange::IsClipboardFormatAvailable;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows_sys::Win32::UI::Controls::Dialogs::*;
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::w;

/// Runs an action after the present message, as a screen reader's call must not wait on a file dialog.
const LATER: u32 = WM_APP + 1;

#[derive(Clone, Copy)]
struct Colors { dark: bool, pane: u32, pane_ink: u32, pane_on: u32, pane_on_ink: u32, pane_soft: u32, paper: u32, ink: u32, soft: u32, hair: u32, edge: u32, field: u32, tint: u32, accent: u32, on: u32, on_ink: u32, act: u32, act_ink: u32, bad: u32 }
const LIGHT: Colors = Colors { dark: false, pane: 0x1c6b5f, pane_ink: 0xffffff, pane_on: 0x125247, pane_on_ink: 0xffffff, pane_soft: 0xd8ebe5, paper: 0xffffff, ink: 0x17211f, soft: 0x50605c, hair: 0xdde5e2, edge: 0x75857f, field: 0xffffff, tint: 0xe6f1ed, accent: 0x1c6b5f, on: 0x1c6b5f, on_ink: 0xffffff, act: 0x1c6b5f, act_ink: 0xffffff, bad: 0xb3261e };
const DARK: Colors = Colors { dark: true, pane: 0x0f3a33, pane_ink: 0xffffff, pane_on: 0x1d5a4f, pane_on_ink: 0xffffff, pane_soft: 0xb9d6ce, paper: 0x131a18, ink: 0xe9f0ed, soft: 0xa3b3ae, hair: 0x2a3733, edge: 0x6b7f79, field: 0x1b2421, tint: 0x18302a, accent: 0x6fcbb8, on: 0x2f8f7e, on_ink: 0xffffff, act: 0x247b6c, act_ink: 0xffffff, bad: 0xf2a09a };

/// High contrast: the user's own colours, nothing of ours.
fn contrast() -> Colors {
    let c = |i| colorref(unsafe { GetSysColor(i) });
    let (paper, ink, on, on_ink) = (c(COLOR_WINDOW), c(COLOR_WINDOWTEXT), c(COLOR_HIGHLIGHT), c(COLOR_HIGHLIGHTTEXT));
    Colors { dark: false, pane: paper, pane_ink: ink, pane_on: on, pane_on_ink: on_ink, pane_soft: ink, paper, ink, soft: ink, hair: ink, edge: ink, field: paper, tint: paper, accent: ink, on, on_ink, act: on, act_ink: on_ink, bad: ink }
}
fn high_contrast() -> bool {
    unsafe {
        let mut h: HIGHCONTRASTW = std::mem::zeroed();
        h.cbSize = size_of::<HIGHCONTRASTW>() as u32;
        SystemParametersInfoW(SPI_GETHIGHCONTRAST, h.cbSize, &mut h as *mut _ as _, 0) != 0 && h.dwFlags & HCF_HIGHCONTRASTON != 0
    }
}
fn system_dark() -> bool {
    let (mut v, mut n) = (1u32, 4u32);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"), w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, null_mut(), &mut v as *mut _ as _, &mut n) };
    v == 0
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind { Page, Toggle, Choice, Option, Group, Push, Edit, Check }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Act { kind: Kind, id: &'static str, row: u32 }
/// A place in the window as a screen reader walks it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Node { Root, Nav, Body, Dialog, Text(u32), Item(Act), List(&'static str), Row(&'static str, u32) }

struct Hit { rect: RECT, clip: RECT, act: Act, name: String, help: String }
struct Place { id: &'static str, rect: RECT, clip: RECT, multi: bool }
#[derive(Clone, Copy, PartialEq)]
enum Bar { Page, List(&'static str), Field(&'static str) }
#[derive(Clone, Copy)]
struct ScrollBar { of: Bar, thumb: RECT, area: RECT, all: i32, seen: i32 }
struct ListBox { id: &'static str, rect: RECT, scroll: i32, tops: Vec<i32>, shown: Vec<usize> }
struct Popup { hwnd: HWND, act: Option<Act>, field: HWND, items: Vec<(String, u32, bool)>, at: Option<usize>, now: Option<usize> }
struct Fonts { wordmark: HFONT, title: HFONT, group: HFONT, label: HFONT, body: HFONT, help: HFONT, typed: HFONT, field: HFONT, icon: HFONT }
type Rows = (i32, Vec<usize>);

struct App {
    force: String, look: Colors, hc: bool, scale: f32, page: usize, sub: Option<&'static str>, scroll: i32, height: i32, view: RECT,
    on: BTreeMap<&'static str, bool>, pick: BTreeMap<&'static str, usize>,
    macros: Vec<(String, String)>, words: Vec<String>, mine: Vec<String>, chat: Vec<(String, String)>,
    hits: Vec<Hit>, places: Vec<Place>, bars: Vec<ScrollBar>, texts: Vec<(RECT, String)>, flow: Vec<Node>, dflow: Vec<Node>, lists: Vec<ListBox>,
    lists_at: BTreeMap<&'static str, i32>, rows_at: BTreeMap<&'static str, u32>, measured: BTreeMap<&'static str, (Rows, Vec<i32>)>,
    hover: Option<Act>, focus: Option<Act>, ring: bool, drag: Option<(Bar, i32, i32)>,
    fonts: Fonts, fields: Vec<(&'static str, HWND)>, brush: HBRUSH, icon: HICON,
    popup: Option<Popup>, dialog: Option<&'static str>, dialog_laying: bool, dialog_at: RECT, toast: Option<String>, undo: Option<(Act, usize)>,
}

thread_local!(static APP: RefCell<Option<App>> = const { RefCell::new(None) });
/// Window calls that send messages back must be made outside.
fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

impl App {
    fn is_on(&self, id: &str) -> bool { self.on.get(id).copied().unwrap_or(false) }
    fn picked(&self, id: &str) -> usize { self.pick.get(id).copied().unwrap_or(0) }
    fn entry(&self, list: &str, i: usize) -> (String, String) {
        match list {
            "macros" => self.macros[i].clone(),
            "chat" => self.chat[i].clone(),
            "learned" => (self.words[i].clone(), String::new()),
            _ => (self.mine[i].clone(), String::new()),
        }
    }
    fn matching(&self, list: &str, find: &str) -> Vec<usize> {
        let find = if find.is_empty() { String::new() } else { self.field_text(find).to_lowercase() };
        let n = match list { "macros" => self.macros.len(), "chat" => self.chat.len(), "learned" => self.words.len(), _ => self.mine.len() };
        (0..n).filter(|&i| find.is_empty() || { let (a, b) = self.entry(list, i); a.to_lowercase().contains(&find) || b.to_lowercase().contains(&find) }).collect()
    }
    fn field(&self, id: &str) -> Option<HWND> { self.fields.iter().find(|f| f.0 == id).map(|f| f.1) }
    fn field_text(&self, id: &str) -> String {
        let Some(h) = self.field(id) else { return String::new() };
        let mut s = vec![0u16; unsafe { GetWindowTextLengthW(h) } as usize + 1];
        let n = unsafe { GetWindowTextW(h, s.as_mut_ptr(), s.len() as i32) };
        String::from_utf16_lossy(&s[..n as usize])
    }
    /// How many lines a field has and the first one in sight.
    fn field_lines(&self, id: &str) -> (i32, i32) {
        let Some(h) = self.field(id) else { return (0, 0) };
        unsafe { (SendMessageW(h, EM_GETLINECOUNT, 0, 0) as i32, SendMessageW(h, EM_GETFIRSTVISIBLELINE, 0, 0) as i32) }
    }
    fn draw_icon(&self, dc: HDC, x: i32, y: i32, size: i32) { unsafe { DrawIconEx(dc, x, y, self.icon, size, size, 0, null_mut(), DI_NORMAL) }; }
    fn list_with(&self, act: Act) -> Option<&ListBox> { let id = list_of(act.id)?; self.lists.iter().find(|l| l.id == id) }
    fn choose_look(&mut self) {
        self.hc = self.force == "contrast" || self.force == "system" && high_contrast();
        self.look = if self.hc { contrast() } else if self.force == "dark" || self.force == "system" && system_dark() { DARK } else { LIGHT };
        unsafe {
            DeleteObject(self.brush as _);
            self.brush = CreateSolidBrush(colorref(self.look.field));
        }
    }
}

fn fonts(scale: f32) -> Fonts {
    let f = |px: f32, weight: i32, name| unsafe {
        CreateFontW(-(px * scale).round() as i32, 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET as _, OUT_DEFAULT_PRECIS as _, CLIP_DEFAULT_PRECIS as _, CLEARTYPE_QUALITY as _, 0, name)
    };
    let ui = w!("Segoe UI");
    Fonts { wordmark: f(28.0, 400, ui), title: f(30.0, 600, ui), group: f(18.0, 600, ui), label: f(15.0, 600, ui), body: f(15.0, 400, ui), help: f(13.0, 400, ui), typed: f(19.0, 400, ui), field: f(21.0, 400, ui), icon: f(16.0, 400, w!("Segoe MDL2 Assets")) }
}

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

/// Lays out again after a change: scroll range, the text fields' places, and a repaint.
fn refresh(hwnd: HWND) {
    unsafe {
        let mut client: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut client);
        let dc = GetDC(hwnd);
        let place = with(|app| {
            let mut c = Canvas::new(dc, 1, 1);
            (c.w, c.h) = (client.right, client.bottom);
            layout(app, &mut c, false);
            let max = (app.height - app.view.bottom).max(0);
            if app.scroll > max || app.scroll < 0 { app.scroll = app.scroll.clamp(0, max); layout(app, &mut c, false); }
            (app.places.iter().map(|p| (p.id, p.rect, p.clip, p.multi, app.field(p.id))).collect::<Vec<_>>(), app.fields.clone(), app.dialog.is_some())
        });
        ReleaseDC(hwnd, dc);
        let Some((places, fields, covered)) = place else { return };
        for (id, h) in &fields { if covered || !places.iter().any(|p| p.0 == *id) { ShowWindow(*h, SW_HIDE); } }
        for (id, r, clip, multi, field) in places {
            if covered { break; }
            let h = field.unwrap_or_else(|| new_field(hwnd, id, multi));
            let (w, tall) = (r.right - r.left, r.bottom - r.top);
            // A child window paints over the message bar below unless it is cut there.
            let cut = r.bottom > clip.bottom;
            SetWindowRgn(h, if cut { CreateRectRgn(0, 0, w, (clip.bottom - r.top).max(0)) } else { null_mut() }, 1);
            SetWindowPos(h, null_mut(), r.left, r.top, w, tall, SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        InvalidateRect(hwnd, null(), 0);
    }
}

fn new_field(hwnd: HWND, id: &'static str, multi: bool) -> HWND {
    unsafe {
        let mut style = WS_CHILD | if multi { ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN } else { ES_AUTOHSCROLL } as u32;
        if id == "result" { style |= ES_READONLY as u32; }
        let h = CreateWindowExW(0, w!("EDIT"), null(), style, 0, 0, 10, 10, hwnd, null_mut(), GetModuleHandleW(null()) as _, null());
        let font = with(|a| { a.fields.push((id, h)); if id == "try" { a.fonts.field } else { a.fonts.body } });
        SendMessageW(h, WM_SETFONT, font.unwrap_or(null_mut()) as _, 0);
        SetWindowSubclass(h, Some(edit_proc), 1, 0);
        access::name_field(h, field_name(id).0);
        if multi { SetWindowTextW(h, wide(&"Chữ mẫu dòng này dài để thấy cách xuống dòng trong ô.\r\n".repeat(if id == "source" { 12 } else { 3 })).as_ptr()); }
        h
    }
}

/// Scrolls the page, a list or a field so that `act` is in sight.
fn reveal(act: Act) {
    with(|a| {
        if act.kind == Kind::Page || a.dialog.is_some() { return; }
        let r = if let Some(l) = a.list_with(act) {
            let (id, n) = (l.id, act.row as usize);
            if n + 1 >= l.tops.len() { return; }
            let view = l.rect.bottom - l.rect.top;
            let to = if l.tops[n] < l.scroll { l.tops[n] } else if l.tops[n + 1] > l.scroll + view { l.tops[n + 1] - view } else { l.scroll };
            let r = RECT { top: l.rect.top + l.tops[n] - to, bottom: l.rect.top + l.tops[n + 1] - to, ..l.rect };
            a.lists_at.insert(id, to);
            a.rows_at.insert(id, act.row);
            r
        } else { let Some(h) = a.hits.iter().find(|h| h.act == act) else { return }; h.rect };
        let m = (40.0 * a.scale) as i32;
        if r.top < m { a.scroll = (a.scroll + r.top - m).max(0) } else if r.bottom > a.view.bottom - m { a.scroll += r.bottom - a.view.bottom + m }
    });
}

fn focus(hwnd: HWND, act: Act, ring: bool) {
    let field = with(|a| { a.focus = Some(act); a.ring = ring; if act.kind == Kind::Edit { a.field(act.id) } else { None } }).flatten();
    if ring { reveal(act); }
    refresh(hwnd);
    unsafe { SetFocus(field.unwrap_or(hwnd)) };
    if field.is_none() { access::focused(hwnd, Node::Item(act)); }
}

fn saved(hwnd: HWND, name: &str, undo: (Act, usize)) {
    let s = format!("Đã lưu “{name}”.");
    with(|a| { a.toast = Some(s.clone()); a.undo = Some(undo); });
    unsafe { SetTimer(hwnd, 1, 8000, None) };
    access::announce(hwnd, &s);
}

fn open_page(hwnd: HWND, page: usize, sub: Option<&'static str>) {
    with(|a| { a.page = page; a.sub = sub; a.scroll = 0; a.hover = None; });
    refresh(hwnd);
    access::changed(hwnd);
}

fn act(hwnd: HWND, act: Act) {
    let name = with(|a| a.hits.iter().find(|h| h.act == act).map(|h| h.name.clone())).flatten().unwrap_or_default();
    match act.kind {
        Kind::Page => open_page(hwnd, act.row as usize, None),
        Kind::Toggle | Kind::Check => {
            let was = with(|a| { let v = a.is_on(act.id); a.on.insert(act.id, !v); v }).unwrap_or(false);
            if act.kind == Kind::Toggle { saved(hwnd, &name, (act, was as usize)); }
            refresh(hwnd);
            access::toggled(hwnd, act, was);
        }
        Kind::Group => { with(|a| { let v = a.is_on(act.id); a.on.insert(act.id, !v); }); refresh(hwnd); access::changed(hwnd); }
        Kind::Choice => open_choice(hwnd, act),
        Kind::Option => {
            let of = Act { kind: Kind::Choice, id: act.id, row: 0 };
            let name = with(|a| a.hits.iter().find(|h| h.act == of).map(|h| h.name.clone())).flatten().unwrap_or_default();
            close_popup();
            let was = with(|a| a.pick.insert(act.id, act.row as usize).unwrap_or(0)).unwrap_or(0);
            if was != act.row as usize { saved(hwnd, &name, (of, was)); }
            refresh(hwnd);
            access::picked(hwnd, of);
        }
        Kind::Edit => focus(hwnd, act, false),
        Kind::Push => pushed(hwnd, act),
    }
}

fn pushed(hwnd: HWND, act: Act) {
    match act.id {
        "learned" => { open_page(hwnd, 0, Some("learned")); focus(hwnd, push("back"), true); }
        "mine" => { open_page(hwnd, 2, Some("mine")); focus(hwnd, push("back"), true); }
        "back" => back(hwnd),
        "chat-view" => { with(|a| { let v = a.is_on("chat-open"); a.on.insert("chat-open", !v); }); refresh(hwnd); access::changed(hwnd); }
        "remove" => { with(|a| a.on.insert("fixed", true)); refresh(hwnd); access::changed(hwnd); }
        "swap" => { with(|a| { let (f, t) = (a.picked("from"), a.picked("to")); a.pick.insert("from", t); a.pick.insert("to", f); }); refresh(hwnd); }
        "forget" => { with(|a| a.dialog = Some("forget")); refresh(hwnd); access::changed(hwnd); focus(hwnd, push("dialog-cancel"), true); }
        "dialog-ok" | "dialog-cancel" => { with(|a| a.dialog = None); refresh(hwnd); access::changed(hwnd); focus(hwnd, push("forget"), true); }
        "undo" => {
            if let Some((what, was)) = with(|a| a.undo.take()).flatten() {
                with(|a| { if what.kind == Kind::Toggle { a.on.insert(what.id, was != 0); } else { a.pick.insert(what.id, was); } a.toast = None; });
                focus(hwnd, what, true);
            }
        }
        "import" | "restore-file" => unsafe {
            let mut path = [0u16; 1024];
            let mut o: OPENFILENAMEW = std::mem::zeroed();
            (o.lStructSize, o.hwndOwner, o.lpstrFile, o.nMaxFile) = (size_of::<OPENFILENAMEW>() as u32, hwnd, path.as_mut_ptr(), 1024);
            o.lpstrTitle = w!("Chọn tệp");
            o.Flags = OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR;
            GetOpenFileNameW(&mut o);
        },
        "macro-delete" => {
            with(|a| if let Some(i) = a.list_with(act).map(|l| l.shown[act.row as usize]) { a.macros.remove(i); a.measured.remove("macros"); });
            refresh(hwnd);
            let left = with(|a| a.list_with(act).map_or(0, |l| l.shown.len() as u32)).unwrap_or(0);
            if left > 0 { focus(hwnd, Act { row: act.row.min(left - 1), ..act }, true); }
            access::changed(hwnd);
        }
        _ => {}
    }
}

fn back(hwnd: HWND) {
    let Some(Some(sub)) = with(|a| a.sub) else { return };
    let page = with(|a| a.page).unwrap_or(0);
    open_page(hwnd, page, None);
    focus(hwnd, push(sub), true);
}

/// The choices of `act` in a list of our own: Windows' menu stays light in the dark theme.
fn open_choice(hwnd: HWND, act: Act) {
    let Some(Some((r, now))) = with(|a| a.hits.iter().find(|h| h.act == act).map(|h| (h.rect, a.picked(act.id)))) else { return };
    let items = choices(act.id).iter().enumerate().map(|(n, s)| (s.to_string(), n as u32, true)).collect();
    let mut at = [POINT { x: r.left, y: r.top }, POINT { x: r.right, y: r.bottom }];
    unsafe { MapWindowPoints(hwnd, null_mut(), at.as_mut_ptr(), 2) };
    open_popup(hwnd, RECT { left: at[0].x, top: at[0].y, right: at[1].x, bottom: at[1].y }, items, Some(now), Some(act), null_mut());
    access::opened(hwnd, act, Act { kind: Kind::Option, id: act.id, row: now as u32 });
}

fn open_popup(owner: HWND, at: RECT, items: Vec<(String, u32, bool)>, now: Option<usize>, act: Option<Act>, field: HWND) {
    close_popup();
    unsafe {
        let dc = GetDC(owner);
        let Some((w, item, gap)) = with(|a| {
            let c = Canvas::new(dc, 1, 1);
            let px = |v: f32| (v * a.scale).round() as i32;
            (items.iter().map(|i| c.width(&i.0, a.fonts.body)).max().unwrap_or(0) + px(56.0), px(36.0), px(4.0))
        }) else { return };
        ReleaseDC(owner, dc);
        let (w, h) = (w.max(at.right - at.left), item * items.len() as i32 + 2 * gap);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(MonitorFromRect(&at, MONITOR_DEFAULTTONEAREST), &mut info);
        let work = info.rcWork;
        let y = if at.bottom + gap + h <= work.bottom { at.bottom + gap } else { (at.top - gap - h).max(work.top) };
        let x = at.left.min(work.right - w).max(work.left);
        let pop = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW, w!("NgoSenSpikeList"), null(), WS_POPUP, x, y, w, h, owner, null_mut(), GetModuleHandleW(null()) as _, null());
        // Windows 11 rounds it and draws the shadow; Windows 10 ignores this and keeps the class's shadow.
        DwmSetWindowAttribute(pop, 33, &3i32 as *const _ as _, 4);
        with(|a| a.popup = Some(Popup { hwnd: pop, act, field, items, at: now, now }));
        ShowWindow(pop, SW_SHOWNOACTIVATE);
    }
}

fn close_popup() -> bool {
    let Some(Some(p)) = with(|a| a.popup.take()) else { return false };
    unsafe { DestroyWindow(p.hwnd) };
    true
}

fn popup_choose(hwnd: HWND, n: usize) {
    let Some(Some((of, field, cmd, enabled))) = with(|a| a.popup.as_ref().and_then(|p| p.items.get(n).map(|i| (p.act, p.field, i.1, i.2)))) else { return };
    if !enabled { return; }
    match of {
        Some(c) => act(hwnd, Act { kind: Kind::Option, id: c.id, row: n as u32 }),
        None => { close_popup(); unsafe { if cmd == EM_SETSEL { SendMessageW(field, EM_SETSEL, 0, -1); } else { SendMessageW(field, cmd, 0, 0); } } }
    }
}

/// Keys while a list is open; the focus stays where it was.
fn popup_key(hwnd: HWND, vk: u16) {
    let Some(Some((at, items, of, pop))) = with(|a| a.popup.as_ref().map(|p| (p.at, p.items.clone(), p.act, p.hwnd))) else { return };
    let n = items.len();
    let to = match vk {
        VK_ESCAPE | VK_TAB => { close_popup(); if let Some(o) = of { access::picked(hwnd, o); } return; }
        VK_RETURN | VK_SPACE => { match at { Some(i) => popup_choose(hwnd, i), None => { close_popup(); } } return; }
        VK_DOWN => Some(at.map_or(0, |i| (i + 1).min(n - 1))),
        VK_UP => Some(at.map_or(n - 1, |i| i.saturating_sub(1))),
        VK_HOME => Some(0),
        VK_END => Some(n - 1),
        _ => {
            let first = |i: usize| items[i].0.chars().next().map(|c| match c { 'Đ' => 'D', 'Ừ' | 'Ư' => 'U', c => c.to_ascii_uppercase() });
            let from = at.map_or(0, |i| i + 1);
            (0..n).map(|i| (from + i) % n).find(|&i| first(i) == char::from_u32(vk as u32))
        }
    };
    let Some(to) = to else { return };
    with(|a| if let Some(p) = &mut a.popup { p.at = Some(to) });
    unsafe { InvalidateRect(pop, null(), 0) };
    if let Some(o) = of { access::focused(hwnd, Node::Item(Act { kind: Kind::Option, id: o.id, row: to as u32 })); }
}

unsafe extern "system" fn popup_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let y = (lp >> 16) as i16 as i32;
    let row = |y: i32| with(|a| { let (g, h) = ((4.0 * a.scale).round() as i32, (36.0 * a.scale).round() as i32); (y >= g).then(|| ((y - g) / h) as usize).filter(|n| a.popup.as_ref().is_some_and(|p| *n < p.items.len())) }).flatten();
    unsafe {
        match msg {
            WM_MOUSEACTIVATE => MA_NOACTIVATE as _,
            WM_ERASEBKGND => 1,
            WM_MOUSEMOVE => {
                let to = row(y);
                if to.is_some() && with(|a| a.popup.as_mut().is_some_and(|p| std::mem::replace(&mut p.at, to) != to)) == Some(true) { InvalidateRect(hwnd, null(), 0); }
                0
            }
            WM_LBUTTONUP => { if let Some(n) = row(y) { popup_choose(GetWindow(hwnd, GW_OWNER), n); } 0 }
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let dc = BeginPaint(hwnd, &mut ps);
                let mut r: RECT = std::mem::zeroed();
                GetClientRect(hwnd, &mut r);
                with(|a| {
                    let Some(p) = &a.popup else { return };
                    let k = a.look;
                    let px = |v: f32| (v * a.scale).round() as i32;
                    let mut c = Canvas::new(dc, r.right, r.bottom);
                    c.fill(r, 0, k.field);
                    c.stroke(r, 0, px(1.0).max(1), if k.dark || a.hc { k.edge } else { k.hair });
                    for (n, (s, _, enabled)) in p.items.iter().enumerate() {
                        let top = px(4.0) + n as i32 * px(36.0);
                        let row = RECT { left: px(4.0), top, right: r.right - px(4.0), bottom: top + px(36.0) };
                        let on = p.at == Some(n) && *enabled;
                        if on { c.fill(row, px(4.0), if a.hc { k.on } else { k.tint }); }
                        let ink = if on && a.hc { k.on_ink } else if *enabled { k.ink } else { k.edge };
                        let mid = (row.top + row.bottom) / 2;
                        c.line(s, a.fonts.body, ink, px(12.0), mid, r.right - px(24.0));
                        if p.now == Some(n) { c.line("\u{E73E}", a.fonts.icon, if a.hc { ink } else { k.accent }, r.right - px(32.0), mid, px(24.0)); }
                    }
                    BitBlt(dc, 0, 0, r.right, r.bottom, c.dc, 0, 0, SRCCOPY);
                });
                EndPaint(hwnd, &ps);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

fn hit(x: i32, y: i32) -> Option<Act> {
    let inside = |r: &RECT| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
    with(|a| a.hits.iter().rev().find(|h| inside(&h.rect) && inside(&h.clip)).map(|h| h.act))?
}

/// Tab and Shift+Tab: the page's name, then the page from top to bottom. A long list is one stop.
fn next(hwnd: HWND, back: bool) {
    let to = with(|a| {
        let mut order = vec![];
        if a.dialog.is_none() { order.push(Act { kind: Kind::Page, id: "page", row: a.page as u32 }); }
        for n in if a.dialog.is_some() { &a.dflow } else { &a.flow } {
            match *n {
                Node::Item(act) => order.push(act),
                Node::List(id) => if let Some(l) = a.lists.iter().find(|l| l.id == id && !l.shown.is_empty()) {
                    order.push(Act { kind: Kind::Push, id: row_buttons(id)[0].0, row: a.rows_at.get(id).copied().unwrap_or(0).min(l.shown.len() as u32 - 1) });
                },
                _ => {}
            }
        }
        let same = |x: &Act, f: Act| *x == f || list_of(f.id).is_some() && list_of(x.id) == list_of(f.id) || x.kind == Kind::Page && f.kind == Kind::Page;
        let n = order.len();
        let at = a.focus.and_then(|f| order.iter().position(|x| same(x, f)));
        order[match at { None => 0, Some(i) if back => (i + n - 1) % n, Some(i) => (i + 1) % n }]
    });
    if let Some(act) = to { focus(hwnd, act, true); }
}

fn scroll_bar(hwnd: HWND, of: Bar, to: i32) {
    match of {
        Bar::Page => { with(|a| a.scroll = to); }
        Bar::List(id) => { with(|a| a.lists_at.insert(id, to)); }
        Bar::Field(id) => {
            if let Some((Some(h), (_, first))) = with(|a| (a.field(id), a.field_lines(id))) { unsafe { SendMessageW(h, EM_LINESCROLL, 0, (to - first) as isize) }; }
        }
    }
    refresh(hwnd);
}

/// The wheel moves the list under the pointer first, then the page.
fn wheel(hwnd: HWND, x: i32, y: i32, step: i32) {
    let of = with(|a| {
        if a.dialog.is_some() { return None; }
        let by = (step as f32 * a.scale * 0.8) as i32;
        let b = a.bars.iter().rev().find(|b| b.of != Bar::Page && x >= b.area.left && x < b.area.right && y >= b.area.top && y < b.area.bottom).copied();
        match b.map(|b| (b, b.of)) {
            Some((b, Bar::List(id))) => {
                let now = a.lists_at.get(id).copied().unwrap_or(0);
                let to = (now - by).clamp(0, b.all - b.seen);
                if to != now { return Some((b.of, to)); }
            }
            Some((b, Bar::Field(id))) => {
                let now = a.field_lines(id).1;
                let to = (now - step.signum() * 3).clamp(0, b.all - b.seen);
                if to != now { return Some((b.of, to)); }
            }
            _ => {}
        }
        Some((Bar::Page, a.scroll - by))
    });
    if let Some(Some((of, to))) = of { close_popup(); scroll_bar(hwnd, of, to); }
}

fn key(hwnd: HWND, vk: u16) {
    let Some((focus_, page, view, scroll, height)) = with(|a| (a.focus, a.page, a.view.bottom, a.scroll, a.height)) else { return };
    let to_scroll = match vk { VK_PRIOR => Some(scroll - view * 9 / 10), VK_NEXT => Some(scroll + view * 9 / 10), VK_HOME => Some(0), VK_END => Some(height), _ => None };
    if vk == VK_ESCAPE { return if with(|a| a.dialog.is_some()) == Some(true) { act(hwnd, push("dialog-cancel")) } else { back(hwnd) }; }
    let Some(f) = focus_ else { if let Some(to) = to_scroll { scroll_bar(hwnd, Bar::Page, to); } return };
    if let Some((id, n)) = with(|a| a.list_with(f).map(|l| (l.id, l.shown.len() as u32))).flatten() {
        let row = match vk { VK_DOWN => f.row + 1, VK_UP => f.row.saturating_sub(1), VK_NEXT => f.row + 6, VK_PRIOR => f.row.saturating_sub(6), VK_HOME => 0, VK_END => n, _ => f.row };
        let b = row_buttons(id);
        let at = b.iter().position(|b| b.0 == f.id).unwrap_or(0);
        let col = match vk { VK_LEFT => at.saturating_sub(1), VK_RIGHT => (at + 1).min(b.len() - 1), _ => at };
        let to = Act { id: b[col].0, row: row.min(n - 1), ..f };
        if to != f { return focus(hwnd, to, true); }
    }
    match (vk, f.kind) {
        (VK_SPACE | VK_RETURN, _) => { with(|a| a.ring = true); act(hwnd, f) }
        (VK_UP | VK_DOWN, Kind::Page) => {
            let to = if vk == VK_UP { page.saturating_sub(1) } else { (page + 1).min(PAGES.len() - 1) };
            open_page(hwnd, to, None);
            focus(hwnd, Act { row: to as u32, ..f }, true);
        }
        (VK_UP | VK_DOWN, Kind::Choice) => {
            let now = with(|a| a.picked(f.id)).unwrap_or(0);
            let to = if vk == VK_UP { now.saturating_sub(1) } else { (now + 1).min(choices(f.id).len() - 1) };
            if to != now { act(hwnd, Act { kind: Kind::Option, id: f.id, row: to as u32 }); }
        }
        _ => if let Some(to) = to_scroll { scroll_bar(hwnd, Bar::Page, to) },
    }
}

fn dress(hwnd: HWND) {
    if let Some((dark, fields)) = with(|a| { a.choose_look(); (a.look.dark, a.fields.clone()) }) {
        unsafe {
            let on = dark as i32;
            // 20 since Windows 10 2004, 19 before.
            if DwmSetWindowAttribute(hwnd, 20, &on as *const _ as _, 4) < 0 { DwmSetWindowAttribute(hwnd, 19, &on as *const _ as _, 4); }
            for (_, h) in fields { InvalidateRect(h, null(), 1); }
        }
    }
    close_popup();
    refresh(hwnd);
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = (lp as i16 as i32, (lp >> 16) as i16 as i32);
    unsafe {
        match msg {
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let dc = BeginPaint(hwnd, &mut ps);
                let mut r: RECT = std::mem::zeroed();
                GetClientRect(hwnd, &mut r);
                if r.right > 0 && r.bottom > 0 {
                    with(|app| {
                        // Made for this paint only, so the window keeps no picture of itself.
                        let mut c = Canvas::new(dc, r.right, r.bottom);
                        layout(app, &mut c, true);
                        BitBlt(dc, 0, 0, r.right, r.bottom, c.dc, 0, 0, SRCCOPY);
                    });
                }
                EndPaint(hwnd, &ps);
                0
            }
            WM_ERASEBKGND => 1,
            WM_GETOBJECT => access::answer(hwnd, wp, lp).unwrap_or_else(|| DefWindowProcW(hwnd, msg, wp, lp)),
            LATER => {
                let a = with(|a| { let n = wp; a.hits.iter().map(|h| h.act).find(|h| access::number(Node::Item(*h)) == n as i32) }).flatten();
                if let Some(a) = a { focus(hwnd, a, false); act(hwnd, a); }
                0
            }
            WM_SIZE => { close_popup(); refresh(hwnd); 0 }
            WM_ENTERSIZEMOVE | WM_NCLBUTTONDOWN | WM_NCRBUTTONDOWN => { close_popup(); DefWindowProcW(hwnd, msg, wp, lp) }
            WM_ACTIVATE => {
                if wp & 0xffff == 0 { close_popup(); return 0; }
                // Back to the field that had the focus, which Windows does not do for a plain window.
                let field = with(|a| a.focus.filter(|f| f.kind == Kind::Edit).and_then(|f| a.field(f.id))).flatten();
                SetFocus(field.unwrap_or(hwnd));
                0
            }
            WM_SETTINGCHANGE | WM_SYSCOLORCHANGE | WM_THEMECHANGED => { dress(hwnd); DefWindowProcW(hwnd, msg, wp, lp) }
            WM_GETMINMAXINFO => {
                let s = GetDpiForWindow(hwnd).max(96) as i32;
                (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: 640 * s / 96, y: 480 * s / 96 };
                0
            }
            WM_DPICHANGED => {
                let set = with(|a| { a.scale = (wp & 0xffff) as f32 / 96.0; a.fonts = fonts(a.scale); a.measured.clear(); a.fields.iter().map(|f| (f.1, if f.0 == "try" { a.fonts.field } else { a.fonts.body })).collect::<Vec<_>>() });
                for (h, f) in set.unwrap_or_default() { SendMessageW(h, WM_SETFONT, f as _, 1); }
                let r = &*(lp as *const RECT);
                SetWindowPos(hwnd, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                refresh(hwnd);
                0
            }
            WM_TIMER => { KillTimer(hwnd, 1); with(|a| { a.toast = None; a.undo = None; }); refresh(hwnd); 0 }
            WM_MOUSEWHEEL => {
                let mut p = POINT { x, y };
                ScreenToClient(hwnd, &mut p);
                wheel(hwnd, p.x, p.y, (wp >> 16) as i16 as i32);
                0
            }
            WM_MOUSEMOVE => {
                let drag = with(|a| a.drag.and_then(|(of, from, at)| a.bars.iter().find(|b| b.of == of).map(|b| (*b, from, at)))).flatten();
                if let Some((b, from, at)) = drag {
                    let room = b.area.bottom - b.area.top - (b.thumb.bottom - b.thumb.top);
                    let to = (at + (y - from) * (b.all - b.seen) / room.max(1)).clamp(0, b.all - b.seen);
                    scroll_bar(hwnd, b.of, to);
                    return 0;
                }
                let h = hit(x, y);
                if with(|a| std::mem::replace(&mut a.hover, h) != h) == Some(true) { InvalidateRect(hwnd, null(), 0); }
                0
            }
            WM_SETCURSOR if (lp & 0xffff) as u32 == HTCLIENT && wp as HWND == hwnd => {
                let hand = with(|a| a.hover.is_some_and(|h| h.kind != Kind::Edit)) == Some(true);
                SetCursor(LoadCursorW(null_mut(), if hand { IDC_HAND } else { IDC_ARROW }));
                1
            }
            WM_LBUTTONUP | WM_CAPTURECHANGED => {
                if with(|a| a.drag.take().is_some()) == Some(true) { ReleaseCapture(); InvalidateRect(hwnd, null(), 0); }
                0
            }
            WM_XBUTTONUP => { if (wp >> 16) as u16 == XBUTTON1 { back(hwnd); } 1 }
            WM_LBUTTONDOWN => {
                if close_popup() { return 0; }
                let on_bar = with(|a| {
                    let b = a.bars.iter().rev().find(|b| x >= b.thumb.left - 4 && x < b.thumb.right + 4 && y >= b.thumb.top && y < b.thumb.bottom)?.of;
                    let at = match b { Bar::Page => a.scroll, Bar::List(id) => a.lists_at.get(id).copied().unwrap_or(0), Bar::Field(id) => a.field_lines(id).1 };
                    a.drag = Some((b, y, at));
                    Some(b)
                });
                if on_bar.flatten().is_some() { SetCapture(hwnd); return 0; }
                if let Some(h) = hit(x, y) { focus(hwnd, h, false); if h.kind != Kind::Edit { act(hwnd, h); } }
                0
            }
            // Whoever gives the window the focus means the field that had it.
            WM_SETFOCUS => {
                if let Some(f) = with(|a| a.focus.filter(|f| f.kind == Kind::Edit).and_then(|f| a.field(f.id))).flatten() { SetFocus(f); }
                0
            }
            WM_KEYDOWN => { key(hwnd, wp as u16); 0 }
            WM_SYSKEYDOWN if wp as u16 == VK_DOWN => {
                if let Some(Some(f)) = with(|a| a.focus.filter(|f| f.kind == Kind::Choice)) { act(hwnd, f); }
                0
            }
            WM_COMMAND => {
                let (code, h) = ((wp >> 16) as u32, lp as HWND);
                let id = with(|a| a.fields.iter().find(|f| f.1 == h).map(|f| f.0)).flatten();
                if let Some(id) = id {
                    let act = Act { kind: Kind::Edit, id, row: 0 };
                    match code {
                        EN_SETFOCUS => { with(|a| a.focus = Some(act)); InvalidateRect(hwnd, null(), 0); }
                        EN_KILLFOCUS => { InvalidateRect(hwnd, null(), 0); }
                        EN_CHANGE | EN_VSCROLL => refresh(hwnd),
                        _ => {}
                    }
                }
                0
            }
            WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
                let Some((k, brush)) = with(|a| (a.look, a.brush)) else { return DefWindowProcW(hwnd, msg, wp, lp) };
                SetTextColor(wp as HDC, colorref(k.ink));
                SetBkColor(wp as HDC, colorref(k.field));
                brush as LRESULT
            }
            WM_DESTROY => { access::gone(hwnd); PostQuitMessage(0); 0 }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

/// A text field: its hint in the page's own colour, a menu of our own, and the wheel passed on.
unsafe extern "system" fn edit_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    unsafe {
        let parent = GetParent(hwnd);
        match msg {
            WM_MOUSEWHEEL => return SendMessageW(parent, msg, wp, lp),
            // A one-line field beeps at these.
            WM_CHAR if (wp == 13 || wp == 27) && GetWindowLongPtrW(hwnd, GWL_STYLE) as u32 & ES_MULTILINE as u32 == 0 => return 0,
            WM_KEYDOWN if wp as u16 == VK_ESCAPE => { SendMessageW(parent, msg, wp, lp); return 0; }
            WM_LBUTTONDOWN => { close_popup(); }
            WM_CONTEXTMENU => {
                let (mut a, mut b) = (0u32, 0u32);
                SetFocus(hwnd);
                SendMessageW(hwnd, EM_GETSEL, &mut a as *mut _ as _, &mut b as *mut _ as _);
                let locked = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32 & ES_READONLY as u32 != 0;
                let (sel, any) = (a != b, GetWindowTextLengthW(hwnd) > 0);
                let items = [
                    ("Hoàn tác", EM_UNDO, SendMessageW(hwnd, EM_CANUNDO, 0, 0) != 0),
                    ("Cắt", WM_CUT, sel && !locked),
                    ("Chép", WM_COPY, sel),
                    ("Dán", WM_PASTE, !locked && IsClipboardFormatAvailable(13) != 0),
                    ("Chọn tất cả", EM_SETSEL, any),
                ].map(|(s, m, on)| (s.to_string(), m, on)).to_vec();
                let mut p = POINT { x: lp as i16 as i32, y: (lp >> 16) as i16 as i32 };
                if lp == -1 { p = POINT { x: 0, y: 24 }; ClientToScreen(hwnd, &mut p); }
                open_popup(parent, RECT { left: p.x, top: p.y, right: p.x, bottom: p.y }, items, None, None, hwnd);
                return 0;
            }
            _ => {}
        }
        let result = DefSubclassProc(hwnd, msg, wp, lp);
        if msg == WM_PAINT && GetWindowTextLengthW(hwnd) == 0 {
            if let Some((k, font, id)) = with(|a| { let id = a.fields.iter().find(|f| f.1 == hwnd).map_or("", |f| f.0); (a.look, if id == "try" { a.fonts.field } else { a.fonts.body }, id) }) {
                let hint: Vec<u16> = field_name(id).1.encode_utf16().collect();
                let dc = GetDC(hwnd);
                let old = SelectObject(dc, font as _);
                SetTextColor(dc, colorref(k.soft));
                SetBkColor(dc, colorref(k.field));
                TextOutW(dc, 0, 0, hint.as_ptr(), hint.len() as i32);
                SelectObject(dc, old);
                ReleaseDC(hwnd, dc);
            }
        }
        // Typing or the caret may have moved the lines under the bar.
        if matches!(msg, WM_KEYUP | WM_LBUTTONUP) && GetWindowLongPtrW(hwnd, GWL_STYLE) as u32 & ES_MULTILINE as u32 != 0 { InvalidateRect(parent, null(), 0); }
        result
    }
}

fn samples() -> (Vec<(String, String)>, Vec<String>) {
    let mut macros: Vec<(String, String)> = [("vn", "Việt Nam"), ("hn", "Hà Nội"), ("sg", "Sài Gòn"), ("cty", "công ty"), ("dc", "địa chỉ"), ("tks", "cảm ơn bạn đã liên hệ, tiệm sẽ trả lời trong ngày"), ("sdt", "số điện thoại"), (">=", "≥"), ("->", "→"), ("nt", "nhắn tin"), ("gd", "gia đình"), ("ngay", "$DATE")].map(|(a, b)| (a.into(), b.into())).to_vec();
    macros.push(("dai".into(), "Một câu dài để xem dòng cao lên thế nào khi chữ thay nhiều hơn một dòng trong bảng. ".repeat(3)));
    let (heads, tails) = (["b", "ch", "đ", "gi", "h", "kh", "l", "m", "ng", "nh", "ph", "qu", "s", "th", "tr", "v", "x", "r", "n", "c"], ["ảo", "ậm", "ẫn", "ình", "oàng", "ượng", "uyên", "ến", "ọt", "ưởng", "ăng", "iệp", "úc", "ồng", "ạnh", "ầu", "ím", "ơi", "ủy", "ợp", "ân", "ế", "ữ", "ơn", "ìm"]);
    let words: Vec<String> = (0..500).map(|i| format!("{}{}", heads[i % 20], tails[i / 20])).collect();
    for i in macros.len()..500 { macros.push((format!("t{i}"), format!("{} {}", words[i], words[499 - i]))); }
    (macros, words)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    let state = |name: &str| get(3).split(',').find_map(|s| s.strip_prefix(name)).map(|s| s.trim_start_matches('=').to_string());
    unsafe {
        access::start();
        let instance = GetModuleHandleW(null());
        let icon = LoadImageW(instance as _, 1 as _, IMAGE_ICON, 256, 256, 0) as HICON;
        let small = |m| LoadImageW(instance as _, 1 as _, IMAGE_ICON, GetSystemMetrics(m), GetSystemMetrics(m), 0) as HICON;
        let class = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: instance as _, lpszClassName: w!("NgoSenSpike"), hCursor: LoadCursorW(null_mut(), IDC_ARROW), hIcon: small(SM_CXICON), hIconSm: small(SM_CXSMICON), ..std::mem::zeroed() };
        RegisterClassExW(&class);
        let list = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, style: CS_DROPSHADOW, lpfnWndProc: Some(popup_proc), hInstance: instance as _, lpszClassName: w!("NgoSenSpikeList"), hCursor: LoadCursorW(null_mut(), IDC_ARROW), ..std::mem::zeroed() };
        RegisterClassExW(&list);
        let hwnd = CreateWindowExW(0, w!("NgoSenSpike"), w!("Ngó Sen – Cài đặt"), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, CW_USEDEFAULT, CW_USEDEFAULT, 800, 600, null_mut(), null_mut(), instance as _, null());
        assert!(!hwnd.is_null());
        let scale = get(2).parse().ok().filter(|s| *s > 0.0).unwrap_or(GetDpiForWindow(hwnd) as f32 / 96.0);
        let (macros, words) = samples();
        let zero: RECT = std::mem::zeroed();
        let sub = match get(1) { "learned" => Some("learned"), "mine" => Some("mine"), _ => None };
        let mut on: BTreeMap<_, _> = ["vietnamese", "learn", "macros", "restore", "g-fix", "mine-on", "period", "chat", "update"].map(|k| (k, true)).into();
        if state("open").is_some() { for g in ["g-charset", "g-mine", "g-dash", "g-look", "g-how", "chat-open"] { on.insert(g, true); } }
        APP.with(|a| *a.borrow_mut() = Some(App {
            force: get(0).into(), look: LIGHT, hc: false, scale, page: if sub == Some("mine") { 2 } else { get(1).parse().unwrap_or(0) }, sub, scroll: state("scroll").and_then(|s| s.parse().ok()).unwrap_or(0), height: 0, view: zero,
            on, pick: [("keep", 1), ("w", 1), ("from", 1)].into(), macros, words, mine: ["tbong", "roé", "Đắk", "Kon", "phở"].map(String::from).to_vec(),
            chat: [("ko", "không"), ("dc", "được"), ("bn", "bao nhiêu"), ("vs", "với"), ("j", "gì"), ("ntn", "như thế nào"), ("mn", "mọi người"), ("bt", "bình thường"), ("cx", "cũng"), ("trc", "trước")].map(|(a, b)| (a.into(), b.into())).to_vec(),
            hits: vec![], places: vec![], bars: vec![], texts: vec![], flow: vec![], dflow: vec![], lists: vec![], lists_at: BTreeMap::new(), rows_at: BTreeMap::new(), measured: BTreeMap::new(),
            hover: None, focus: None, ring: false, drag: None, fonts: fonts(scale), fields: vec![], brush: null_mut(), icon,
            popup: None, dialog: state("dialog").map(|_| "forget"), dialog_laying: false, dialog_at: zero, toast: state("toast").map(|_| "Đã lưu “Gõ tắt”.".into()), undo: None,
        }));
        let px = |v: i32| (v as f32 * scale) as i32;
        SetWindowPos(hwnd, null_mut(), 0, 0, px(1056), px(700), SWP_NOMOVE | SWP_NOZORDER);
        dress(hwnd);
        ShowWindow(hwnd, SW_SHOW);
        if state("bench").is_some() {
            for p in 0..7 { open_page(hwnd, p, None); UpdateWindow(hwnd); }
            for (p, s) in [(0, "learned"), (2, "mine")] { open_page(hwnd, p, Some(s)); UpdateWindow(hwnd); }
            open_page(hwnd, 1, None);
            for n in 0..40 { scroll_bar(hwnd, Bar::List("macros"), n * 500); UpdateWindow(hwnd); }
        }
        if let Some(id) = state("popup") {
            UpdateWindow(hwnd);
            let of = with(|a| a.hits.iter().map(|h| h.act).find(|h| h.kind == Kind::Choice && h.id == id)).flatten();
            if let Some(of) = of { focus(hwnd, of, true); act(hwnd, of); }
        }
        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            if matches!(m.message, WM_KEYDOWN | WM_SYSKEYDOWN) && with(|a| a.popup.is_some()) == Some(true) { popup_key(hwnd, m.wParam as u16); continue; }
            if m.message == WM_KEYDOWN && m.wParam == VK_TAB as usize { next(hwnd, GetKeyState(VK_SHIFT as _) < 0); continue; }
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}
