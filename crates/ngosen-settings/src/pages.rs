//! What each page holds, from top to bottom, for the settings as they are. ui::layout draws it;
//! here it can be checked without Windows.

use crate::keys;
use crate::words::{lock_example, method_example};
use std::collections::{BTreeMap, BTreeSet};

pub type Id = &'static str;

/// The settings as shown, and what is open.
#[derive(Default)]
pub struct State {
    pub values: BTreeMap<Id, &'static str>,
    pub open: BTreeSet<Id>,
    /// None while the tray program, which does the switching, is not there.
    pub vietnamese: Option<bool>,
    pub windows10: bool,
}

/// The switch of the keyboard in use: not a saved setting.
pub const VIETNAMESE: Id = "vietnamese";

impl State {
    pub fn value(&self, id: &str) -> &'static str {
        self.values.get(id).copied().unwrap_or("")
    }
    pub fn is_on(&self, id: &str) -> bool {
        if id == VIETNAMESE { self.vietnamese == Some(true) } else { self.value(id) == "1" }
    }
    /// Which of its choices a setting is at.
    pub fn picked(&self, id: &str) -> usize {
        keys::spec(id).and_then(|s| s.values.iter().position(|v| *v == self.value(id))).unwrap_or(0)
    }
    pub fn enabled(&self, id: &str) -> bool {
        match id {
            VIETNAMESE => self.vietnamese.is_some(),
            // Nothing learns while nothing guesses, and the count matters only while something learns.
            "LearnDiacritics" => self.guesses(),
            "KeepAfter" => self.guesses() && self.is_on("LearnDiacritics"),
            _ => true,
        }
    }
    fn guesses(&self) -> bool {
        self.is_on("FixTypos") || self.is_on("GuessDiacritics")
    }
}

/// What stands on the right of a row.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Side {
    None,
    Toggle(Id),
    Choice(Id),
    Keys(&'static str),
    Push(Id, &'static str),
    /// A button, then a switch.
    Both(Id, &'static str, Id),
}

pub enum Block {
    Row { label: &'static str, help: String, example: String, side: Side, boxed: bool, line: bool },
    Group { id: Id, label: &'static str, help: String, open: bool },
    Field(Id),
    Note(String),
    Gap(i32),
}

fn row(label: &'static str, help: &str, example: &str, side: Side) -> Block {
    Block::Row { label, help: help.into(), example: example.into(), side, boxed: false, line: true }
}

impl Block {
    /// The last row before a gap has no line under it.
    fn last(mut self) -> Block {
        if let Block::Row { line, .. } = &mut self {
            *line = false;
        }
        self
    }
    fn boxed(mut self) -> Block {
        if let Block::Row { boxed, line, .. } = &mut self {
            (*boxed, *line) = (true, false);
        }
        self
    }
}

/// The page, or the list opened from it.
pub fn page(s: &State, page: usize, sub: Option<Id>) -> Vec<Block> {
    match (sub, page) {
        (None, 0) => typing(s),
        (None, 2) => advanced(s),
        _ => vec![Block::Note("Trang này chưa có trong cửa sổ mới.".into())],
    }
}

/// The page's stops for Tab, in order.
pub fn stops(s: &State, blocks: &[Block]) -> Vec<Id> {
    let all = blocks.iter().flat_map(|b| match b {
        Block::Row { side: Side::Toggle(id) | Side::Choice(id) | Side::Push(id, _), .. } => vec![*id],
        Block::Row { side: Side::Both(id, _, toggle), .. } => vec![*id, *toggle],
        Block::Group { id, .. } | Block::Field(id) => vec![*id],
        _ => vec![],
    });
    all.filter(|id| s.enabled(id)).collect()
}

fn typing(s: &State) -> Vec<Block> {
    let on = if s.vietnamese.is_some() {
        "Đổi như khi bấm biểu tượng V / E cạnh đồng hồ."
    } else {
        "Chương trình nền của Ngó Sen chưa chạy nên chưa đổi được ở đây. Đóng cửa sổ này rồi mở lại Ngó Sen từ menu Start."
    };
    let mut switch_keys = "Windows lo việc đổi này, nên phím dùng được trong mọi app. Win+Space cũng được.".to_string();
    if s.windows10 {
        // Windows 10 lists the keyboard under Vietnamese as its own entry beside Ngó Sen; Windows 11 hides it.
        switch_keys += "\nTrên Windows 10, Win+Space có thể dừng ở mục “Vietnamese – US keyboard”, không có Ngó Sen. Ngó Sen tự đưa về ngay sau đó.";
    }
    let learn = if s.enabled("LearnDiacritics") {
        "Để đoán và sửa đúng hơn, Ngó Sen lưu những chữ có dấu bạn gõ, ngay trên máy này. Không gửi đi đâu."
    } else {
        "Chỉ học khi bật Sửa chữ gõ sai ở trên, hoặc Đoán dấu ở trang Nâng cao."
    };
    vec![
        row("Gõ tiếng Việt", on, "", Side::Toggle(VIETNAMESE)).boxed(),
        Block::Gap(16),
        row("Kiểu gõ", "", method_example(s.value("InputMethod")), Side::Choice("InputMethod")),
        row("Phím đổi Anh / Việt", &switch_keys, "", Side::Keys("Ctrl+Shift")),
        row("Gõ thử", "Ô này gõ bằng chính Ngó Sen đang chạy, với cài đặt đang chọn.", "", Side::None).last(),
        Block::Field("try"),
        row(
            "Sửa chữ gõ sai",
            "Sửa chữ gõ trượt phím. Gõ Telex thì sửa cả chữ trượt hai, ba phím: rhyws thành thứ. Thỉnh thoảng đổi cả chữ vốn đúng, như env thành ven: bấm Backspace ngay sau dấu cách thì trả lại chữ như đã gõ. Chưa chạy trong Word, PowerPoint, Terminal, Zalo và vài app khác.",
            "xem phmi → xem phim",
            Side::Toggle("FixTypos"),
        ),
        row("Học từ chữ bạn gõ", learn, "", Side::Both("learned", "Xem chữ đã học", "LearnDiacritics")).last(),
    ]
}

/// The groups of Nâng cao; the first is open when the window opens.
pub const FIRST_GROUP: Id = "group-fix";

fn advanced(s: &State) -> Vec<Block> {
    let mut all = vec![];
    let mut group = |id: Id, label, help: &str, rows: Vec<Block>| {
        let open = s.open.contains(id);
        all.push(Block::Group { id, label, help: help.into(), open });
        if open {
            all.extend(rows);
            all.push(Block::Gap(20));
        }
    };
    let keep = if s.enabled("KeepAfter") {
        "Chữ Đoán dấu đã đổi mà bạn bấm Backspace trả lại đủ số lần này thì từ đó về sau giữ nguyên như gõ."
    } else {
        "Chỉ dùng khi bật Đoán dấu, và Học từ chữ bạn gõ ở trang Gõ chữ."
    };
    group(
        FIRST_GROUP,
        "Sửa chữ",
        "Đoán dấu, tự khôi phục từ gõ sai, phím chốt chữ",
        vec![
            row(
                "Thêm dấu cho chữ gõ không dấu (Đoán dấu)",
                "Nó cũng đổi cả chữ bạn cố ý gõ không dấu, như mac, nên được tắt sẵn. Bấm Backspace ngay sau dấu cách thì trả lại chữ như đã gõ. Chưa chạy trong Word, PowerPoint, Terminal, Zalo và vài app khác.",
                "toi di hoc → toi đi học",
                Side::Toggle("GuessDiacritics"),
            ),
            row("Giữ chữ như đã gõ khi trả về", keep, "", Side::Choice("KeepAfter")),
            row(
                "Tự khôi phục từ gõ sai",
                "Chữ không phải tiếng Việt trả về đúng các phím đã gõ. Khi bật Đoán dấu, chữ tiếng Anh vẫn có thể được giữ theo câu dù tắt mục này.",
                "windows → windows    rose → rose",
                Side::Toggle("AutoNonVnRestore"),
            ),
            row(
                "Phím chốt chữ",
                "Nhấp riêng phím này: chữ đang gõ giữ y như đang thấy.",
                &lock_example(s.value("InputMethod"), s.value("LockWordKey")),
                Side::Choice("LockWordKey"),
            )
            .last(),
        ],
    );
    // In the group's own line, so a legacy charset left on is seen while it is closed.
    let style = if s.is_on("ModernStyle") { "mới" } else { "cũ" };
    group(
        "group-charset",
        "Bảng mã và cách bỏ dấu",
        &format!("Đang dùng {}, bỏ dấu kiểu {style}", s.value("OutputCharset")),
        vec![
            row(
                "Bảng mã",
                "Unicode cho mọi việc. Chỉ chọn TCVN3 (ABC) hay VNI Windows khi soạn văn bản dùng font cũ như .VnTime, VNI-Times: ở nơi khác chữ sẽ ra ký tự lạ. Cửa sổ dòng lệnh luôn gõ Unicode.",
                "",
                Side::Choice("OutputCharset"),
            ),
            row("Cách bỏ dấu", "Dấu nằm ở đâu khi chữ có hai nguyên âm.", "", Side::Choice("ModernStyle")).last(),
        ],
    );
    group(
        "group-mine",
        "Chữ của tôi",
        "Những chữ Ngó Sen luôn coi là đúng",
        vec![
            row(
                "Dùng Chữ của tôi",
                "Không sửa thành chữ khác, cũng không trả chữ có dấu về phím đã gõ.",
                "",
                Side::Both("mine", "Xem và thêm chữ", "EnableDictionary"),
            )
            .last(),
        ],
    );
    group(
        "group-dash",
        "Dấu câu",
        "Hai gạch nối ra gạch dài",
        vec![
            row(
                "Hai gạch nối ra gạch dài",
                "Trong cửa sổ dòng lệnh và ô địa chỉ, -- giữ nguyên.",
                "a--b → a—b",
                Side::Toggle("DoubleHyphenToEmDash"),
            )
            .last(),
        ],
    );
    let icon = if s.value("TrayIcon") == "hidden" {
        "Xem ENG/VIE của Windows để biết đang gõ tiếng gì. Mở cài đặt từ menu Start."
    } else {
        "Nằm cạnh đồng hồ, cho biết đang gõ tiếng Việt (V) hay tiếng Anh (E)."
    };
    group(
        "group-look",
        "Giao diện",
        "Biểu tượng trên thanh tác vụ",
        vec![row("Biểu tượng trên thanh tác vụ", icon, "", Side::Choice("TrayIcon")).last()],
    );
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::choices;

    fn defaults() -> State {
        State {
            values: keys::ALL.iter().map(|s| (s.name, s.default)).collect(),
            open: [FIRST_GROUP].into(),
            vietnamese: Some(true),
            windows10: false,
        }
    }
    fn help(blocks: &[Block], name: &str) -> String {
        blocks
            .iter()
            .find_map(|b| match b {
                Block::Row { label, help, .. } | Block::Group { label, help, .. } if *label == name => {
                    Some(help.clone())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("no {name}"))
    }

    #[test]
    fn tab_goes_down_the_page_past_what_is_off() {
        let mut s = defaults();
        assert_eq!(stops(&s, &page(&s, 0, None)), [VIETNAMESE, "InputMethod", "try", "FixTypos", "learned"]);
        s.values.insert("FixTypos", "1");
        assert_eq!(
            stops(&s, &page(&s, 0, None)),
            [VIETNAMESE, "InputMethod", "try", "FixTypos", "learned", "LearnDiacritics"]
        );
        s.vietnamese = None;
        assert_eq!(stops(&s, &page(&s, 0, None))[0], "InputMethod");
    }

    #[test]
    fn a_closed_group_is_one_stop() {
        let mut s = defaults();
        s.open.clear();
        let groups = [FIRST_GROUP, "group-charset", "group-mine", "group-dash", "group-look"];
        assert_eq!(stops(&s, &page(&s, 2, None)), groups);
        s.open.extend(groups);
        s.values.insert("GuessDiacritics", "1");
        assert_eq!(
            stops(&s, &page(&s, 2, None)),
            [
                FIRST_GROUP,
                "GuessDiacritics",
                "KeepAfter",
                "AutoNonVnRestore",
                "LockWordKey",
                "group-charset",
                "OutputCharset",
                "ModernStyle",
                "group-mine",
                "mine",
                "EnableDictionary",
                "group-dash",
                "DoubleHyphenToEmDash",
                "group-look",
                "TrayIcon",
            ]
        );
    }

    #[test]
    fn lines_say_why_a_setting_is_off() {
        let mut s = defaults();
        assert!(help(&page(&s, 0, None), "Học từ chữ bạn gõ").starts_with("Chỉ học khi"));
        assert!(help(&page(&s, 2, None), "Giữ chữ như đã gõ khi trả về").starts_with("Chỉ dùng khi"));
        s.values.insert("GuessDiacritics", "1");
        assert!(help(&page(&s, 0, None), "Học từ chữ bạn gõ").starts_with("Để đoán"));
        assert!(help(&page(&s, 2, None), "Giữ chữ như đã gõ khi trả về").starts_with("Chữ Đoán dấu"));
        s.values.insert("LearnDiacritics", "0");
        assert!(help(&page(&s, 2, None), "Giữ chữ như đã gõ khi trả về").starts_with("Chỉ dùng khi"));
        s.vietnamese = None;
        assert!(help(&page(&s, 0, None), "Gõ tiếng Việt").contains("chưa chạy"));
    }

    #[test]
    fn a_closed_group_names_the_charset_in_use() {
        let mut s = defaults();
        s.values.extend([("OutputCharset", "TCVN3 (ABC)"), ("ModernStyle", "0")]);
        assert_eq!(help(&page(&s, 2, None), "Bảng mã và cách bỏ dấu"), "Đang dùng TCVN3 (ABC), bỏ dấu kiểu cũ");
    }

    #[test]
    fn every_choice_has_items() {
        let mut s = defaults();
        s.open.extend(["group-charset", "group-mine", "group-dash", "group-look"]);
        for p in 0..crate::words::PAGES.len() {
            for b in page(&s, p, None) {
                if let Block::Row { side: Side::Choice(id), .. } = b {
                    assert!(s.picked(id) < choices(id).len(), "{id}");
                }
            }
        }
    }
}
