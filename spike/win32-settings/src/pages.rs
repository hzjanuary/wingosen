//! What the window shows: the pages, their order and their words. Lays out and draws in one pass.
use crate::draw::Canvas;
use crate::*;

pub const PAGES: [&str; 7] = ["Gõ chữ", "Gõ nhanh", "Nâng cao", "Chuyển mã", "Sao lưu", "Kiểm tra máy", "Giới thiệu"];
pub const NAV: i32 = 236;

pub fn choices(id: &str) -> &'static [&'static str] {
    match id {
        "method" => &["Telex", "VNI", "VIQR", "Telex + VNI", "Telex + VNI + VIQR", "Microsoft"],
        "keep" => &["Một lần", "Hai lần", "Ba lần"],
        "lock" => &["Ctrl", "Shift", "Tắt"],
        "charset" | "from" | "to" => &["Unicode", "TCVN3 (ABC)", "VNI Windows"],
        "style" => &["Kiểu mới: hoà, thuý", "Kiểu cũ: hòa, thúy"],
        "tray" => &["Chữ V / E màu", "Biểu tượng màu", "Chữ V / E một màu"],
        "w" => &["Không: nhw → nhw", "Trừ đầu chữ: nhw → như", "Cả đầu chữ: w → ư"],
        "bracket" => &["Không", "Trừ đầu chữ: ch]a → chưa", "Cả đầu chữ: [ → ơ"],
        "case" => &["Giữ nguyên", "CHỮ HOA", "chữ thường", "Hoa đầu câu", "Hoa Mỗi Chữ"],
        "hotkey" => &["Không dùng", "Ctrl+Shift+F9", "Ctrl+Alt+F9"],
        _ => &[],
    }
}

/// The buttons a row of a list has: id, what it shows, whether that is an icon.
pub fn row_buttons(list: &str) -> &'static [(&'static str, &'static str, bool)] {
    match list {
        "macros" => &[("macro-edit", "\u{E70F}", true), ("macro-delete", "\u{E74D}", true)],
        "learned" => &[("word-forget", "Quên", false)],
        "mine" => &[("mine-delete", "Xoá", false)],
        "chat" => &[("chat-keep", "Để nguyên", false)],
        _ => &[],
    }
}
pub fn list_of(button: &str) -> Option<&'static str> {
    ["macros", "learned", "mine", "chat"].into_iter().find(|l| row_buttons(l).iter().any(|b| b.0 == button))
}
pub fn list_name(list: &str) -> &'static str {
    match list {
        "macros" => "Bảng gõ tắt",
        "learned" => "Chữ mới đã học",
        "mine" => "Chữ của tôi",
        _ => "Chữ viết tắt khi chat",
    }
}
/// What a row's button says to a screen reader.
pub fn button_name(id: &str, key: &str) -> String {
    match id {
        "macro-edit" => format!("Sửa gõ tắt {key}"),
        "macro-delete" => format!("Xoá gõ tắt {key}"),
        "word-forget" => format!("Quên “{key}”"),
        "mine-delete" => format!("Xoá “{key}”"),
        _ => format!("Để nguyên “{key}”"),
    }
}
/// A field's name and its hint.
pub fn field_name(id: &str) -> (&'static str, &'static str) {
    match id {
        "try" => ("Gõ thử", "Gõ thử ở đây"),
        "macro-key" => ("Chữ tắt", "Chữ tắt, ví dụ vn"),
        "macro-text" => ("Thay bằng", "Thay bằng, ví dụ Việt Nam"),
        "macro-find" => ("Tìm gõ tắt", "Tìm gõ tắt"),
        "find-word" => ("Tìm chữ đã học", "Tìm chữ"),
        "mine-word" => ("Chữ cần thêm vào Chữ của tôi", "Chữ cần thêm, vd. tbong, roé"),
        "source" => ("Chữ gốc", ""),
        _ => ("Kết quả", ""),
    }
}
/// A question's title, text and the button that goes ahead.
pub fn dialog(_id: &str) -> (&'static str, &'static str, &'static str) {
    ("Quên những gì Đoán dấu đã học?", "Đoán dấu sẽ chỉ đoán theo bảng, như trên máy mới cài. “Chữ của tôi” ở trang Nâng cao vẫn giữ. Việc này không hoàn tác được.", "Quên hết")
}

type Id = &'static str;
#[derive(Clone, Copy)]
pub enum Side { None, Toggle(Id), Choice(Id), Keys(&'static str), Push(Id, &'static str), Primary(Id, &'static str), Both(Id, &'static str, Id) }

pub struct Pen<'a> { app: &'a mut App, c: &'a mut Canvas, x: i32, y: i32, w: i32, paint: bool }

impl Pen<'_> {
    fn px(&self, v: i32) -> i32 { (v as f32 * self.app.scale).round() as i32 }
    fn note(&mut self, node: Node) {
        if self.app.dialog_laying { self.app.dflow.push(node) } else { self.app.flow.push(node) }
    }
    fn hit(&mut self, r: RECT, act: Act, name: &str, help: &str) {
        self.app.hits.push(Hit { rect: r, clip: self.c.clip, act, name: name.into(), help: help.into() });
        if act.kind != Kind::Page && list_of(act.id).is_none() { self.note(Node::Item(act)); }
        if self.paint && self.app.ring && self.app.focus == Some(act) && act.kind != Kind::Edit {
            let (d, k, wide) = (self.px(3), self.px(8), self.px(2));
            let color = if act.kind == Kind::Page { self.app.look.pane_ink } else { self.app.look.accent };
            self.c.stroke(RECT { left: r.left - d, top: r.top - d, right: r.right + d, bottom: r.bottom + d }, k, wide, color);
        }
    }
    /// Plain text on the page, which a screen reader can also walk to.
    fn say(&mut self, s: &str, font: HFONT, color: u32, x: i32, y: i32, w: i32) -> i32 {
        let h = self.c.text(s, font, color, x, y, w, self.paint);
        self.app.texts.push((RECT { left: x, top: y, right: x + w, bottom: y + h }, s.into()));
        let n = Node::Text(self.app.texts.len() as u32 - 1);
        self.note(n);
        h
    }
    fn rule(&mut self, color: u32) {
        let thin = self.px(1).max(1);
        if self.paint { self.c.fill(RECT { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + thin }, 0, color); }
        self.y += thin;
    }
    fn boxed(&mut self, r: RECT, fill: u32, edge: u32) {
        let (c, w) = (self.px(6), self.px(1).max(1));
        self.c.fill(r, c, fill);
        self.c.stroke(r, c, w, edge);
    }
    fn button_width(&self, label: &str) -> i32 { self.c.width(label, self.app.fonts.body) + self.px(28) }
    #[allow(clippy::too_many_arguments)]
    fn button(&mut self, act: Act, label: &str, name: &str, icon: bool, primary: bool, x: i32, mid: i32) -> i32 {
        let k = self.app.look;
        let h = self.px(36);
        let w = if icon { h } else { self.button_width(label) };
        let r = RECT { left: x, top: mid - h / 2, right: x + w, bottom: mid - h / 2 + h };
        if self.paint {
            let hot = self.app.hover == Some(act);
            if primary { self.boxed(r, if hot { k.pane_on } else { k.act }, k.act) } else if !icon || hot { self.boxed(r, if hot { k.tint } else { k.field }, k.edge) }
            let font = if icon { self.app.fonts.icon } else { self.app.fonts.body };
            let tw = self.c.width(label, font);
            self.c.line(label, font, if primary { k.act_ink } else { k.ink }, x + (w - tw) / 2, mid, w);
        }
        self.hit(r, act, name, "");
        w
    }
    fn toggle(&mut self, id: Id, name: &str, help: &str, right: i32, mid: i32) {
        let k = self.app.look;
        let (w, h) = (self.px(46), self.px(26));
        let r = RECT { left: right - w, top: mid - h / 2, right, bottom: mid - h / 2 + h };
        if self.paint {
            let on = self.app.is_on(id);
            self.c.fill(r, h / 2, if on { k.on } else { k.field });
            if !on { let s = self.px(2); self.c.stroke(r, h / 2, s, k.edge); }
            let (m, d) = (self.px(5), h - 2 * self.px(5));
            let left = if on { r.right - m - d } else { r.left + m };
            self.c.fill(RECT { left, top: r.top + m, right: left + d, bottom: r.top + m + d }, d, if on { k.on_ink } else { k.edge });
        }
        self.hit(r, Act { kind: Kind::Toggle, id, row: 0 }, name, help);
    }
    fn choice(&mut self, id: Id, name: &str, help: &str, left: i32, w: i32, mid: i32) {
        let k = self.app.look;
        let h = self.px(36);
        let act = Act { kind: Kind::Choice, id, row: 0 };
        let r = RECT { left, top: mid - h / 2, right: left + w, bottom: mid - h / 2 + h };
        if self.paint {
            let hot = self.app.hover == Some(act);
            self.boxed(r, k.field, if hot { k.ink } else { k.edge });
            self.c.line(choices(id)[self.app.picked(id)], self.app.fonts.body, k.ink, left + self.px(12), mid, w - self.px(40));
            let size = 5.0 * self.app.scale;
            self.c.chevron(r.right - self.px(18), mid, size, false, k.soft);
        }
        self.hit(r, act, name, help);
    }
    fn field(&mut self, id: Id, r: RECT, multi: bool) {
        let k = self.app.look;
        let focused = self.app.focus.is_some_and(|f| f.kind == Kind::Edit && f.id == id);
        if self.paint {
            self.boxed(r, k.field, if focused { k.accent } else { k.edge });
            if focused { let (c, w) = (self.px(6), self.px(2)); self.c.stroke(r, c, w, k.accent); }
        }
        let font = if id == "try" { self.app.fonts.field } else { self.app.fonts.body };
        let line = self.c.text("Ậg", font, 0, 0, 0, self.w, false);
        let pad = self.px(if id == "try" { 14 } else { 10 });
        let inner = if multi {
            RECT { left: r.left + pad, top: r.top + self.px(8), right: r.right - self.px(16), bottom: r.bottom - self.px(8) }
        } else {
            let top = (r.top + r.bottom - line) / 2;
            RECT { left: r.left + pad, top, right: r.right - pad, bottom: top + line }
        };
        self.app.places.push(Place { id, rect: inner, clip: self.c.clip, multi });
        self.hit(r, Act { kind: Kind::Edit, id, row: 0 }, field_name(id).0, "");
        if self.app.dialog.is_some() {
            if !self.paint { return; }
            // The real field is hidden under the question; its words stay in the picture.
            let s = self.app.field_text(id);
            let (s, color) = if s.is_empty() { (field_name(id).1.to_string(), k.soft) } else { (s, k.ink) };
            let old = self.c.clip_to(inner);
            let w = inner.right - inner.left;
            if multi { self.c.text(&s, font, color, inner.left, inner.top, w, true); } else { self.c.line(&s, font, color, inner.left, (inner.top + inner.bottom) / 2, w); }
            self.c.set_clip(old);
        } else if multi {
            let (all, first) = self.app.field_lines(id);
            let seen = (inner.bottom - inner.top) / line.max(1);
            if all > seen {
                let t = thumb(RECT { left: r.right - self.px(12), top: r.top + self.px(4), right: r.right - self.px(4), bottom: r.bottom - self.px(4) }, all, first, seen, self.px(24));
                self.app.bars.push(ScrollBar { of: Bar::Field(id), thumb: t, area: r, all, seen });
                if self.paint { self.c.fill(t, self.px(4), k.edge); }
            }
        }
    }
    fn side_width(&self, side: Side) -> i32 {
        match side {
            Side::None => 0,
            Side::Toggle(_) => self.px(46),
            Side::Choice(_) => self.px(232),
            Side::Keys(s) => self.c.width(s, self.app.fonts.typed),
            Side::Push(_, s) | Side::Primary(_, s) => self.button_width(s),
            Side::Both(_, s, _) => self.button_width(s) + self.px(62),
        }
    }
    fn side(&mut self, side: Side, name: &str, help: &str, right: i32, mid: i32) {
        match side {
            Side::None => {}
            Side::Toggle(id) => self.toggle(id, name, help, right, mid),
            Side::Choice(id) => { let w = self.px(232); self.choice(id, name, help, right - w, w, mid) }
            Side::Keys(s) => {
                let f = self.app.fonts.typed;
                let (w, h) = (self.c.width(s, f), self.c.text(s, f, 0, 0, 0, self.w, false));
                let (k, more) = (self.app.look.ink, self.px(8));
                self.say(s, f, k, right - w, mid - h / 2, w + more);
            }
            Side::Push(id, s) | Side::Primary(id, s) => {
                let w = self.button_width(s);
                self.button(push(id), s, s, false, matches!(side, Side::Primary(..)), right - w, mid);
            }
            Side::Both(id, s, toggle) => {
                let w = self.button_width(s);
                self.button(push(id), s, s, false, false, right - w - self.px(62), mid);
                self.toggle(toggle, name, help, right, mid);
            }
        }
    }
    /// A setting: its name, what it does, an example as typed, and its control on the right (below, in a narrow window).
    fn row(&mut self, label: &str, help: &str, example: &str, side: Side, inset: i32, line: bool) {
        let k = self.app.look;
        let parts = [(label, self.app.fonts.label, k.ink), (help, self.app.fonts.help, k.soft), (example, self.app.fonts.typed, k.accent)];
        let (x, w) = (self.x + inset, self.w - 2 * inset);
        let sw = self.side_width(side);
        let mut tw = w - sw - if sw == 0 { 0 } else { self.px(32) };
        let under = tw < self.px(180) && !matches!(side, Side::None | Side::Toggle(_));
        if under { tw = w; }
        let gap = self.px(4);
        let mut h = -gap;
        for (s, f, c) in parts { if !s.is_empty() { h += self.c.text(s, f, c, 0, 0, tw, false) + gap; } }
        let pad = self.px(16);
        let full = h.max(self.px(26)) + 2 * pad + if under { self.px(48) } else { 0 };
        if inset > 0 && self.paint {
            let (r, c, e) = (RECT { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + full }, self.px(8), self.px(1).max(1));
            self.c.fill(r, c, k.tint);
            if self.app.hc { self.c.stroke(r, c, e, k.edge); }
        }
        let mut y = self.y + pad;
        // A switch or a choice says its label and help itself; the other rows say them as text.
        let own = matches!(side, Side::Toggle(_) | Side::Choice(_) | Side::Both(..));
        for (i, (s, f, c)) in parts.into_iter().enumerate() {
            if s.is_empty() { continue; }
            y += if own && i < 2 { self.c.text(s, f, c, x, y, tw, self.paint) } else { self.say(s, f, c, x, y, tw) } + gap;
        }
        if under { let mid = self.y + full - pad - self.px(18); self.side(side, label, help, x + sw, mid); } else { let mid = self.y + full / 2; self.side(side, label, help, x + w, mid); }
        self.y += full;
        if line { self.rule(k.hair); }
    }
    fn heading(&mut self, s: &str) {
        self.y += self.px(28);
        let (f, k) = (self.app.fonts.group, self.app.look);
        self.y += self.say(s, f, k.ink, self.x, self.y, self.w) + self.px(10);
        self.rule(k.edge);
    }
    fn small(&mut self, s: &str, after: i32) {
        let (f, k) = (self.app.fonts.help, self.app.look.soft);
        self.y += self.say(s, f, k, self.x, self.y, self.w) + self.px(after);
    }
    fn group(&mut self, id: Id, label: &str, help: &str) -> bool {
        let k = self.app.look;
        let (open, top) = (self.app.is_on(id), self.y);
        let hl = self.c.text(label, self.app.fonts.group, k.ink, 0, 0, self.w, false);
        let hh = if open { 0 } else { self.c.text(help, self.app.fonts.help, k.soft, 0, 0, self.w, false) + self.px(2) };
        let full = hl + hh + self.px(30);
        let r = RECT { left: self.x, top, right: self.x + self.w, bottom: top + full };
        let act = Act { kind: Kind::Group, id, row: 0 };
        if self.paint {
            if self.app.hover == Some(act) { self.c.fill(r, 0, k.tint); }
            let y = top + self.px(16);
            self.c.text(label, self.app.fonts.group, k.ink, self.x, y, self.w, true);
            if !open { self.c.text(help, self.app.fonts.help, k.soft, self.x, y + hl + self.px(2), self.w - self.px(40), true); }
            let size = 5.0 * self.app.scale;
            self.c.chevron(r.right - self.px(12), top + full / 2, size, open, k.soft);
        }
        self.hit(r, act, label, help);
        self.y += full;
        self.rule(if open { k.edge } else { k.hair });
        open
    }
    /// A long list in its own box: every row has a place, only those in sight are drawn.
    fn list(&mut self, id: Id, find: &str) {
        let k = self.app.look;
        let shown = self.app.matching(id, find);
        let two = matches!(id, "macros" | "chat");
        let (body, tx) = (self.app.fonts.body, self.px(12));
        let kw = if two { self.px(150).min(self.w / 3) } else { 0 };
        let btns = row_buttons(id).iter().map(|b| if b.2 { self.px(40) } else { self.button_width(b.1) + self.px(4) }).sum::<i32>() + self.px(20);
        let tw = self.w - btns - tx - kw;
        let key = (tw, shown.clone());
        if self.app.measured.get(id).is_none_or(|m| m.0 != key) {
            let mut tops = vec![0];
            for &i in &shown {
                let h = if two { self.c.text(&self.app.entry(id, i).1, body, 0, 0, 0, tw, false) } else { 0 };
                tops.push(tops[tops.len() - 1] + (h + self.px(18)).max(self.px(44)));
            }
            self.app.measured.insert(id, (key, tops));
        }
        let tops = self.app.measured[id].1.clone();
        let all = tops[tops.len() - 1];
        let view = all.min(self.px(308));
        let r = RECT { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + view };
        let at = self.app.lists_at.entry(id).or_default();
        *at = (*at).clamp(0, all - view);
        let scroll = *at;
        self.note(Node::List(id));
        let old = self.c.clip_to(r);
        let first = tops.partition_point(|t| *t <= scroll).saturating_sub(1);
        for n in first..shown.len() {
            let (top, bottom) = (r.top + tops[n] - scroll, r.top + tops[n + 1] - scroll);
            if top >= r.bottom { break; }
            let mid = (top + bottom) / 2;
            let (a, b) = self.app.entry(id, shown[n]);
            if self.paint {
                self.c.line(&a, if two { self.app.fonts.label } else { body }, k.ink, r.left + tx, mid, if two { kw - tx } else { tw });
                if two { let th = self.c.text(&b, body, 0, 0, 0, tw, false); self.c.text(&b, body, k.ink, r.left + tx + kw, mid - th / 2, tw, true); }
                if n + 1 < shown.len() { self.c.fill(RECT { left: r.left, top: bottom - 1, right: r.right, bottom }, 0, k.hair); }
            }
            let mut x = r.right - btns + self.px(4);
            for (bid, label, icon) in row_buttons(id) {
                x += self.button(Act { kind: Kind::Push, id: bid, row: n as u32 }, label, &button_name(bid, &a), *icon, false, x, mid) + self.px(4);
            }
        }
        if all > view {
            let t = thumb(RECT { left: r.right - self.px(10), top: r.top + self.px(2), right: r.right - self.px(2), bottom: r.bottom - self.px(2) }, all, scroll, view, self.px(28));
            self.app.bars.push(ScrollBar { of: Bar::List(id), thumb: t, area: r, all, seen: view });
            if self.paint { self.c.fill(t, self.px(4), k.edge); }
        }
        self.c.set_clip(old);
        self.app.lists.push(ListBox { id, rect: r, scroll, tops, shown });
        self.y += view;
        self.rule(k.hair);
    }

    fn typing(&mut self) {
        let inset = self.px(20);
        self.row("Gõ tiếng Việt", "Đổi như khi bấm biểu tượng V / E cạnh đồng hồ.", "", Side::Toggle("vietnamese"), inset, false);
        self.y += self.px(16);
        let example = match self.app.picked("method") {
            1 => "tie61ng Vie65t → tiếng Việt",
            2 => "tie^'ng Vie^.t → tiếng Việt",
            _ => "tieengs Vieetj → tiếng Việt",
        };
        self.row("Kiểu gõ", "", example, Side::Choice("method"), 0, true);
        self.row("Phím đổi Anh / Việt", "Windows lo việc đổi này, nên phím dùng được trong mọi app. Win+Space cũng được.", "", Side::Keys("Ctrl+Shift"), 0, true);
        self.row("Gõ thử", "Ô này gõ bằng chính Ngó Sen đang chạy, với cài đặt đang chọn.", "", Side::None, 0, false);
        self.y -= self.px(6);
        let r = RECT { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + self.px(52) };
        self.field("try", r, false);
        self.y = r.bottom + self.px(20);
        self.rule(self.app.look.hair);
        self.row("Sửa chữ gõ sai", "Sửa chữ gõ trượt phím. Gõ Telex thì sửa cả chữ trượt hai, ba phím: rhyws thành thứ. Thỉnh thoảng đổi cả chữ vốn đúng, như env thành ven: bấm Backspace ngay sau dấu cách thì trả lại chữ như đã gõ. Chưa chạy trong Word, PowerPoint, Terminal, Zalo và vài app khác.", "xem phmi → xem phim", Side::Toggle("fix"), 0, true);
        self.row("Học từ chữ bạn gõ", "Để đoán và sửa đúng hơn, Ngó Sen lưu những chữ có dấu bạn gõ, ngay trên máy này. Không gửi đi đâu.", "", Side::Both("learned", "Xem chữ đã học", "learn"), 0, false);
    }
    fn quick(&mut self) {
        self.y -= self.px(12);
        self.small("Đang bớt khoảng 18% số phím so với gõ đủ chữ.", 0);
        self.heading("Gõ tắt");
        self.row("Gõ tắt", "Gõ chữ tắt rồi dấu cách hoặc dấu câu: ra cả cụm.", "", Side::Toggle("macros"), 0, true);
        self.y += self.px(16);
        let (label, ink) = (self.app.fonts.label, self.app.look.ink);
        self.y += self.say("Thêm gõ tắt", label, ink, self.x, self.y, self.w) + self.px(8);
        let (h, gap, add) = (self.px(36), self.px(8), self.button_width("Thêm"));
        let kw = self.px(170).min((self.w - add) / 3);
        let (x, y) = (self.x, self.y);
        self.field("macro-key", RECT { left: x, top: y, right: x + kw, bottom: y + h }, false);
        self.field("macro-text", RECT { left: x + kw + gap, top: y, right: x + self.w - add - gap, bottom: y + h }, false);
        self.button(push("macro-add"), "Thêm", "Thêm", false, true, x + self.w - add, y + h / 2);
        self.y += h + gap;
        self.small("Chữ tắt là chữ cái, hoặc ký hiệu như >= hay g.h, tối đa 32. Trong chữ thay, $DATE ra ngày hôm nay, $TIME ra giờ.", 20);
        let (a, b) = (self.button_width("Nhập từ tệp…"), self.button_width("Lưu ra tệp…"));
        let narrow = self.w - a - b - 2 * gap < self.px(160);
        let fw = if narrow { self.w } else { self.w - a - b - 2 * gap };
        let y = self.y;
        self.field("macro-find", RECT { left: x, top: y, right: x + fw, bottom: y + h }, false);
        if narrow { self.y += h + gap; }
        let (bx, mid) = (if narrow { x } else { x + fw + gap }, self.y + h / 2);
        self.button(push("import"), "Nhập từ tệp…", "Nhập từ tệp…", false, false, bx, mid);
        self.button(push("export"), "Lưu ra tệp…", "Lưu ra tệp…", false, false, bx + a + gap, mid);
        self.y += h + self.px(12);
        self.list("macros", "macro-find");
        self.y += self.px(12);
        self.small("Gõ tắt không chạy trong ô tìm kiếm của Start và các app chạy cách ly: bảng được giữ riêng, các app đó không đọc được. Đừng lưu mật khẩu vào đây.", 12);
        self.rule(self.app.look.hair);
        let open = self.app.is_on("chat-open");
        self.row("Bung chữ viết tắt khi chat", "Danh sách có sẵn. Bung bằng dấu cách thì xoá ngay sau đó sẽ ra lại chữ vừa gõ. Chữ nào muốn luôn để nguyên thì chọn trong danh sách. Không bung trong Terminal, kể cả terminal trong VS Code.", "ko → không    dc → được", Side::Both("chat-view", if open { "Ẩn danh sách" } else { "Xem danh sách" }, "chat"), 0, true);
        if open { self.list("chat", ""); }
        self.heading("Bớt phím");
        self.row("Gõ w ra ư", "Với Telex, uw luôn ra ư dù chọn gì.", "", Side::Choice("w"), 0, true);
        self.row("Gõ [ ] ra ơ ư", "{ } ra Ơ Ư. Cần gõ dấu ngoặc thì chọn Không.", "", Side::Choice("bracket"), 0, true);
        self.row("Âm cuối một phím", "Cuối chữ, g thay ng, h thay nh, k thay ch. Gõ đủ chữ vẫn ra đúng. Vài từ tiếng Anh cũng đổi theo: log ra long.", "khoog → không    ah → anh", Side::Toggle("finals"), 0, true);
        self.row("Phụ âm đầu một phím", "Đầu chữ, z thay đ, f thay ph, j thay gi, q thay qu. zalo, facebook vẫn giữ nguyên, nhưng fair ra phải.", "zi → đi    jos → gió", Side::Toggle("onsets"), 0, true);
        self.row("Hai dấu cách ra dấu chấm", "Gõ hai dấu cách liền nhau để kết câu.", "xong␣␣ → xong. ", Side::Toggle("period"), 0, true);
        self.row("Tự viết hoa đầu câu và đầu dòng", "Chữ đầu tiên sau . ! ? và dấu cách, sau Enter, hoặc ở đầu ô trống tự viết hoa. Đầu ô chỉ ở ô cho đọc được chữ.", "xong. roi → xong. Roi", Side::Toggle("capital"), 0, false);
    }
    fn advanced(&mut self) {
        let gap = self.px(20);
        if self.group("g-fix", "Sửa chữ", "Đoán dấu, tự khôi phục từ gõ sai, phím chốt chữ") {
            self.row("Thêm dấu cho chữ gõ không dấu (Đoán dấu)", "Nó cũng đổi cả chữ bạn cố ý gõ không dấu, như mac, nên được tắt sẵn. Bấm Backspace ngay sau dấu cách thì trả lại chữ như đã gõ. Chưa chạy trong Word, PowerPoint, Terminal, Zalo và vài app khác.", "toi di hoc → toi đi học", Side::Toggle("guess"), 0, true);
            self.row("Giữ chữ như đã gõ khi trả về", "Chữ Đoán dấu đã đổi mà bạn bấm Backspace trả lại đủ số lần này thì từ đó về sau giữ nguyên như gõ.", "", Side::Choice("keep"), 0, true);
            self.row("Tự khôi phục từ gõ sai", "Chữ không phải tiếng Việt trả về đúng các phím đã gõ. Khi bật Đoán dấu, chữ tiếng Anh vẫn có thể được giữ theo câu dù tắt mục này.", "windows → windows    rose → rose", Side::Toggle("restore"), 0, true);
            let example = match self.app.picked("lock") { 2 => String::new(), n => format!("d, nhấp {}, d → dd", choices("lock")[n]) };
            self.row("Phím chốt chữ", "Nhấp riêng phím này: chữ đang gõ giữ y như đang thấy.", &example, Side::Choice("lock"), 0, false);
            self.y += gap;
        }
        let now = format!("Đang dùng {}, bỏ dấu {}", choices("charset")[self.app.picked("charset")], if self.app.picked("style") == 0 { "kiểu mới" } else { "kiểu cũ" });
        if self.group("g-charset", "Bảng mã và cách bỏ dấu", &now) {
            self.row("Bảng mã", "Unicode cho mọi việc. Chỉ chọn TCVN3 (ABC) hay VNI Windows khi soạn văn bản dùng font cũ như .VnTime, VNI-Times: ở nơi khác chữ sẽ ra ký tự lạ. Cửa sổ dòng lệnh luôn gõ Unicode.", "", Side::Choice("charset"), 0, true);
            self.row("Cách bỏ dấu", "Dấu nằm ở đâu khi chữ có hai nguyên âm.", "", Side::Choice("style"), 0, false);
            self.y += gap;
        }
        if self.group("g-mine", "Chữ của tôi", "Những chữ Ngó Sen luôn coi là đúng") {
            self.row("Dùng Chữ của tôi", "Không sửa thành chữ khác, cũng không trả chữ có dấu về phím đã gõ.", "", Side::Both("mine", "Xem và thêm chữ", "mine-on"), 0, false);
            self.y += gap;
        }
        if self.group("g-dash", "Dấu câu", "Hai gạch nối ra gạch dài") {
            self.row("Hai gạch nối ra gạch dài", "Trong cửa sổ dòng lệnh và ô địa chỉ, -- giữ nguyên.", "a--b → a—b", Side::Toggle("dash"), 0, false);
            self.y += gap;
        }
        if self.group("g-look", "Giao diện", "Biểu tượng trên thanh tác vụ") {
            self.row("Biểu tượng trên thanh tác vụ", "Biểu tượng cạnh đồng hồ cho biết đang gõ tiếng Việt hay tiếng Anh.", "", Side::Choice("tray"), 0, false);
        }
    }
    fn convert(&mut self) {
        self.row("Bảng mã", "Chữ gõ bằng font .VnTime hay VNI-Times dùng bảng mã cũ. Chọn bảng mã gốc của chữ.", "", Side::None, 0, false);
        self.y -= self.px(6);
        let (h, gap) = (self.px(36), self.px(8));
        let cw = ((self.w - h - 2 * gap) / 2).min(self.px(232));
        let (x, mid) = (self.x, self.y + h / 2);
        self.choice("from", "Từ bảng mã", "", x, cw, mid);
        self.button(push("swap"), "\u{E8AB}", "Đổi chiều", true, false, x + cw + gap, mid);
        self.choice("to", "Sang bảng mã", "", x + cw + h + 2 * gap, cw, mid);
        self.y += h + self.px(16);
        self.rule(self.app.look.hair);
        self.row("Chữ hoa, chữ thường", "", "", Side::Choice("case"), 0, true);
        self.row("Bỏ dấu", "", "Tiếng Việt → Tieng Viet", Side::Toggle("strip"), 0, true);
        self.y += self.px(16);
        let gap = self.px(16);
        let half = (self.w - gap) / 2;
        let (f, k, fh) = (self.app.fonts.label, self.app.look.ink, self.px(148));
        let (x, y) = (self.x, self.y);
        let lh = self.c.text("Ậg", f, 0, 0, 0, half, false) + self.px(6);
        for (n, id) in ["source", "result"].into_iter().enumerate() {
            let left = x + n as i32 * (half + gap);
            self.say(field_name(id).0, f, k, left, y, half);
            self.field(id, RECT { left, top: y + lh, right: left + half, bottom: y + lh + fh }, true);
        }
        self.y = y + lh + fh + self.px(12);
        // Dán, Xoá, Chép kết quả, ending at the right edge.
        let labels = [("paste", "Dán"), ("clear", "Xoá"), ("copy-result", "Chép kết quả")];
        let mut x = self.x + self.w - labels.iter().map(|l| self.button_width(l.1)).sum::<i32>() - 2 * self.px(8);
        let mid = self.y + self.px(18);
        for (id, s) in labels { x += self.button(push(id), s, s, false, id == "copy-result", x, mid) + self.px(8); }
        self.y += self.px(36);
        self.heading("Chuyển mã ngay trong app");
        self.row("Phím chuyển mã", "Chọn chữ trong app rồi bấm phím này: Ngó Sen đổi đoạn đó theo bảng mã ở trên. Ctrl+Z trả lại chữ cũ. Thứ bạn đã chép vẫn còn trong clipboard.", "", Side::Choice("hotkey"), 0, false);
    }
    fn backup(&mut self) {
        self.row("Sao lưu ra tệp", "Mọi cài đặt, bảng gõ tắt, Chữ của tôi và chữ viết tắt để nguyên. Ai có tệp cũng đọc được: đừng đưa người khác nếu gõ tắt có địa chỉ hay số tài khoản.", "", Side::Primary("save", "Sao lưu…"), 0, false);
        let k = self.app.look;
        let (s, m, gap) = (self.px(20), self.px(32), self.px(4));
        let (body, small) = (self.app.fonts.body, self.app.fonts.help);
        let (label, help) = ("Kèm chữ đã học", "Chữ đã học có thể cho thấy câu bạn từng gõ. Chỉ kèm khi tệp dành cho chính bạn.");
        let h = self.c.text(label, body, 0, 0, 0, self.w, false);
        let hh = self.c.text(help, small, 0, 0, 0, self.w - m, false);
        let r = RECT { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + h + hh + gap };
        if self.paint {
            let b = RECT { left: r.left, top: r.top + (h - s) / 2, right: r.left + s, bottom: r.top + (h - s) / 2 + s };
            let on = self.app.is_on("with-learned");
            self.boxed(b, if on { k.on } else { k.field }, if on { k.on } else { k.edge });
            if on { let f = self.app.fonts.icon; let w = self.c.width("\u{E73E}", f); self.c.line("\u{E73E}", f, k.on_ink, b.left + (s - w) / 2, (b.top + b.bottom) / 2, s); }
            self.c.text(label, body, k.ink, self.x + m, self.y, self.w - m, true);
            self.c.text(help, small, k.soft, self.x + m, self.y + h + gap, self.w - m, true);
        }
        self.hit(r, Act { kind: Kind::Check, id: "with-learned", row: 0 }, label, help);
        self.y = r.bottom + self.px(20);
        self.rule(k.hair);
        self.row("Khôi phục từ tệp", "Cài đặt và các bảng trong tệp thay cho những gì đang dùng. Dùng ngay, hoàn tác được. Phím chuyển Anh/Việt là của Windows nên không có trong tệp. Nhận cả tệp của Ngó Sen trên Linux.", "", Side::Push("restore-file", "Khôi phục…"), 0, false);
    }
    fn check(&mut self) {
        let inset = self.px(20);
        let bad = !self.app.is_on("fixed");
        let (a, b) = if bad { ("Có 1 việc cần sửa", "Bấm Gỡ giúp tôi ở dòng bị lỗi.") } else { ("Mọi thứ đã sẵn sàng", "Bộ cài đã làm đủ các việc dưới đây.") };
        self.row(a, b, "", Side::Push("recheck", "Kiểm tra lại"), inset, false);
        self.y += self.px(8);
        let rows = [
            if bad { ("Có bàn phím tiếng Việt khác: Vietnamese Telex", "Ctrl+Shift có thể dừng ở bàn phím đó thay vì Ngó Sen.", false) } else { ("Không có bàn phím tiếng Việt khác", "Ctrl+Shift chỉ đổi giữa tiếng Anh và Ngó Sen.", true) },
            ("Không có bộ gõ tiếng Việt khác đang chạy", "Không thấy UniKey, EVKey, OpenKey hay GoTiengViet.", true),
            ("Bộ gõ đã cài vào Windows", "Cho cả app 64-bit và app 32-bit.", true),
            ("Ngó Sen có trong danh sách bàn phím", "Chọn được bằng Ctrl+Shift và Win+Space.", true),
            ("Chương trình nền của Ngó Sen đang chạy", "Nó báo khi một bộ gõ khác (UniKey, EVKey…) cùng chạy, và trên Windows 10 đưa Win+Space về Ngó Sen.", true),
            ("Ctrl+Shift đổi tiếng Anh và tiếng Việt", "Bấm Ctrl+Shift để đổi giữa tiếng Anh và Ngó Sen.", true),
            ("Ô tìm kiếm của Start được đọc cài đặt", "Kiểu gõ bạn chọn cũng dùng trong ô tìm kiếm.", true),
        ];
        let k = self.app.look;
        let m = self.px(36);
        (self.x, self.w) = (self.x + m, self.w - m);
        for (n, (title, detail, good)) in rows.iter().enumerate() {
            let mid = self.y + self.px(27);
            self.row(title, detail, "", if *good { Side::None } else { Side::Push("remove", "Gỡ giúp tôi") }, 0, n + 1 < rows.len());
            if self.paint { self.c.line(if *good { "\u{E73E}" } else { "\u{E783}" }, self.app.fonts.icon, if *good { k.accent } else { k.bad }, self.x - m + self.px(4), mid, m); }
        }
        (self.x, self.w) = (self.x - m, self.w + m);
        self.heading("Gửi lỗi");
        self.row("Lưu nhật ký gõ", "Ngay sau khi gõ bị lỗi, chọn Lưu nhật ký gõ trong menu Ngó Sen (biểu tượng cạnh đồng hồ hoặc nút V) rồi gửi tệp đó. Tệp ghi việc bộ gõ làm trong khoảng nửa phút vừa qua, không có chữ đã gõ.", "", Side::Push("save-log", "Lưu nhật ký gõ"), 0, true);
        self.row("Ghi nhật ký", "Ghi liên tục vào tệp việc bộ gõ làm ở từng phím, cho lỗi cần theo dõi lâu; thường chỉ cần Lưu nhật ký gõ ở trên. Không ghi chữ đã gõ. Bật lên là bắt đầu nhật ký mới; gửi xong thì tắt.", "", Side::Toggle("log"), 0, true);
        self.row("Thư mục nhật ký", "Chưa có nhật ký liên tục. Nhật ký gõ đã lưu cũng nằm trong thư mục này.", "", Side::Push("folder", "Mở thư mục"), 0, true);
        self.row("Thông tin máy", "Phiên bản Windows và Ngó Sen, các cài đặt, kết quả kiểm tra ở trên và cách bộ gõ thấy ô gõ của từng app. Không có chữ đã gõ, không có nội dung gõ tắt.", "", Side::Primary("copy-info", "Chép thông tin máy"), 0, false);
    }
    fn about(&mut self) {
        let (s, k) = (self.px(64), self.app.look);
        let (x, w, top) = (self.x, self.w, self.y);
        if self.paint { self.app.draw_icon(self.c.dc, x, top, s); }
        (self.x, self.w) = (x + s + self.px(20), w - s - self.px(20));
        let (big, body, help) = (self.app.fonts.title, self.app.fonts.body, self.app.fonts.help);
        self.y -= self.px(6);
        self.y += self.say("Ngó Sen", big, k.ink, self.x, self.y, self.w) + self.px(2);
        self.y += self.say("Phiên bản 1.4.0 · bản dựng 22/12/2026", body, k.soft, self.x, self.y, self.w) + self.px(10);
        self.y += self.say("Bộ gõ tiếng Việt cho Windows, cùng lõi gõ với Ngó Sen trên Linux.", body, k.ink, self.x, self.y, self.w) + self.px(4);
        self.y += self.say("Phát triển bởi Nguyen Phi.", help, k.soft, self.x, self.y, self.w) + self.px(20);
        (self.x, self.w) = (x, w);
        let inset = self.px(20);
        self.row("Đã có Ngó Sen 1.5.0", "Cài đè lên bản đang dùng, cài đặt của bạn vẫn giữ nguyên.", "", Side::Primary("download", "Tải về"), inset, false);
        self.y += self.px(8);
        self.row("Website", "ngosen.github.io: hướng dẫn và bản mới.", "", Side::Push("website", "Mở website"), 0, true);
        self.row("Báo khi có bản mới", "Mỗi ngày Ngó Sen hỏi GitHub một lần xem có bản mới không. GitHub chỉ thấy địa chỉ IP, như khi bạn mở trang đó bằng trình duyệt. Không gửi chữ bạn gõ.", "", Side::Toggle("update"), 0, true);
        self.row("Báo lỗi hoặc góp ý", "Nhắn Ngó Sen qua Messenger hoặc báo trên GitHub. Chép thông tin máy rồi dán kèm để tìm lỗi nhanh hơn.", "", Side::None, 0, false);
        self.y -= self.px(4);
        let mut bx = self.x;
        for (id, s) in [("copy-info", "Chép thông tin máy"), ("messenger", "Mở Messenger"), ("github", "Báo lỗi trên GitHub")] {
            let bw = self.button_width(s);
            if bx > self.x && bx + bw > self.x + self.w { bx = self.x; self.y += self.px(44); }
            let mid = self.y + self.px(18);
            self.button(push(id), s, s, false, false, bx, mid);
            bx += bw + self.px(8);
        }
        self.y += self.px(36);
        self.heading("Ghi công");
        self.y += self.px(14);
        self.small("Lõi gõ ngosen-bamboo của Ngó Sen trên Linux (LGPL-2.1), dựa trên bamboo-core (MIT).", 4);
        self.small("Ngó Sen phát hành theo giấy phép GNU GPL phiên bản 3.", 0);
    }
    fn learned(&mut self) {
        self.small("Chữ không có trong bảng đoán mà bạn hay gõ, như tên riêng. Ngó Sen học nhầm chữ nào thì bấm Quên chữ đó.", 16);
        let n = format!("Đã học {} chữ mới.", self.app.words.len());
        let (f, k) = (self.app.fonts.label, self.app.look.ink);
        self.y += self.say(&n, f, k, self.x, self.y, self.w) + self.px(10);
        let r = RECT { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + self.px(36) };
        self.field("find-word", r, false);
        self.y = r.bottom + self.px(12);
        self.list("learned", "find-word");
        self.row("Những gì Đoán dấu đã học", "Quên hết thì Đoán dấu chỉ đoán theo bảng, như trên máy mới cài.", "", Side::Push("forget", "Quên hết…"), 0, true);
        if self.group("g-how", "Học thế nào, lưu ở đâu", "Học gì, không học ở đâu, và lưu trong tệp nào") {
            self.y += self.px(14);
            self.small("Học những chữ có dấu đã vào ô: chữ bạn tự gõ có dấu, chữ Đoán dấu thêm dấu mà bạn để yên, và chữ bạn bấm Backspace trả lại như đã gõ đủ số lần đã chọn.", 8);
            self.small("Không học trong ô mật khẩu; trong VS Code và các trình soạn làm từ VS Code; trong app chạy cách ly như ô tìm kiếm của Start.", 8);
        }
    }
    fn mine(&mut self) {
        self.small("Ngó Sen coi những chữ này là đúng: không sửa thành chữ khác, cũng không trả chữ có dấu về phím đã gõ.", 8);
        self.small("Ô thêm chữ cũng gõ bằng Ngó Sen: chữ có dấu bị trả về phím đã gõ thì nhấp phím chốt chữ (mặc định Ctrl) để giữ dấu rồi bấm Thêm, hoặc dán chữ vào.", 16);
        let (h, add) = (self.px(36), self.button_width("Thêm"));
        let r = RECT { left: self.x, top: self.y, right: self.x + self.w - add - self.px(8), bottom: self.y + h };
        self.field("mine-word", r, false);
        self.button(push("mine-add"), "Thêm", "Thêm", false, true, self.x + self.w - add, self.y + h / 2);
        self.y = r.bottom + self.px(16);
        self.list("mine", "");
    }
}

pub fn push(id: Id) -> Act { Act { kind: Kind::Push, id, row: 0 } }

/// Where a scroll bar's thumb sits in `r`.
fn thumb(r: RECT, all: i32, at: i32, seen: i32, least: i32) -> RECT {
    let room = r.bottom - r.top;
    let size = (room * seen / all.max(1)).max(least).min(room);
    let top = r.top + (room - size) * at / (all - seen).max(1);
    RECT { left: r.left, top, right: r.right, bottom: top + size }
}

pub fn layout(app: &mut App, c: &mut Canvas, paint: bool) {
    let k = app.look;
    let (w, h, page, sub, scroll) = (c.w, c.h, app.page, app.sub, app.scroll);
    app.hits.clear();
    app.places.clear();
    app.bars.clear();
    app.texts.clear();
    app.flow.clear();
    app.dflow.clear();
    app.lists.clear();
    app.dialog_laying = false;
    let whole = RECT { left: 0, top: 0, right: w, bottom: h };
    if paint { c.fill(whole, 0, k.paper); }
    let mut p = Pen { app, c, x: 0, y: 0, w: 0, paint };
    let (nav, thin) = (p.px(NAV), p.px(1).max(1));
    let bar = if p.app.toast.is_some() { p.px(56) } else { 0 };
    let view = RECT { left: nav, top: 0, right: w, bottom: h - bar };
    p.app.view = view;
    p.c.set_clip(view);
    p.x = nav + p.px(40);
    p.w = (w - nav).min(p.px(860)) - p.px(80);
    p.y = p.px(28) - scroll;
    let title = match sub { Some("learned") => "Chữ đã học", Some(_) => "Chữ của tôi", None => PAGES[page] };
    let f = p.app.fonts.title;
    let th = p.c.text("Ậg", f, 0, 0, 0, p.w, false);
    let mut tx = p.x;
    if sub.is_some() {
        let (x, mid) = (p.x - p.px(8), p.y + th / 2 + p.px(1));
        tx = x + p.button(push("back"), "\u{E72B}", "Quay lại", true, false, x, mid) + p.px(8);
    }
    let (y, tw) = (p.y, p.x + p.w - tx);
    p.say(title, f, k.ink, tx, y, tw);
    p.y += th + p.px(20);
    match (sub, page) {
        (Some("learned"), _) => p.learned(),
        (Some(_), _) => p.mine(),
        (_, 0) => p.typing(),
        (_, 1) => p.quick(),
        (_, 2) => p.advanced(),
        (_, 3) => p.convert(),
        (_, 4) => p.backup(),
        (_, 5) => p.check(),
        _ => p.about(),
    }
    let height = p.y + scroll + p.px(48);
    p.app.height = height;
    let seen = view.bottom;
    if height > seen {
        let m = p.px(4);
        let t = thumb(RECT { left: w - m - p.px(8), top: m, right: w - m, bottom: seen - m }, height, scroll, seen, p.px(32));
        p.app.bars.insert(0, ScrollBar { of: Bar::Page, thumb: t, area: view, all: height, seen });
        if paint { p.c.fill(t, p.px(4), k.edge); }
    }
    p.c.set_clip(whole);
    if let Some(s) = p.app.toast.clone() {
        let (top, mid) = (h - bar, h - bar / 2);
        if paint {
            p.c.fill(RECT { left: nav, top, right: w, bottom: h }, 0, k.tint);
            p.c.fill(RECT { left: nav, top, right: w, bottom: top + thin }, 0, k.hair);
        }
        let (right, bw, f) = (w - p.px(24), p.button_width("Hoàn tác"), p.app.fonts.body);
        let th = p.c.text(&s, f, 0, 0, 0, w, false);
        let (left, tw) = (nav + p.px(40), right - bw - nav - p.px(56));
        p.say(&s, f, k.ink, left, mid - th / 2, tw);
        p.button(push("undo"), "Hoàn tác", "Hoàn tác", false, false, right - bw, mid);
    }
    if paint {
        p.c.fill(RECT { left: 0, top: 0, right: nav, bottom: h }, 0, k.pane);
        if p.app.hc { p.c.fill(RECT { left: nav - thin, top: 0, right: nav, bottom: h }, 0, k.edge); }
        p.c.text("Ngó Sen", p.app.fonts.wordmark, k.pane_ink, p.px(28), p.px(16), nav, true);
    }
    for (i, name) in PAGES.iter().enumerate() {
        let top = p.px(72 + 44 * i as i32);
        let r = RECT { left: p.px(16), top, right: nav - p.px(16), bottom: top + p.px(40) };
        let act = Act { kind: Kind::Page, id: "page", row: i as u32 };
        let on = i == page;
        if paint {
            if on { let c = p.px(6); p.c.fill(r, c, k.pane_on); }
            let color = if on { k.pane_on_ink } else if p.app.hover == Some(act) { k.pane_ink } else { k.pane_soft };
            p.c.line(name, if on { p.app.fonts.label } else { p.app.fonts.body }, color, r.left + p.px(12), (r.top + r.bottom) / 2, nav);
        }
        p.hit(r, act, name, "");
    }
    let Some(id) = p.app.dialog else { return };
    if paint { p.c.shade(whole); }
    p.app.dialog_laying = true;
    p.app.hits.clear();
    p.app.bars.clear();
    let (title, text, ok) = dialog(id);
    let m = p.px(24);
    let dw = p.px(460).min(w - 2 * m);
    let (f, b, tw) = (p.app.fonts.group, p.app.fonts.body, dw - 2 * m);
    let (h1, h2) = (p.c.text(title, f, 0, 0, 0, tw, false), p.c.text(text, b, 0, 0, 0, tw, false));
    let dh = h1 + h2 + 2 * m + p.px(12 + 24 + 36);
    let r = RECT { left: (w - dw) / 2, top: (h - dh) / 2, right: (w + dw) / 2, bottom: (h + dh) / 2 };
    if paint {
        let c = p.px(10);
        p.c.fill(r, c, k.paper);
        p.c.stroke(r, c, thin, if k.dark || p.app.hc { k.edge } else { k.hair });
    }
    p.app.dialog_at = r;
    p.say(title, f, k.ink, r.left + m, r.top + m, tw);
    let below = r.top + m + h1 + p.px(12);
    p.say(text, b, k.ink, r.left + m, below, tw);
    let mid = r.bottom - m - p.px(18);
    let (a, z, gap) = (p.button_width(ok), p.button_width("Huỷ"), p.px(8));
    p.button(push("dialog-ok"), ok, ok, false, true, r.right - m - z - gap - a, mid);
    p.button(push("dialog-cancel"), "Huỷ", "Huỷ", false, false, r.right - m - z, mid);
}
