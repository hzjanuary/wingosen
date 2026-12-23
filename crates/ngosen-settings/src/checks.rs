//! How this machine is set up for Ngó Sen, asked of Windows; the changes to its keyboard list the
//! check page offers; and the report to send with a problem.

use crate::keys;
use crate::machine::{AppLines, Check, ExtraKeyboards, NGO_SEN, PLAIN, same};
use crate::registry::{self, User, machine_text, user_value};
use crate::store::{self, Area, Registry, Value};
use crate::{dll, startup, sys};
use std::fs::File;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::TextServices::{CLSID_TF_InputProcessorProfiles, ITfInputProcessorProfiles};
use windows_core::GUID;
use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows_sys::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};
use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows_sys::Win32::System::Threading::{CREATE_NO_WINDOW, GetCurrentProcessId};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayoutList;

// Same as $Clsid and $ProfileId in installer/common.ps1.
const CLSID: GUID = GUID::from_u128(0xfef335c1_45c7_4881_bd3f_eff4de739b68);
const PROFILE: GUID = GUID::from_u128(0x4c471a3c_972c_4da5_ab01_cc2f39195df6);
const VIETNAMESE: u16 = 0x042A;
const USER_PROFILE: &str = r"Control Panel\International\User Profile";
/// The installer's note that Windows' own Vietnamese layout is still loaded (Update-SignInPending in
/// installer/common.ps1), in a
/// volatile key that goes at sign-out.
const SIGN_IN: &str = r"Software\NgoSen\SignInPending";

pub fn all() -> Vec<Check> {
    let registered = registered();
    let listed = in_keyboard_list(registered.ok);
    let works = registered.ok && listed.ok;
    let mut all = vec![
        registered,
        listed,
        ctrl_shift(),
        tray(),
        app_containers(),
        no_other_keyboard(works),
        Check::other_apps(&typing_apps()),
    ];
    if registry::user_key_exists(SIGN_IN) {
        all.insert(0, Check::sign_in());
    }
    all
}

fn registered() -> Check {
    let there = |p: &Option<String>| p.as_ref().is_some_and(|p| Path::new(p).is_file());
    let (x64, x86) = (dll::path(false), dll::path(true));
    let (ok, detail, report) = match (there(&x64), there(&x86)) {
        (true, true) => (true, "Cho cả app 64-bit và app 32-bit.", "registered, 64-bit and 32-bit"),
        (true, false) => (
            false,
            "Thiếu cho app 32-bit như WPS Office: ở đó không gõ được tiếng Việt.",
            if x86.is_none() { "32-bit not registered" } else { "32-bit file missing" },
        ),
        _ => (
            false,
            "Windows không tìm thấy bộ gõ: app không gõ được tiếng Việt.",
            if x64.is_none() { "64-bit not registered" } else { "64-bit file missing" },
        ),
    };
    Check::new("Bộ gõ đã cài vào Windows", ok, detail, report)
}

/// The languages in the user's list, each with its keyboards among other names. Only those in the
/// list: a removed one can leave its key behind.
fn languages() -> Vec<(String, Vec<String>)> {
    let names = user_value(USER_PROFILE, "Languages").and_then(|v| v.as_list()).unwrap_or_default();
    names
        .into_iter()
        .map(|name| {
            let tips = registry::user_value_names(&format!(r"{USER_PROFILE}\{name}"));
            (name, tips)
        })
        .collect()
}

/// Whether a language in the user's list, what Windows' Settings shows, holds Ngó Sen.
fn in_user_list() -> bool {
    languages().iter().any(|l| l.1.iter().any(|t| same(t, NGO_SEN)))
}

/// Whether the profile is on for this user; None when TSF cannot be asked.
fn profile_enabled() -> Option<bool> {
    unsafe {
        let profiles: ITfInputProcessorProfiles =
            CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER).ok()?;
        profiles.IsEnabledLanguageProfile(&CLSID, VIETNAMESE, &PROFILE).ok().map(|on| on.as_bool())
    }
}

/// `installed`: the input method is registered, so adding it to the list is all that is missing.
fn in_keyboard_list(installed: bool) -> Check {
    // An install that failed halfway can leave the list and TSF's flag for the profile apart.
    let listed = in_user_list();
    let on = if listed { profile_enabled() } else { Some(false) };
    let (detail, report) = match on {
        Some(true) => ("Chọn được bằng Win+Space hoặc ở thanh tác vụ.", "in the keyboard list"),
        Some(false) if !listed => (
            "Đã bị gỡ khỏi danh sách bàn phím của Windows, nên không chọn được. Mục Vietnamese của Windows chứa cả Ngó Sen: bỏ mục đó là mất Ngó Sen.",
            "not in the keyboard list",
        ),
        Some(false) => {
            ("Windows đang tắt Ngó Sen trong danh sách bàn phím, nên không chọn được.", "not in the keyboard list")
        }
        None => ("Windows không cho biết.", "keyboard list unknown"),
    };
    let addable = installed && !listed;
    let check = Check::new("Ngó Sen có trong danh sách bàn phím", on == Some(true), detail, report);
    Check { addable, by_hand: addable, ..check }
}

/// As Get-EffectiveHotkey in installer/common.ps1: 2 is Ctrl+Shift. The installer makes it Windows'
/// switch between languages, and takes it from the switch between keyboards of one language.
fn ctrl_shift() -> Check {
    let get = |name| user_value(r"Keyboard Layout\Toggle", name).and_then(|v| v.as_text());
    let layout = get("Layout Hotkey").unwrap_or("2".into());
    let language = get("Language Hotkey").or_else(|| get("Hotkey")).unwrap_or("1".into());
    let title = "Ctrl+Shift đổi tiếng Anh và tiếng Việt";
    if language == "2" && layout != "2" {
        Check::new(title, true, "Bấm Ctrl+Shift để đổi giữa tiếng Anh và Ngó Sen.", "Ctrl+Shift switches languages")
    } else {
        Check::new(
            title,
            false,
            "Ctrl+Shift của Windows đang không đổi ngôn ngữ, hoặc đang đổi bàn phím trong cùng một ngôn ngữ. Win+Space vẫn đổi được.",
            "Ctrl+Shift not Windows' language switch",
        )
    }
}

fn tray() -> Check {
    let title = "Chương trình nền của Ngó Sen đang chạy";
    let exited = user_value(r"Software\NgoSen", "TrayExited").and_then(|v| v.as_dword()) == Some(1);
    if !sys::tray_window().is_null() {
        Check::new(
            title,
            true,
            "Nó báo khi một bộ gõ khác (UniKey, EVKey…) cùng chạy, và trên Windows 10 đưa Win+Space về Ngó Sen.",
            "tray running",
        )
    } else if exited {
        let detail = "Bạn đã thoát Ngó Sen từ biểu tượng trên khay. Mở lại Ngó Sen từ menu Start để chạy tiếp.";
        Check { by_hand: true, ..Check::new(title, false, detail, "tray exited by the user") }
    } else if !startup::read() {
        let detail = "Bạn đã tắt Khởi động cùng Windows nên chương trình nền không tự chạy khi mở máy. Bật lại ở trang Gõ chữ, hoặc mở Ngó Sen từ menu Start khi cần.";
        Check { by_hand: true, ..Check::new(title, false, detail, "tray not started at sign-in") }
    } else {
        let detail = "Chương trình nền chưa chạy. Đăng xuất rồi đăng nhập lại, hoặc cài lại Ngó Sen.";
        Check::new(title, false, detail, "tray not running")
    }
}

fn app_containers() -> Check {
    let title = "Ô tìm kiếm của Start được đọc cài đặt";
    if registry::app_containers_read() {
        let detail = "Cùng kiểu gõ như các app khác. Gõ tắt thì không có ở đó.";
        Check::new(title, true, detail, "app containers granted read")
    } else {
        let detail = "Ô tìm kiếm của Start và vài app khác đang gõ theo cài đặt mặc định.";
        Check::new(title, false, detail, "app containers not granted read")
    }
}

/// Windows' own Telex or Number Key, its Vietnamese layout: the installer takes them off, but Windows'
/// Settings can add them back. `works`: Ngó Sen itself does, so taking them off leaves a Vietnamese keyboard.
fn no_other_keyboard(works: bool) -> Check {
    let others = ExtraKeyboards::new(&languages());
    let (ok, report) = (others.found.is_empty(), others.report());
    let detail = others.detail(works && !others.removable.is_empty());
    let removable = if works { others.removable } else { vec![] };
    Check { by_hand: true, removable, ..Check::new("Không có bàn phím tiếng Việt khác", ok, detail, report) }
}

/// Vietnamese typing programs that hook every key: with Ngó Sen on, a word gets its marks twice.
const TYPING_APPS: [&str; 10] = [
    "UniKeyNT.exe",
    "UniKey.exe",
    "EVKey64.exe",
    "EVKey32.exe",
    "EVKey.exe",
    "OpenKey64.exe",
    "OpenKey32.exe",
    "OpenKey.exe",
    "GoTiengViet.exe",
    "GoTiengViet64.exe",
];

/// Only this session's: a hook in another user's session cannot reach it.
fn typing_apps() -> Vec<&'static str> {
    let session = |pid| {
        let mut n = 0;
        (unsafe { ProcessIdToSessionId(pid, &mut n) } != 0).then_some(n)
    };
    let mut found = vec![];
    unsafe {
        let own = session(GetCurrentProcessId());
        let all = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if all == INVALID_HANDLE_VALUE {
            return found;
        }
        let all = sys::Handle(all);
        let mut p: PROCESSENTRY32W = std::mem::zeroed();
        p.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(all.0, &mut p);
        while more != 0 {
            let exe = String::from_utf16_lossy(p.szExeFile.split(|c| *c == 0).next().unwrap_or(&[]));
            if let Some(app) = TYPING_APPS.iter().find(|a| same(a, &exe))
                && !found.contains(app)
                && session(p.th32ProcessID) == own
            {
                found.push(*app);
            }
            more = Process32NextW(all.0, &mut p);
        }
    }
    found
}

/// The exit code of a script for the user's language list; None when PowerShell did not start. Waits
/// for as long as it takes, not for the window's thread: stopped halfway it could leave the default on
/// a keyboard no longer in the list.
fn run_script(script: &str) -> Option<i32> {
    let exe = sys::windows_folder().join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let args = ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script];
    std::process::Command::new(exe).args(args).creation_flags(CREATE_NO_WINDOW).status().ok()?.code()
}

/// As Add-TipToUser in installer/common.ps1 where Vietnamese is gone: the keyboards saved for the
/// uninstaller went with it, and a new language comes with Windows' own keyboard. That one is listed and
/// taken off again, or it could stay loaded; when that fails the list goes back to what it was, or the
/// next repair would take that keyboard for the user's own. Other keyboards stay as they are, unlike at
/// install. No double quotes: it goes on a command line.
const ADD: &str = r"
$ErrorActionPreference = 'Stop'
try {
    $ours = '{ours}'
    $saveKey = 'HKCU:\Software\NgoSen\WindowsInputMethods'
    $code = 0
    $list = Get-WinUserLanguageList
    $vi = $list | Where-Object { $_.LanguageTag -eq 'vi' } | Select-Object -First 1
    if (-not $vi) {
        if (Test-Path $saveKey) { Remove-Item $saveKey -Recurse -Force }
        $list.Add('vi')
        $vi = $list | Where-Object { $_.LanguageTag -eq 'vi' } | Select-Object -First 1
        $vi.InputMethodTips.Clear()
        $code = 3
    }
    if ($vi.InputMethodTips -inotcontains $ours) { $vi.InputMethodTips.Add($ours) }
    if ($code -eq 3) {
        $vi.InputMethodTips.Add('042A:0000042A')
        $was = Get-WinUserLanguageList
        try {
            Set-WinUserLanguageList $list -Force
            [void]$vi.InputMethodTips.Remove('042A:0000042A')
            Set-WinUserLanguageList $list -Force
        } catch { Set-WinUserLanguageList $was -Force; throw }
    } else { Set-WinUserLanguageList $list -Force }
    exit $code
} catch { exit 1 }";
const ADDED_VIETNAMESE: i32 = 3;

/// Whether the session has Windows' own Vietnamese layout, whose number row types Vietnamese letters.
fn stock_layout_loaded() -> bool {
    let mut layouts = [std::ptr::null_mut(); 64];
    let count = unsafe { GetKeyboardLayoutList(layouts.len() as i32, layouts.as_mut_ptr()) };
    layouts.iter().take(count.max(0) as usize).any(|l| *l as usize as u32 == 0x042A_042A)
}

/// Puts Ngó Sen back on the language list after the user, or Windows, took it off. Whether it is back.
pub fn add_keyboard() -> bool {
    let code = run_script(&ADD.replace("{ours}", NGO_SEN));
    // At once: whatever fails later must not hide the restart.
    if code == Some(ADDED_VIETNAMESE) && stock_layout_loaded() {
        registry::create_volatile(SIGN_IN);
    }
    // Windows' own record, not the script's word.
    matches!(code, Some(0 | ADDED_VIETNAMESE)) && in_user_list()
}

/// The list is read again here and decides: the page may be old. Saved before the list changes, added
/// to what the installer saved, so that uninstalling brings back all of them. The plain US entry comes
/// from Windows and is saved only when the user made it the default. No double quotes, as above.
const REMOVE: &str = r"
$ErrorActionPreference = 'Stop'
try {
    $ours = '{ours}'
    $plain = '{plain}'
    $saveKey = 'HKCU:\Software\NgoSen\WindowsInputMethods'
    $list = Get-WinUserLanguageList
    $vi = $list | Where-Object { $_.LanguageTag -eq 'vi' } | Select-Object -First 1
    if (-not $vi -or $vi.InputMethodTips -inotcontains $ours) { exit 2 }
    if (-not ($list | Where-Object { $_.LanguageTag -ne 'vi' -and $_.InputMethodTips.Count -gt 0 })) { exit 2 }
    $others = @($vi.InputMethodTips | Where-Object { $_ -ilike '042A:*' -and $_ -ine $ours })
    $default = [string](Get-ItemProperty 'HKCU:\Control Panel\International\User Profile').InputMethodOverride
    $keep = @($others | Where-Object { $_ -ine $plain -or $_ -ieq $default })
    if ($keep.Count -gt 0) {
        if (-not (Test-Path $saveKey)) { New-Item $saveKey -Force | Out-Null }
        $saved = @((Get-ItemProperty $saveKey).Removed | Where-Object { $_ })
        $all = $saved + @($keep | Where-Object { $saved -inotcontains $_ })
        Set-ItemProperty $saveKey 'Removed' ([string[]]$all) -Type MultiString
        if ($keep -icontains $default) { Set-ItemProperty $saveKey 'Default' $default -Type String }
    }
    foreach ($o in $others) { [void]$vi.InputMethodTips.Remove($o) }
    if ($others.Count -gt 0) { Set-WinUserLanguageList $list -Force }
    if ($default -and $others -icontains $default) { Set-WinDefaultInputMethodOverride -InputTip $ours }
    exit 0
} catch { exit 1 }";

/// Takes other Vietnamese keyboards off the language list, as the installer does. Whether `tips` are gone.
pub fn remove_keyboards(tips: &[String]) -> bool {
    if run_script(&REMOVE.replace("{ours}", NGO_SEN).replace("{plain}", PLAIN)) != Some(0) {
        return false;
    }
    let default = user_value(USER_PROFILE, "InputMethodOverride").and_then(|v| v.as_text());
    let left = ExtraKeyboards::new(&languages()).found.into_iter().filter(|f| same(&f.0, "vi")).map(|f| f.1);
    !left.chain(default).any(|l| tips.iter().any(|t| same(t, &l)))
}

/// Not tsf.log: the first test builds wrote words into that one.
fn log_file() -> PathBuf {
    sys::data_file("ime.log")
}
/// ime.log set aside past 5 MB by the input method and the tray.
fn old_log_file() -> PathBuf {
    sys::data_file("ime.old.log")
}

/// Logs that Store apps keep in their own folders: one that made the file before the shared one existed
/// keeps writing there. The set-aside one comes first: its lines are older.
fn private_logs() -> Vec<PathBuf> {
    let packages = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Packages");
    let mut files = vec![];
    for dir in std::fs::read_dir(packages).into_iter().flatten().flatten() {
        for sub in [r"LocalCache\Local\NgoSen", r"LocalState\NgoSen"] {
            let folder = dir.path().join(sub);
            files.extend(["ime.old.log", "ime.log"].map(|n| folder.join(n)).into_iter().filter(|f| f.is_file()));
        }
    }
    files
}

/// The line under "Thư mục nhật ký", and whether there is such a folder.
pub fn log_folder() -> (String, bool) {
    let mut own: Vec<PathBuf> = private_logs().iter().filter_map(|f| f.parent()).map(PathBuf::from).collect();
    own.dedup();
    let file = std::fs::metadata(log_file()).ok();
    let there = sys::data_file("").is_dir();
    if file.is_none() && own.is_empty() {
        return ("Chưa có nhật ký liên tục. Nhật ký gõ đã lưu cũng nằm trong thư mục này.".into(), there);
    }
    let apart = match own.len() {
        0 => String::new(),
        n => format!(" · {n} app từ Store ghi riêng trong thư mục của app đó"),
    };
    (format!(r"%LOCALAPPDATA%\NgoSen · {}{apart}", crate::machine::size(file.map_or(0, |f| f.len()))), there)
}

/// Starts logging from an empty shared file, made before an app writes so a Store app joins it.
pub fn fresh_log() {
    for file in [old_log_file(), log_file()].into_iter().chain(private_logs()) {
        let _ = std::fs::remove_file(file);
    }
    sys::ensure_folder();
    let _ = File::options().create(true).append(true).open(log_file());
}

/// Read at most this much from the end of each log.
const LOG_READ: u64 = 64 * 1024 * 1024;

/// None when there is no log to read.
fn app_lines() -> Option<Vec<String>> {
    let shared = [old_log_file(), log_file()].map(|f| (f, false));
    let mut apps = AppLines::default();
    let mut any = false;
    // Key decisions can fill megabytes between two focus events: all of it is read.
    for (file, own) in shared.into_iter().chain(private_logs().into_iter().map(|f| (f, true))) {
        let Ok(mut f) = File::open(file) else { continue };
        any = true;
        let len = f.metadata().map_or(0, |m| m.len());
        if f.seek(SeekFrom::Start(len.saturating_sub(LOG_READ))).is_err() {
            continue;
        }
        let (mut r, mut line) = (BufReader::new(f), vec![]);
        while r.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
            apps.add(String::from_utf8_lossy(&line).trim_end_matches(['\r', '\n']), own);
            line.clear();
        }
    }
    any.then(|| apps.lines())
}

fn windows_line() -> String {
    const PATH: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let build = machine_text(PATH, "CurrentBuild").unwrap_or("?".into());
    let ubr =
        registry::machine_value(PATH, "UBR").and_then(|v| v.as_dword()).map_or(String::new(), |n| format!(".{n}"));
    let display = machine_text(PATH, "DisplayVersion").map_or(String::new(), |d| format!(" {d}"));
    let name = if build.parse::<u32>().is_ok_and(|b| b >= 22000) { "Windows 11" } else { "Windows 10" };
    let mut language = [0u16; 85];
    let n =
        unsafe { LCIDToLocaleName(GetUserDefaultUILanguage() as u32, language.as_mut_ptr(), language.len() as i32, 0) };
    let language = String::from_utf16_lossy(&language[..(n - 1).max(0) as usize]);
    format!("{name}{display} build {build}{ubr}, 64-bit, {language}")
}

/// What "Chép thông tin máy" copies: versions, checks, settings, counts and how each app's field is
/// seen. Never typed text, never the macro table's lines.
pub fn report() -> String {
    let (version, stamp) = dll::version();
    let build = stamp.map_or(" (no input method registered)".into(), |s| format!(" (build {s})"));
    let mut lines = vec![format!("Ngó Sen for Windows {version}{build}"), windows_line(), "[Checks]".into()];
    lines.extend(all().iter().map(|c| format!("  {}: {}", if c.ok { "ok" } else { "FAIL" }, c.report)));
    lines.push("[Settings]".into());
    lines.extend(keys::ALL.iter().map(|s| format!("  {}: {}", s.name, store::get(&User, s.name))));
    // The macro key may be unreadable (a profile restored under another account); the rest still helps.
    let macros = User.read(Area::Macros, "Table").map(|v| v.as_ref().and_then(Value::as_list).map_or(0, |l| l.len()));
    lines.push(format!("  Macro lines: {}", macros.map_or("unreadable".into(), |n| n.to_string())));
    let own = crate::store::list(&User, Area::Main, crate::apps::NAME);
    lines.extend(crate::apps::rules(&own).iter().map(|r| {
        let or_all = |v: Option<&'static str>| v.unwrap_or("as all apps");
        format!("  {}: off {}, method {}, charset {}", r.exe, r.off, or_all(r.method), or_all(r.charset))
    }));
    lines.push("[Apps, from the log]".into());
    match app_lines() {
        None => lines.push("  (no log)".into()),
        Some(apps) if apps.is_empty() => lines.push("  (no focus events in the log)".into()),
        Some(apps) => lines.extend(apps),
    }
    lines.join("\r\n") + "\r\n"
}
