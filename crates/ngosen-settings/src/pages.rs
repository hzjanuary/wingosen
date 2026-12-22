//! What each page holds, from top to bottom, for the settings as they are. ui::layout draws it;
//! here it can be checked without Windows.

use crate::words::{count, lock_example, method_example};
use crate::{keys, mine};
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
    /// What is typed in the fields.
    pub texts: BTreeMap<Id, String>,
    /// The entries of the lists, and which of them the search shows.
    pub entries: BTreeMap<Id, Vec<(String, String)>>,
    pub shown: BTreeMap<Id, Vec<usize>>,
    /// Why the learned words are not there; empty while they are being read.
    pub learned_problem: Option<&'static str>,
    /// Everything learned is being forgotten.
    pub forgetting: bool,
    /// Why what was pasted for a word was refused.
    pub refused_paste: Option<&'static str>,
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
            "mine-add" => self.candidate().is_ok(),
            "forget" => !self.forgetting,
            _ => true,
        }
    }
    pub fn text(&self, id: &str) -> &str {
        self.texts.get(id).map_or("", String::as_str)
    }
    pub fn entries(&self, list: &str) -> &[(String, String)] {
        self.entries.get(list).map_or(&[], Vec::as_slice)
    }
    /// The entries a list shows, by their places.
    pub fn shown(&self, list: &str) -> &[usize] {
        self.shown.get(list).map_or(&[], Vec::as_slice)
    }
    pub fn mine(&self) -> Vec<String> {
        self.entries("mine").iter().map(|e| e.0.clone()).collect()
    }
    pub fn candidate(&self) -> Result<String, String> {
        mine::candidate(self.text("mine-word"), &self.mine())
    }
    /// Gives a list its entries.
    pub fn fill(&mut self, list: Id, entries: Vec<(String, String)>) {
        self.entries.insert(list, entries);
        self.search(list);
    }
    /// Finds again what the list shows, after a change of it or of what is looked for.
    pub fn search(&mut self, list: Id) {
        let wanted = if list == "learned" { mine::fold(self.text("find-word")) } else { String::new() };
        let all = self.entries(list);
        let found = (0..all.len()).filter(|&i| wanted.is_empty() || mine::fold(&all[i].0).contains(&wanted)).collect();
        self.shown.insert(list, found);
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
    Row {
        label: &'static str,
        help: String,
        example: String,
        side: Side,
        boxed: bool,
        line: bool,
    },
    Group {
        id: Id,
        label: &'static str,
        help: String,
        open: bool,
    },
    Field(Id),
    /// A field and the button that takes what is in it.
    Entry(Id, Id, &'static str),
    List(Id),
    /// A line in the weight of a label.
    Line(String),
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
        (Some("learned"), _) => learned(s),
        (Some(_), _) => my_words(s),
        _ => vec![Block::Note("Trang này chưa có trong cửa sổ mới.".into())],
    }
}

/// The page's stops for Tab, in order.
pub fn stops(s: &State, blocks: &[Block]) -> Vec<Id> {
    let all = blocks.iter().flat_map(|b| match b {
        Block::Row { side: Side::Toggle(id) | Side::Choice(id) | Side::Push(id, _), .. } => vec![*id],
        Block::Row { side: Side::Both(id, _, toggle), .. } => vec![*id, *toggle],
        Block::Group { id, .. } | Block::Field(id) => vec![*id],
        Block::List(id) if !s.shown(id).is_empty() => vec![*id],
        Block::Entry(field, button, _) => vec![*field, *button],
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

fn note(s: &str) -> Block {
    Block::Note(s.into())
}

fn learned(s: &State) -> Vec<Block> {
    let words = s.entries.get("learned").map(Vec::len);
    let line = match (s.learned_problem, words) {
        (Some(problem), _) => problem.into(),
        (None, None) => "Đang đọc…".into(),
        (None, Some(0)) => "Chưa học chữ mới nào.".into(),
        (None, Some(n)) => format!("Đã học {} chữ mới.", count(n)),
    };
    let mut all = vec![
        note(
            "Chữ không có trong bảng đoán mà bạn hay gõ, như tên riêng. Ngó Sen học nhầm chữ nào thì bấm Quên chữ đó.",
        ),
        Block::Gap(8),
        Block::Line(line),
    ];
    if words.unwrap_or(0) > 0 {
        all.extend([Block::Gap(6), Block::Field("find-word")]);
        all.push(if s.shown("learned").is_empty() {
            note("Không có chữ nào khớp.")
        } else {
            Block::List("learned")
        });
    }
    all.push(row(
        "Những gì Đoán dấu đã học",
        "Quên hết thì Đoán dấu chỉ đoán theo bảng, như trên máy mới cài.",
        "",
        Side::Push("forget", "Quên hết…"),
    ));
    let open = s.open.contains("group-how");
    all.push(Block::Group {
        id: "group-how",
        label: "Học thế nào, lưu ở đâu",
        help: "Học gì, không học ở đâu, và lưu trong tệp nào".into(),
        open,
    });
    if open {
        all.push(Block::Gap(14));
        all.extend([
            "Học những chữ có dấu đã vào ô: chữ bạn tự gõ có dấu, chữ Đoán dấu thêm dấu mà bạn để yên, và chữ bạn bấm Backspace trả lại như đã gõ đủ số lần đã chọn. Chữ bạn hay gõ không dấu và để yên cũng được học, để Đoán dấu thôi thêm dấu vào nó. Không học chữ bung ra từ gõ tắt.",
            "Lưu các cụm 1, 2 và 3 chữ liền nhau kèm số lần gặp, cả chỗ bắt đầu và kết thúc một đoạn gõ. Ghép các cụm lại có thể đọc ra những câu ngắn bạn đã gõ.",
            "Học khi một đoạn gõ kết thúc: bạn rời ô, bấm chuột, nhấn Enter, hoặc gõ một đoạn rất dài. Chữ gõ rồi xoá bằng Backspace vẫn có thể đã được học.",
            "Không học trong ô mật khẩu; trong VS Code và các trình soạn làm từ VS Code (Cursor, Windsurf, Antigravity…), nơi bạn gõ tên biến và lệnh; trong app chạy cách ly như ô tìm kiếm của Start; và ở những app chưa đoán và sửa chữ được. Không học khi tắt cả Đoán dấu lẫn Sửa chữ gõ sai, hoặc khi tắt học; tắt học có hiệu lực ngay. Tắt học thì những gì đã học vẫn được dùng; muốn bỏ thì bấm Quên hết.",
            r"Lưu ở %LOCALAPPDATA%\NgoSen\learned-diacritics và vài tệp đi kèm, dạng văn bản thường, trong thư mục riêng của tài khoản Windows của bạn. Ghi khi bạn chuyển sang app khác, khi đóng app, và 5 phút một lần khi đang gõ. Không gửi đi đâu. Gỡ Ngó Sen thì các tệp này bị xoá.",
            "Chữ viết tắt khi chat không được học. Những chữ bạn chọn để nguyên ở trang Gõ nhanh vẫn giữ khi bấm Quên hết.",
        ].map(note));
    }
    all
}

fn my_words(s: &State) -> Vec<Block> {
    let mut all = vec![
        note("Ngó Sen coi những chữ này là đúng: không sửa thành chữ khác, cũng không trả chữ có dấu về phím đã gõ."),
        note(
            "Ô thêm chữ cũng gõ bằng Ngó Sen: chữ có dấu bị trả về phím đã gõ thì nhấp phím chốt chữ (mặc định Ctrl) để giữ dấu rồi bấm Thêm, hoặc dán chữ vào.",
        ),
        Block::Gap(8),
        Block::Entry("mine-word", "mine-add", "Thêm"),
    ];
    let hint = s.refused_paste.map(String::from).unwrap_or_else(|| s.candidate().err().unwrap_or_default());
    if !hint.is_empty() {
        all.push(Block::Note(hint));
    }
    // Why the words do less than the page promises, if they do.
    if !s.is_on("EnableDictionary") {
        if !s.entries("mine").is_empty() {
            all.push(note("“Chữ của tôi” đang tắt ở trang Nâng cao nên những chữ bên dưới chưa có tác dụng."));
        }
    } else if !s.is_on("AutoNonVnRestore") {
        all.push(note("“Tự khôi phục từ gõ sai” đang tắt: danh sách này chỉ còn dùng khi đoán và sửa chữ."));
    }
    all.extend([Block::Gap(8), Block::List("mine")]);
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
            ..State::default()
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

    fn words(list: &[&str]) -> Vec<(String, String)> {
        list.iter().map(|w| (w.to_string(), String::new())).collect()
    }
    fn texts(blocks: &[Block]) -> String {
        blocks
            .iter()
            .filter_map(|b| if let Block::Note(t) | Block::Line(t) = b { Some(t.as_str()) } else { None })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn learned_words_come_with_their_search() {
        let mut s = defaults();
        let page_ = |s: &State| page(s, 0, Some("learned"));
        assert!(texts(&page_(&s)).contains("Đang đọc…"));
        s.learned_problem = Some("Chưa đọc được.");
        assert!(texts(&page_(&s)).contains("Chưa đọc được."));
        s.learned_problem = None;
        s.fill("learned", vec![]);
        assert_eq!(stops(&s, &page_(&s)), ["forget", "group-how"]);
        s.fill("learned", words(&["Đắk", "tuỷ", "roé"]));
        assert_eq!(stops(&s, &page_(&s)), ["find-word", "learned", "forget", "group-how"]);
        s.texts.insert("find-word", "tủy".into());
        s.search("learned");
        assert_eq!(s.shown("learned"), [1]);
        s.texts.insert("find-word", "xyz".into());
        s.search("learned");
        assert!(texts(&page_(&s)).contains("Không có chữ nào khớp."));
        s.forgetting = true;
        assert_eq!(stops(&s, &page_(&s)), ["find-word", "group-how"]);
    }

    #[test]
    fn my_words_say_why_one_is_refused_and_why_they_do_less() {
        let mut s = defaults();
        let page_ = |s: &State| page(s, 2, Some("mine"));
        assert_eq!(stops(&s, &page_(&s)), ["mine-word"]);
        s.fill("mine", words(&["tbong"]));
        assert!(texts(&page_(&s)).contains("đang tắt ở trang Nâng cao"));
        s.values.insert("EnableDictionary", "1");
        assert!(!texts(&page_(&s)).contains("đang tắt"));
        s.values.insert("AutoNonVnRestore", "0");
        assert!(texts(&page_(&s)).contains("chỉ còn dùng khi đoán"));
        s.texts.insert("mine-word", "Tbong".into());
        assert!(texts(&page_(&s)).contains("đã có trong danh sách"));
        s.texts.insert("mine-word", "roé".into());
        assert_eq!(stops(&s, &page_(&s)), ["mine-word", "mine-add", "mine"]);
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
