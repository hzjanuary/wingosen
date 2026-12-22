//! What the check page and the copied report say of this machine, from what `checks` read. Nothing
//! here holds typed text: the log lines taken are the input method's own focus events, matched to a
//! fixed shape.

use std::borrow::Cow;
use std::collections::BTreeMap;

pub const NGO_SEN: &str = "042A:{FEF335C1-45C7-4881-BD3F-EFF4DE739B68}{4C471A3C-972C-4DA5-AB01-CC2F39195DF6}";
/// The plain "Vietnamese - US keyboard", which Windows adds on its own.
pub const PLAIN: &str = "042A:00000409";
/// Windows' own Vietnamese layout: its number row types ă â ê ô, the tone marks and đ.
const NUMBER_ROW: &str = ":0000042A";
const TELEX: &str = "042A:{C2CB2CF0-AF47-413E-9780-8BC3A3C16068}{5FB02EC5-0A77-4684-B4FA-DEF8A2195628}";
const NUMBER_KEY: &str = "042A:{C2CB2CF0-AF47-413E-9780-8BC3A3C16068}{591AE943-56BE-48F6-8966-06B43915CC5A}";

/// "1.0.0" and the build stamp (UTC yyyyMMddHHmm) from the installed input method's file name. A
/// reinstall over a DLL still loaded names the new one "-2", "-3"…
pub fn dll_version(path: &str) -> Option<(&str, &str)> {
    let name = path.rsplit(['\\', '/']).next()?;
    let mut parts = name.strip_prefix("ngosen-tsf-")?.strip_suffix(".dll")?.split('-').peekable();
    let (version, stamp) = (parts.next()?, parts.next()?);
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    // A build on GitHub adds "-ci<run>-<attempt>".
    if parts.peek().and_then(|p| p.strip_prefix("ci")).is_some_and(digits) {
        parts.next();
        parts.next().filter(|p| digits(p))?;
    }
    let known = version.split('.').all(digits) && stamp.len() == 12 && digits(stamp) && parts.next().is_none_or(digits);
    (known && parts.next().is_none()).then_some((version, stamp))
}

/// One thing the installer set up, as it stands now.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Check {
    pub title: Cow<'static, str>,
    pub ok: bool,
    /// One line on what the user sees, right or wrong.
    pub detail: String,
    /// The same for the copied report, in English.
    pub report: String,
    /// Running the installer again does not fix it: `detail` says what to do.
    pub by_hand: bool,
    /// Keyboards the row's button takes off the list; none, no button.
    pub removable: Vec<String>,
    /// Ngó Sen is off the keyboard list, and the row's button puts it back.
    pub addable: bool,
    /// Windows needs a sign-in, or a restart, before the rest counts.
    pub needs_sign_in: bool,
}

impl Check {
    pub fn new(
        title: impl Into<Cow<'static, str>>,
        ok: bool,
        detail: impl Into<String>,
        report: impl Into<String>,
    ) -> Check {
        Check { title: title.into(), ok, detail: detail.into(), report: report.into(), ..Check::default() }
    }

    /// Other Vietnamese typing programs running, by file name. It asks to quit them, not to switch them
    /// to English: OpenKey keeps that choice per app by default, so it would go on in the others.
    pub fn other_apps(running: &[&str]) -> Check {
        let check = if running.is_empty() {
            Check::new(
                "Không có bộ gõ khác ghi đè phím",
                true,
                "Không thấy UniKey, EVKey, OpenKey hay GoTiengViet đang chạy.",
                "no other Vietnamese typing app",
            )
        } else {
            // The name people know: UniKeyNT.exe and OpenKey64.exe are file names.
            let mut names: Vec<&str> = vec![];
            for exe in running {
                let name = exe.trim_end_matches(".exe").trim_end_matches("NT");
                let name = name.trim_end_matches("64").trim_end_matches("32");
                if !names.contains(&name) {
                    names.push(name);
                }
            }
            let names = names.join(", ");
            Check::new(
                format!("Có bộ gõ khác đang ghi đè phím: {names}"),
                false,
                format!(
                    "{names} đang chạy nền và cùng sửa chữ với Ngó Sen, nên chữ có thể bị mất, bị lặp hoặc sai dấu. \
                     Cách tắt: bấm chuột phải vào biểu tượng {names} cạnh đồng hồ rồi chọn thoát. \
                     Nhớ tắt cả mục khởi động cùng Windows trong {names}, không thì mở máy lại bị tiếp."
                ),
                format!("running: {}", running.join(", ")),
            )
        };
        Check { by_hand: true, ..check }
    }

    /// Shown only while it is needed. Until the sign-in Windows keeps its own Vietnamese layout loaded,
    /// whose number row types letters.
    pub fn sign_in() -> Check {
        Check {
            by_hand: true,
            needs_sign_in: true,
            ..Check::new(
                "Khởi động lại máy một lần để gõ được phím số",
                false,
                "Windows vừa thêm tiếng Việt. Đến khi bạn khởi động lại (hoặc đăng xuất rồi đăng nhập), hàng phím số còn ra chữ ă, â, ê, ô.",
                "Vietnamese just added: sign-in still needed",
            )
        }
    }
}

/// The line above the rows and the one under it, saying what to do.
pub fn summary(checks: &[Check]) -> (String, &'static str) {
    let failed: Vec<&Check> = checks.iter().filter(|c| !c.ok).collect();
    if failed.is_empty() {
        return ("Mọi thứ đã sẵn sàng".into(), "Bộ cài đã làm đủ các việc dưới đây.");
    }
    if failed.iter().all(|c| c.needs_sign_in) {
        return ("Cần khởi động lại máy".into(), "Ngó Sen đã cài xong, chỉ còn bước này.");
    }
    let by_hand = failed.iter().filter(|c| c.by_hand).count();
    let help = match &failed[..] {
        _ if by_hand == 0 => "Chạy lại bộ cài Ngó Sen (install.cmd) để sửa, rồi bấm Kiểm tra lại.",
        [one] if !one.removable.is_empty() => "Bấm Gỡ giúp tôi ở dòng bị lỗi.",
        [one] if one.addable => "Bấm Thêm lại ở dòng bị lỗi.",
        all if by_hand == all.len() => "Làm theo hướng dẫn ở dòng bị lỗi, rồi bấm Kiểm tra lại.",
        _ => {
            "Làm theo hướng dẫn ở dòng có hướng dẫn riêng, chạy lại bộ cài Ngó Sen (install.cmd) cho các dòng còn lại, rồi bấm Kiểm tra lại."
        }
    };
    (format!("Có {} việc cần sửa", failed.len()), help)
}

/// Vietnamese keyboards other than Ngó Sen in the user's language list.
#[derive(Default)]
pub struct ExtraKeyboards {
    /// Every one, with its language: the Vietnamese layout can also sit under English.
    pub found: Vec<(String, String)>,
    /// Those the button takes off: under Vietnamese, and only while Ngó Sen is there too and another
    /// language has a keyboard, or the user could be left with nothing to type Vietnamese, or English, with.
    pub removable: Vec<String>,
}

pub fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}
fn starts(s: &str, with: &str) -> bool {
    s.get(..with.len()).is_some_and(|head| same(head, with))
}
fn is_number_row(tip: &str) -> bool {
    tip.len().checked_sub(NUMBER_ROW.len()).and_then(|at| tip.get(at..)).is_some_and(|end| same(end, NUMBER_ROW))
}

impl ExtraKeyboards {
    /// `list`: each language with its keyboards, among other values Windows keeps there.
    pub fn new(list: &[(String, Vec<String>)]) -> ExtraKeyboards {
        let mut all = ExtraKeyboards::default();
        let english = list.iter().any(|l| !same(&l.0, "vi") && l.1.iter().any(|t| t.contains(':')));
        for (language, tips) in list {
            let ours = tips.iter().any(|t| same(t, NGO_SEN));
            for tip in tips.iter().filter(|t| (starts(t, "042A:") || is_number_row(t)) && !same(t, NGO_SEN)) {
                all.found.push((language.clone(), tip.clone()));
                if english && ours && same(language, "vi") && starts(tip, "042A:") {
                    all.removable.push(tip.clone());
                }
            }
        }
        all
    }

    /// What the user sees on the row; with no button, where to remove them.
    pub fn detail(&self, button: bool) -> String {
        if self.found.is_empty() {
            return "Win+Space không chuyển nhầm sang bàn phím tiếng Việt nào khác.".into();
        }
        let mut names = vec![];
        for (_, tip) in &self.found {
            let name = match tip.as_str() {
                t if is_number_row(t) => "Vietnamese của Windows",
                t if same(t, PLAIN) => "Vietnamese - US của Windows",
                t if same(t, TELEX) => "Vietnamese Telex của Windows",
                t if same(t, NUMBER_KEY) => "Vietnamese Number Key-Based của Windows",
                _ => "bàn phím tiếng Việt của bộ gõ khác",
            };
            if !names.contains(&name) {
                names.push(name);
            }
        }
        let digits = if self.found.iter().any(|f| is_number_row(&f.1)) {
            " Bàn phím Vietnamese của Windows gõ phím số ra chữ ă, â, ê, ô."
        } else {
            ""
        };
        let by_hand =
            if button { "" } else { " Gỡ trong Cài đặt của Windows, phần Ngôn ngữ (Time & language)." };
        let names = names.join(", ");
        format!("Danh sách bàn phím còn có: {names}. Win+Space có thể chuyển nhầm sang đó.{digits}{by_hand}")
    }

    pub fn report(&self) -> String {
        if self.found.is_empty() {
            return "no other Vietnamese keyboard".into();
        }
        let all: Vec<String> = self.found.iter().map(|(language, tip)| format!("{language} {tip}")).collect();
        format!("other Vietnamese keyboards: {}", all.join(", "))
    }
}

/// Whether uninstalling Ngó Sen brings any of these back: the plain one is not kept.
pub fn comes_back(removed: &[String]) -> bool {
    removed.iter().any(|t| !same(t, PLAIN))
}

/// Each app's newest run as the log shows it: its last focus event with a text context, else its last
/// focus event. How the input method sees its text field.
#[derive(Default)]
pub struct AppLines {
    /// By name without case: the name, and its newest run.
    newest: BTreeMap<String, (String, String)>,
    /// By run: whether the event had a text context, and the event.
    runs: BTreeMap<String, (bool, String)>,
}

impl AppLines {
    /// `own`: from a log a Store app keeps for itself. It is told apart, as its runs cannot be ordered
    /// against the shared log's.
    pub fn add(&mut self, line: &str, own: bool) {
        let Some((exe, pid, what)) = focus_line(line) else { return };
        let exe = format!("{exe}{}", if own { " (own log)" } else { "" });
        let run = format!("{exe}:{pid}").to_lowercase();
        // One run is one process. The newest is the one first seen last, so an older one's late events
        // do not take its place.
        if !self.runs.contains_key(&run) {
            self.newest.entry(exe.to_lowercase()).or_insert((exe, String::new())).1 = run.clone();
        }
        let text = what.starts_with("focus: document yes, context yes,");
        let kept = self.runs.entry(run).or_default();
        if text || !kept.0 {
            *kept = (text, what.into());
        }
    }
    pub fn lines(&self) -> Vec<String> {
        self.newest.values().map(|(exe, run)| format!("  {exe}: {}", self.runs[run].1)).collect()
    }
}

/// "[exe:pid] focus: …" as the input method logs it. The fixed characters keep anything else out of the
/// report; the name is the file name as Windows has it, any printable text.
fn focus_line(line: &str) -> Option<(&str, &str, &str)> {
    let at = line.rfind("] focus: document ")?;
    let (exe, pid) = line[..at].strip_prefix('[')?.rsplit_once(':')?;
    let what = &line[at + 2..];
    let rest = what.strip_prefix("focus: document ")?;
    let rest = rest.strip_prefix("yes, context ").or(rest.strip_prefix("no, context "))?;
    let rest = rest.strip_prefix("yes, ").or(rest.strip_prefix("no, "))?;
    let plain = |c: char| c.is_ascii_alphanumeric() || " ,:()_[]{}-".contains(c);
    let fits = (1..=260).contains(&exe.chars().count())
        && !exe.contains(|c: char| c < ' ')
        && (1..=10).contains(&pid.len())
        && pid.bytes().all(|b| b.is_ascii_digit())
        && (1..=300).contains(&rest.len())
        && rest.chars().all(plain);
    fits.then_some((exe, pid, what))
}

pub fn size(bytes: u64) -> String {
    const MB: u64 = 1024 * 1024;
    if bytes < MB {
        return format!("{} KB", (bytes / 1024).max(1));
    }
    let tenths = (bytes * 10 + MB / 2) / MB;
    if tenths % 10 == 0 { format!("{} MB", tenths / 10) } else { format!("{},{} MB", tenths / 10, tenths % 10) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_is_in_the_name() {
        let folder = r"C:\Program Files\NgoSen\";
        assert_eq!(dll_version(&format!("{folder}ngosen-tsf-1.4.0-202612220435.dll")), Some(("1.4.0", "202612220435")));
        assert_eq!(
            dll_version(&format!("{folder}ngosen-tsf-1.4.0-202612220435-2.dll")),
            Some(("1.4.0", "202612220435"))
        );
        // Built on GitHub: the run and the attempt follow the stamp.
        for ci in ["ci51062213212-1", "ci51062213212-1-2"] {
            let name = format!("{folder}ngosen-tsf-1.4.0-202612221252-{ci}.dll");
            assert_eq!(dll_version(&name), Some(("1.4.0", "202612221252")), "{ci}");
        }
        for other in [
            "ngosen-tsf-1.4.0.dll",
            "ngosen-tsf-1.4.0-202612221252-ci5.dll",
            "ngosen-tsf-x-202612220435.dll",
            "ngosen-tsf-1.4.0-2026.dll",
            "else.dll",
            "",
        ] {
            assert_eq!(dll_version(other), None, "{other}");
        }
    }

    #[test]
    fn other_apps_by_the_name_people_know() {
        let apps = Check::other_apps(&["OpenKey64.exe", "UniKeyNT.exe", "UniKey.exe", "EVKey32.exe"]);
        assert!(!apps.ok && apps.by_hand);
        assert_eq!(apps.title, "Có bộ gõ khác đang ghi đè phím: OpenKey, UniKey, EVKey");
        assert!(apps.detail.starts_with("OpenKey, UniKey, EVKey đang chạy nền"), "{}", apps.detail);
        assert_eq!(apps.report, "running: OpenKey64.exe, UniKeyNT.exe, UniKey.exe, EVKey32.exe");
        assert!(Check::other_apps(&[]).ok);
    }

    #[test]
    fn the_summary_says_what_to_do() {
        let good = || Check { ok: true, ..Check::default() };
        let installer = Check::default;
        let by_hand = || Check { by_hand: true, ..Check::default() };
        let keyboard = || Check { removable: vec![PLAIN.into()], ..by_hand() };
        let missing = || Check { addable: true, ..by_hand() };
        let says = |title: &str, help: &str, checks: &[Check]| {
            let (t, h) = summary(checks);
            assert!(t == title && h.contains(help), "{title}, {help}: {t} / {h}");
        };
        says("Mọi thứ đã sẵn sàng", "đã làm đủ", &[good(), good()]);
        says("Cần khởi động lại máy", "chỉ còn bước này", &[Check::sign_in(), good()]);
        says("Có 1 việc cần sửa", "Chạy lại bộ cài", &[good(), installer()]);
        says("Có 1 việc cần sửa", "Gỡ giúp tôi", &[good(), keyboard()]);
        says("Có 1 việc cần sửa", "Làm theo hướng dẫn ở dòng bị lỗi", &[good(), by_hand()]);
        says("Có 1 việc cần sửa", "Bấm Thêm lại", &[good(), missing()]);
        says("Có 2 việc cần sửa", "Làm theo hướng dẫn ở dòng bị lỗi", &[missing(), by_hand()]);
        // Installing again does not replace the sign-in.
        says("Có 2 việc cần sửa", "Làm theo hướng dẫn ở dòng bị lỗi", &[Check::sign_in(), keyboard()]);
        says("Có 2 việc cần sửa", "cho các dòng còn lại", &[Check::sign_in(), installer()]);
    }

    fn keyboards(list: &[(&str, &[&str])]) -> ExtraKeyboards {
        let own = |tips: &[&str]| tips.iter().map(|t| t.to_string()).collect();
        ExtraKeyboards::new(&list.iter().map(|(l, tips)| (l.to_string(), own(tips))).collect::<Vec<_>>())
    }

    #[test]
    fn other_vietnamese_keyboards() {
        let us = ("en-US", ["CachedLanguageName", "0409:00000409"].as_slice());
        let clean = keyboards(&[us, ("vi", &["CachedLanguageName", &NGO_SEN.to_lowercase()])]);
        assert!(clean.found.is_empty() && clean.removable.is_empty());
        assert_eq!(clean.report(), "no other Vietnamese keyboard");
        let both = keyboards(&[us, ("vi", &[NGO_SEN, "042a:0000042a", TELEX])]);
        assert_eq!(both.removable, ["042a:0000042a", TELEX]);
        let detail = both.detail(true);
        assert!(detail.contains("ă, â, ê, ô") && detail.contains("Vietnamese Telex của Windows"), "{detail}");
        assert!(!detail.contains("Time & language") && both.detail(false).contains("Time & language"));
        assert_eq!(both.report(), format!("other Vietnamese keyboards: vi 042a:0000042a, vi {TELEX}"));
        // The last Vietnamese keyboard, or the only one with English letters, is never offered.
        let alone = keyboards(&[us, ("vi", &[TELEX])]);
        assert!(alone.found.len() == 1 && alone.removable.is_empty());
        let no_english = keyboards(&[("vi", &[NGO_SEN, PLAIN])]);
        assert!(no_english.found.len() == 1 && no_english.removable.is_empty());
        // Under English it is said, with no button.
        let elsewhere = keyboards(&[("en-US", &["0409:00000409", "0409:0000042A"]), ("vi", &[NGO_SEN])]);
        assert!(elsewhere.found.len() == 1 && elsewhere.removable.is_empty());
        assert!(!comes_back(&[PLAIN.to_lowercase()]) && comes_back(&[PLAIN.into(), TELEX.into()]));
    }

    #[test]
    fn only_focus_events_reach_the_report() {
        let mut apps = AppLines::default();
        for line in [
            "[Zalo.exe:7] focus: document yes, context yes, a (1)",
            "[zalo.exe:7] focus: document no, context no, b",
            "[Zalo.exe:9] focus: document no, context no, c",
            "[Zalo.exe:7] focus: document yes, context yes, late",
            "[bàn phím.exe:1] focus: document yes, context no, d_[x]{y}",
            "[a.exe:1] key: focus: document yes, context yes, x",
            "[a.exe:1] focus: document yes, context yes, tiếng",
            "[a.exe:x] focus: document yes, context yes, x",
            "[a.exe:12345678901] focus: document yes, context yes, x",
            "[a.exe:1] focus: document maybe, context yes, x",
            "[a.exe:1] focus: document yes, context yes, ",
            "a.exe:1] focus: document yes, context yes, x",
            "[a\u{1}.exe:1] focus: document yes, context yes, x",
        ] {
            apps.add(line, false);
        }
        apps.add("[Zalo.exe:3] focus: document yes, context yes, own", true);
        assert_eq!(
            apps.lines(),
            [
                "  bàn phím.exe: focus: document yes, context no, d_[x]{y}",
                "  Zalo.exe: focus: document no, context no, c",
                "  Zalo.exe (own log): focus: document yes, context yes, own",
            ]
        );
    }

    #[test]
    fn sizes_are_short() {
        assert_eq!([0, 5000, 1 << 20, 1_600_000].map(size), ["1 KB", "4 KB", "1 MB", "1,5 MB"]);
    }
}
