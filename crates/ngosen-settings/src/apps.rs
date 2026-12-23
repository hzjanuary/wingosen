//! Settings of single apps (AppRules): what the form over the list holds and what the page says.

use crate::words::count;
use wingosen_typing::{AppRule, MAX_APP_RULES, app_exe, is_console_exe, offered_input_methods};

pub const NAME: &str = "AppRules";

/// The boxes of the form: not saved settings, but picked and shown the same way.
pub const APP: &str = "AppPick";
pub const VIETNAMESE: &str = "AppVietnamese";
pub const METHOD: &str = "AppMethod";
pub const CHARSET: &str = "AppCharset";

pub fn is_box(id: &str) -> bool {
    [APP, VIETNAMESE, METHOD, CHARSET].contains(&id)
}

/// A program and what people call it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct App {
    pub exe: String,
    pub name: String,
}

impl App {
    /// "Notepad (notepad.exe)": two programs may go by one name.
    pub fn label(&self) -> String {
        if self.name == self.exe { self.exe.clone() } else { format!("{} ({})", self.name, self.exe) }
    }
}

#[derive(Default)]
pub struct Form {
    pub app: Option<App>,
    /// The program whose rule is being changed.
    pub editing: Option<String>,
    /// Places in the boxes; 0 is "Như chung".
    pub vietnamese: usize,
    pub method: usize,
    pub charset: usize,
    /// The rule's input method when no longer offered: the last item of its box.
    pub retired: Option<&'static str>,
}

pub struct Edit {
    pub title: String,
    pub button: &'static str,
    pub usable: bool,
    /// Whether there are saved settings to leave as they were.
    pub cancel: bool,
    pub hint: String,
}

/// The value at a place in a box whose first item is "Như chung".
fn value_at(setting: &str, place: usize) -> Option<&'static str> {
    crate::keys::spec(setting)?.values.get(place.checked_sub(1)?).copied()
}
fn place_of(setting: &str, value: Option<&str>) -> usize {
    let at = |v: &str| crate::keys::spec(setting)?.values.iter().position(|x| *x == v);
    value.and_then(at).map_or(0, |n| n + 1)
}

impl Form {
    pub fn of(rule: &AppRule) -> Form {
        let mut methods = offered_input_methods(rule.method.unwrap_or(""));
        let place = rule.method.and_then(|m| methods.position(|x| x == m)).map_or(0, |n| n + 1);
        Form {
            app: Some(App { exe: rule.exe.clone(), name: rule.name.clone() }),
            editing: None,
            vietnamese: rule.off as usize,
            method: place,
            retired: rule.method.filter(|m| !offered_input_methods("").any(|x| x == *m)),
            charset: place_of("OutputCharset", rule.charset),
        }
    }
    pub fn off(&self) -> bool {
        self.vietnamese == 1
    }
    pub fn console(&self) -> bool {
        self.app.as_ref().is_some_and(|a| is_console_exe(&a.exe))
    }
    /// What it would save; the boxes that do nothing for this app are left out.
    pub fn rule(&self) -> Option<AppRule> {
        let app = self.app.as_ref()?;
        let on = !self.off();
        let mut methods = offered_input_methods(self.retired.unwrap_or(""));
        let rule = AppRule {
            exe: app_exe(&app.exe)?,
            off: !on,
            method: self.method.checked_sub(1).and_then(|n| methods.nth(n)).filter(|_| on),
            charset: value_at("OutputCharset", self.charset).filter(|_| on && !self.console()),
            ..AppRule::default()
        };
        Some(rule.named(&app.name))
    }
    pub fn edit(&self, rules: &[AppRule]) -> Edit {
        let rule = self.rule();
        let there = rule.as_ref().is_some_and(|r| rules.iter().any(|x| x.exe == r.exe));
        let full = !there && rules.len() >= MAX_APP_RULES;
        let empty = rule.as_ref().is_none_or(AppRule::is_empty);
        let (title, button) = match &self.app {
            Some(app) if there => (format!("Sửa cài đặt của {}", app.name), "Lưu"),
            _ => ("Thêm ứng dụng".into(), "Thêm"),
        };
        let mut hint = if full {
            format!("Danh sách đã đủ {} ứng dụng: hãy xoá bớt trước.", count(MAX_APP_RULES))
        } else if rule.is_none() {
            "Chọn ứng dụng đang mở. Chưa mở thì mở nó lên rồi quay lại đây, hoặc bấm “Chọn tệp…”.".into()
        } else if self.off() {
            "Ngó Sen không gõ tiếng Việt trong ứng dụng này.".into()
        } else if empty {
            "Chọn ít nhất một mục khác “Như chung”.".into()
        } else {
            format!("Bấm “{button}” là có tác dụng ngay, không cần mở lại ứng dụng.")
        };
        if self.console() && !self.off() && !full {
            hint += " Cửa sổ dòng lệnh luôn gõ Unicode.";
        }
        Edit { title, button, usable: !empty && !full, cancel: there, hint }
    }
}

/// The saved lines as the page lists them: each program once, by name.
pub fn rules(lines: &[String]) -> Vec<AppRule> {
    let mut all: Vec<AppRule> = vec![];
    for rule in lines.iter().filter_map(|l| AppRule::read(l)) {
        if !all.iter().any(|r| r.exe == rule.exe) {
            all.push(rule);
        }
    }
    all.sort_by_cached_key(|r| (r.name.to_lowercase(), r.exe.clone()));
    all
}

/// The three columns of a row; None follows the settings for all apps.
pub fn cells(rule: &AppRule) -> [Option<&'static str>; 3] {
    if rule.off { [Some("Luôn tắt"), Some("–"), Some("–")] } else { [None, rule.method, rule.charset] }
}

/// A row in one line, for a narrow window and for screen readers.
pub fn summary(rule: &AppRule) -> String {
    if rule.off {
        return "tiếng Việt luôn tắt".into();
    }
    let parts = [rule.method.map(|m| format!("kiểu gõ {m}")), rule.charset.map(|c| format!("bảng mã {c}"))];
    let all: Vec<String> = parts.into_iter().flatten().collect();
    if all.is_empty() { "như chung".into() } else { all.join(", ") }
}

/// The first text that names the program: some, as Notepad on Windows 11, give only their file's name.
pub fn own_name(file: &str, texts: [Option<String>; 2]) -> Option<String> {
    let named = |s: &String| !s.is_empty() && !s.eq_ignore_ascii_case(file);
    texts.into_iter().flatten().map(|s| s.trim().to_string()).find(named)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::choices;

    fn app(exe: &str) -> Option<App> {
        Some(App { exe: exe.into(), name: "App".into() })
    }

    #[test]
    fn the_boxes_offer_what_the_settings_do() {
        assert_eq!((choices(METHOD)[0], choices(CHARSET)[0]), ("Như chung", "Như chung"));
        assert_eq!(choices(METHOD)[1..], offered_input_methods("").collect::<Vec<_>>());
        assert_eq!(choices(CHARSET)[1..], crate::keys::spec("OutputCharset").unwrap().values);
    }

    #[test]
    fn a_rule_goes_through_the_form_unchanged() {
        for line in ["a.exe\toff\t\t\tA", "a.exe\t\tVIQR\tVNI Windows\tA", "a.exe\t\t\tUnicode\tA"] {
            let rule = AppRule::read(line).unwrap();
            assert_eq!(Form::of(&rule).rule(), Some(rule), "{line}");
        }
    }

    #[test]
    fn only_what_does_something_is_saved() {
        let mut f = Form::default();
        assert!(!f.edit(&[]).usable && f.edit(&[]).hint.contains("Chọn tệp"));
        f.app = app("a.exe");
        assert!(!f.edit(&[]).usable && f.edit(&[]).hint.contains("ít nhất một"));
        (f.method, f.charset) = (2, 2);
        assert_eq!(f.rule().unwrap().line(), "a.exe\t\tVNI\tTCVN3 (ABC)\tApp");
        assert!(f.edit(&[]).usable);
        f.vietnamese = 1;
        assert_eq!(f.rule().unwrap().line(), "a.exe\toff\t\t\tApp");
        // A console types Unicode whatever is picked.
        f = Form { app: app("conhost.exe"), charset: 2, ..Form::default() };
        assert!(!f.edit(&[]).usable && f.edit(&[]).hint.contains("luôn gõ Unicode"));
    }

    #[test]
    fn the_button_says_what_it_does() {
        let saved = rules(&["b.exe\toff\t\t\tb".into(), "a.exe\toff\t\t\tZ".into(), "B.exe\t\tVNI\t\tb".into()]);
        assert_eq!(saved.iter().map(|r| r.exe.as_str()).collect::<Vec<_>>(), ["b.exe", "a.exe"]);
        assert!(saved[0].off, "the first line of a program counts, as for the input method");
        let mut f = Form::of(&saved[0]);
        assert_eq!((f.edit(&saved).button, f.edit(&saved).cancel), ("Lưu", true));
        f.editing = Some("b.exe".into());
        assert_eq!((f.edit(&saved).button, f.edit(&saved).title.as_str()), ("Lưu", "Sửa cài đặt của b"));
        f = Form { app: app("c.exe"), vietnamese: 1, ..Form::default() };
        assert_eq!((f.edit(&saved).button, f.edit(&saved).cancel), ("Thêm", false));
        let full: Vec<AppRule> =
            (0..MAX_APP_RULES).map(|n| AppRule { exe: format!("{n}.exe"), ..saved[0].clone() }).collect();
        assert!(!f.edit(&full).usable && f.edit(&full).hint.contains("đã đủ 500"));
        f.app = app("3.exe");
        assert!(f.edit(&full).usable);
    }

    #[test]
    fn a_row_in_one_line() {
        let one = |line: &str| summary(&AppRule::read(line).unwrap());
        assert_eq!(one("a.exe\toff"), "tiếng Việt luôn tắt");
        assert_eq!(one("a.exe\t\tVNI\tUnicode"), "kiểu gõ VNI, bảng mã Unicode");
        assert_eq!(one("a.exe\t\tnew kind"), "như chung");
    }

    #[test]
    fn a_program_is_called_by_its_name_not_its_file() {
        let name = |file, a: Option<&str>, b: Option<&str>| own_name(file, [a, b].map(|s| s.map(String::from)));
        assert_eq!(name("Notepad.exe", Some("Notepad.exe"), Some("Notepad")).as_deref(), Some("Notepad"));
        assert_eq!(name("ms-teams.exe", Some("Microsoft Teams"), Some("Teams")).as_deref(), Some("Microsoft Teams"));
        assert_eq!(name("a.exe", Some(" "), Some("A.EXE")), None);
        assert_eq!(name("Time.exe", None, None), None);
    }
}
