//! What Theo ứng dụng does: the open apps, the form and the saved rules.
use super::*;
use crate::apps::{self, App as Program, Form};
use crate::store::Area;
use crate::sys::text_at;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use wingosen_typing::{app_exe, with_app_rule, without_app_rule};

fn saved() -> Vec<String> {
    store::list(&User, Area::Main, apps::NAME)
}

/// The saved rules and the open apps, read again.
pub fn read() {
    let rules = apps::rules(&saved());
    // An open list keeps its rows: a click must pick what it shows.
    let open = with(|a| a.popup.is_none()).unwrap_or(false).then(open_apps);
    with(|a| {
        if a.state.rules != rules {
            let entries = rules
                .iter()
                .map(|r| {
                    (
                        r.exe.clone(),
                        format!(
                            "{}: {}",
                            Program { exe: r.exe.clone(), name: r.name.clone() }.label(),
                            apps::summary(r)
                        ),
                    )
                })
                .collect();
            if a.state.form.editing.as_ref().is_some_and(|e| !rules.iter().any(|r| r.exe == *e)) {
                a.state.form = Form::default();
            }
            a.state.rules = rules;
            lists::fill(a, "apps", entries);
        }
        if let Some(open) = open {
            a.state.apps = open;
        }
        a.state.keep_app();
    });
}

/// A pick in one of the form's boxes.
pub fn pick(hwnd: HWND, id: Id, row: usize) {
    let hint = |a: &mut App| a.state.form.edit(&a.state.rules).hint;
    let was = with(hint);
    with(|a| match id {
        apps::APP => {
            let app = row.checked_sub(1).and_then(|n| a.state.apps.get(n)).cloned();
            a.state.choose_app(app);
        }
        apps::VIETNAMESE => a.state.form.vietnamese = row,
        apps::METHOD => a.state.form.method = row,
        _ => a.state.form.charset = row,
    });
    refresh(hwnd);
    // The line under the boxes tells why some lock and why the button is off; readers skip both.
    if let Some(now) = with(hint).filter(|now| was.as_ref() != Some(now)) {
        access::announce(hwnd, &now);
    }
}

pub fn choose_file(hwnd: HWND) {
    let kinds = "Ứng dụng (*.exe)|*.exe";
    let Some((path, _)) = macros_page::pick_file(hwnd, "Chọn tệp của ứng dụng", kinds, None) else { return };
    let Some(exe) = path.file_name().and_then(|n| n.to_str()).and_then(app_exe).filter(|e| e.ends_with(".exe")) else {
        return macros_page::tell(hwnd, "Hãy chọn tệp .exe của ứng dụng.");
    };
    let name = description(&path).unwrap_or_else(|| exe.clone());
    with(|a| {
        a.state.choose_app(Some(Program { exe, name }));
        a.state.keep_app();
    });
    refresh(hwnd);
    to_box(hwnd, apps::VIETNAMESE);
}

fn to_box(hwnd: HWND, id: Id) {
    let ring = with(|a| a.ring) == Some(true);
    focus(hwnd, Act { kind: Kind::Choice, id, row: 0 }, ring);
}

fn write(hwnd: HWND, next: impl FnOnce(&[String]) -> Vec<String>, done: &str) -> bool {
    // Read in the turn: another window may have saved since this one looked.
    let kept = in_turn(|| store::save_list(&mut User, Area::Main, apps::NAME, &next(&saved())));
    show_saved(hwnd, kept, done, "Không lưu được cài đặt theo ứng dụng: Windows không cho ghi cài đặt.")
}

pub fn save(hwnd: HWND) {
    let Some(Some(rule)) = with(|a| a.state.form.rule()) else { return };
    if write(hwnd, |all| with_app_rule(all, &rule), &format!("Đã lưu cài đặt riêng của {}.", rule.name)) {
        stop(hwnd);
    }
}

/// Empties the form, whether a rule was being changed or added. One changed from the list goes back to its row.
pub fn stop(hwnd: HWND) {
    let row = with(|a| {
        let exe = std::mem::take(&mut a.state.form).editing?;
        (0..a.state.shown("apps").len() as u32).find(|&r| a.row_key("apps", r) == exe)
    });
    refresh(hwnd);
    match row.flatten() {
        Some(row) => {
            let ring = with(|a| a.ring) == Some(true);
            focus(hwnd, Act { row, ..push("app-edit") }, ring);
        }
        None => to_box(hwnd, apps::APP),
    }
}

pub fn edit(hwnd: HWND, row: u32) {
    let found = with(|a| {
        let exe = a.row_key("apps", row);
        let Some(rule) = a.state.rules.iter().find(|r| r.exe == exe) else { return false };
        a.state.form = Form { editing: Some(exe), ..Form::of(rule) };
        a.state.keep_app();
        // The form is above the list.
        a.scroll = 0;
        true
    });
    if found == Some(true) {
        refresh(hwnd);
        to_box(hwnd, apps::VIETNAMESE);
    }
}

pub fn delete(hwnd: HWND, row: u32) {
    let Some(Some((exe, name))) = with(|a| {
        let exe = a.row_key("apps", row);
        a.state.rules.iter().find(|r| r.exe == exe).map(|r| (exe, r.name.clone()))
    }) else {
        return;
    };
    // `read` empties the form if this was the one being changed.
    write(hwnd, |all| without_app_rule(all, &exe), &format!("Đã xoá cài đặt riêng của {name}."));
    lists::keep_focus(hwnd, "apps");
}

/// The apps with a window, by name. A window's own process is not always the one typed in: Windows
/// shows consoles as the program in them, and Store apps inside a frame of its own.
fn open_apps() -> Vec<Program> {
    unsafe extern "system" fn each(hwnd: HWND, all: LPARAM) -> i32 {
        unsafe { (*(all as *mut Vec<HWND>)).push(hwnd) };
        1
    }
    let mut windows: Vec<HWND> = vec![];
    unsafe { EnumWindows(Some(each), &mut windows as *mut _ as LPARAM) };
    let mut all: Vec<Program> = vec![];
    for app in windows.into_iter().filter_map(program) {
        if !all.iter().any(|a| a.exe == app.exe) {
            all.push(app);
        }
    }
    all.sort_by_cached_key(|a| a.name.to_lowercase());
    all
}

fn class(hwnd: HWND) -> String {
    let mut s = [0u16; 256];
    let n = unsafe { GetClassNameW(hwnd, s.as_mut_ptr(), s.len() as i32) };
    String::from_utf16_lossy(&s[..n.max(0) as usize])
}

fn pid(hwnd: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    pid
}

fn program(hwnd: HWND) -> Option<Program> {
    let mut title = [0u16; 128];
    let (n, owned, style) = unsafe {
        if IsWindowVisible(hwnd) == 0 {
            return None;
        }
        // Not GetWindowText on a hung app's window: this reads the copy Windows keeps.
        let n = InternalGetWindowText(hwnd, title.as_mut_ptr(), title.len() as i32);
        (n, !GetWindow(hwnd, GW_OWNER).is_null(), GetWindowLongW(hwnd, GWL_EXSTYLE) as u32)
    };
    if n <= 0 || owned || style & WS_EX_TOOLWINDOW != 0 {
        return None;
    }
    let title = String::from_utf16_lossy(&title[..n as usize]);
    let (mut from, mut framed) = (pid(hwnd), false);
    if from == unsafe { GetCurrentProcessId() } {
        return None;
    }
    match class(hwnd).as_str() {
        "Progman" => return None,
        "ConsoleWindowClass" => {
            return Some(Program { exe: "conhost.exe".into(), name: "Cửa sổ dòng lệnh".into() });
        }
        frame @ ("ApplicationFrameWindow" | "Windows.UI.Core.CoreWindow") => {
            // Kept hidden by Windows while the app sleeps or, as Start, is closed.
            let mut cloaked = 0u32;
            unsafe { DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as u32, &mut cloaked as *mut _ as _, 4) };
            if cloaked != 0 {
                return None;
            }
            if frame == "ApplicationFrameWindow" {
                let core = w!("Windows.UI.Core.CoreWindow");
                let mut inner = unsafe { FindWindowExW(hwnd, null_mut(), core, null()) };
                if inner.is_null() {
                    // Taken out of the frame while that is minimized; the title is the same.
                    inner = unsafe { FindWindowExW(null_mut(), null_mut(), core, wide(&title).as_ptr()) };
                }
                if inner.is_null() {
                    return None;
                }
                (from, framed) = (pid(inner), true);
            }
        }
        _ => {}
    }
    let path = program_path(from)?;
    let exe = app_exe(path.file_name()?.to_str()?)?;
    // Some Store apps name themselves nowhere but in the title.
    let name = description(&path).unwrap_or_else(|| if framed { title } else { exe.clone() });
    Some(Program { exe, name })
}

fn program_path(pid: u32) -> Option<PathBuf> {
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if process.is_null() {
        return None;
    }
    let process = sys::Handle(process);
    let mut path = vec![0u16; 32768];
    let mut n = path.len() as u32;
    let read = unsafe { QueryFullProcessImageNameW(process.0, 0, path.as_mut_ptr(), &mut n) };
    (read != 0).then(|| String::from_utf16_lossy(&path[..n as usize]).into())
}

/// What the program calls itself: its description, as in Task Manager, or else its product. Kept, as
/// the open apps are listed at each return to the window.
fn description(path: &Path) -> Option<String> {
    thread_local!(static KNOWN: RefCell<BTreeMap<PathBuf, Option<String>>> = const { RefCell::new(BTreeMap::new()) });
    KNOWN.with_borrow_mut(|known| known.entry(path.into()).or_insert_with(|| read_description(path)).clone())
}

fn read_description(path: &Path) -> Option<String> {
    let file = wide(path.to_str()?);
    unsafe {
        let size = GetFileVersionInfoSizeW(file.as_ptr(), null_mut());
        if size == 0 {
            return None;
        }
        // u32 for the alignment of what is in it.
        let mut info = vec![0u32; size as usize / 4 + 1];
        if GetFileVersionInfoW(file.as_ptr(), 0, size, info.as_mut_ptr().cast()) == 0 {
            return None;
        }
        let find = |what: &str| {
            let (mut at, mut n) = (null_mut(), 0);
            let there = VerQueryValueW(info.as_ptr().cast(), wide(what).as_ptr(), &mut at, &mut n) != 0;
            (there && n > 0 && !at.is_null()).then_some((at, n))
        };
        let (at, n) = find(r"\VarFileInfo\Translation")?;
        if n < 4 {
            return None;
        }
        let [language, page] = *at.cast::<[u16; 2]>();
        let text = |what: &str| {
            // Notepad and Paint on Windows 11 declare no language but keep their texts under US English.
            let (at, _) = [(language, page), (0x0409, 0x04b0), (0x0409, 0x04e4)]
                .into_iter()
                .find_map(|(l, p)| find(&format!(r"\StringFileInfo\{l:04x}{p:04x}\{what}")))?;
            Some(text_at(at.cast()))
        };
        apps::own_name(path.file_name()?.to_str()?, [text("FileDescription"), text("ProductName")])
    }
}
