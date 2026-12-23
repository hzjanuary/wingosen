//! Lays out and draws the window in one pass: the pane, the page's blocks, the message, a question.
use super::*;
use crate::apps;
use crate::pages::{self, Block, Side};
use crate::words::{
    PAGE_ICONS, PAGES, Question, button_name, choice_icon, field_name, keep_button, list_of, question, row_buttons,
    sub_title,
};

const NAV: i32 = 236;

pub struct Pen<'a> {
    app: &'a mut App,
    c: &'a mut Canvas,
    x: i32,
    y: i32,
    w: i32,
    paint: bool,
}

impl Pen<'_> {
    fn px(&self, v: i32) -> i32 {
        (v as f32 * self.app.scale).round() as i32
    }
    fn note(&mut self, node: Node) {
        if self.app.dialog_laying { self.app.dflow.push(node) } else { self.app.flow.push(node) }
    }
    fn hit(&mut self, r: RECT, act: Act, name: &str, help: &str) {
        self.app.hits.push(Hit { rect: r, clip: self.c.clip, act, name: name.into(), help: help.into() });
        if act.kind != Kind::Page && list_of(act.id).is_none() {
            self.note(Node::Item(act));
        }
        if self.paint && self.app.ring && self.app.focus == Some(act) && act.kind != Kind::Edit {
            let (d, k, wide) = (self.px(3), self.px(8), self.px(2));
            let color = if act.kind == Kind::Page { self.app.look.pane_ink } else { self.app.look.accent };
            self.c.stroke(
                RECT { left: r.left - d, top: r.top - d, right: r.right + d, bottom: r.bottom + d },
                k,
                wide,
                color,
            );
        }
    }
    /// Plain text on the page, which a screen reader can also walk to.
    fn say(&mut self, s: &str, font: HFONT, color: u32, x: i32, y: i32, w: i32) -> i32 {
        let h = self.c.text(s, font, color, x, y, w, self.paint);
        self.app.texts.push((RECT { left: x, top: y, right: x + w, bottom: y + h }, s.into(), self.c.clip));
        let n = Node::Text(self.app.texts.len() as u32 - 1);
        self.note(n);
        h
    }
    fn rule(&mut self, color: u32) {
        let thin = self.px(1).max(1);
        if self.paint {
            self.c.fill(RECT { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + thin }, 0, color);
        }
        self.y += thin;
    }
    fn boxed(&mut self, r: RECT, fill: u32, edge: u32) {
        let (c, w) = (self.px(6), self.px(1).max(1));
        self.c.fill(r, c, fill);
        self.c.stroke(r, c, w, edge);
    }
    fn button_width(&self, label: &str) -> i32 {
        self.c.width(label, self.app.fonts.body) + self.px(28)
    }
    #[allow(clippy::too_many_arguments)]
    fn button(&mut self, act: Act, label: &str, name: &str, icon: bool, primary: bool, x: i32, mid: i32) -> i32 {
        let k = self.app.look;
        let h = self.px(36);
        let w = if icon { h } else { self.button_width(label) };
        let r = RECT { left: x, top: mid - h / 2, right: x + w, bottom: mid - h / 2 + h };
        if self.paint {
            let hot = self.app.hover == Some(act);
            let usable = self.app.state.enabled(act.id);
            if primary && usable {
                self.boxed(r, if hot { k.pane_on } else { k.act }, k.act)
            } else if !icon || hot {
                self.boxed(r, if hot { k.tint } else { k.field }, if usable { k.edge } else { k.off })
            }
            let font = if icon { self.app.fonts.icon } else { self.app.fonts.body };
            let tw = self.c.width(label, font);
            self.c.line(
                label,
                font,
                if !usable {
                    k.off
                } else if primary {
                    k.act_ink
                } else {
                    k.ink
                },
                x + (w - tw) / 2,
                mid,
                w,
            );
        }
        self.hit(r, act, name, "");
        w
    }
    fn toggle(&mut self, id: Id, name: &str, help: &str, right: i32, mid: i32) {
        let k = self.app.look;
        let (w, h) = (self.px(46), self.px(26));
        let r = RECT { left: right - w, top: mid - h / 2, right, bottom: mid - h / 2 + h };
        if self.paint {
            let (on, usable) = (self.app.state.is_on(id), self.app.state.enabled(id));
            let (fill, edge, knob) =
                if usable { (k.on, k.edge, k.on_ink) } else { (k.off_fill, k.off_fill, k.off_ink) };
            self.c.fill(r, h / 2, if on { fill } else { k.field });
            if !on {
                let s = self.px(2);
                self.c.stroke(r, h / 2, s, edge);
            }
            let (m, d) = (self.px(5), h - 2 * self.px(5));
            let left = if on { r.right - m - d } else { r.left + m };
            self.c.fill(
                RECT { left, top: r.top + m, right: left + d, bottom: r.top + m + d },
                d,
                if on { knob } else { edge },
            );
        }
        self.hit(r, Act { kind: Kind::Toggle, id, row: 0 }, name, help);
    }
    fn choice(&mut self, id: Id, name: &str, help: &str, left: i32, w: i32, mid: i32) {
        let k = self.app.look;
        let h = self.px(36);
        let act = Act { kind: Kind::Choice, id, row: 0 };
        let r = RECT { left, top: mid - h / 2, right: left + w, bottom: mid - h / 2 + h };
        if self.paint {
            let usable = self.app.state.enabled(id);
            let hot = usable && self.app.hover == Some(act);
            self.boxed(
                r,
                k.field,
                if hot {
                    k.ink
                } else if usable {
                    k.edge
                } else {
                    k.off_fill
                },
            );
            let now = self.app.state.picked(id);
            let mut x = left + self.px(12);
            if let Some(i) = choice_icon(id, now) {
                let size = self.px(20);
                self.app.draw_choice_icon(self.c, i, x, mid - size / 2, size, k.ink);
                x += size + self.px(8);
            }
            self.c.line(
                &self.app.state.choice(id),
                self.app.fonts.body,
                if usable { k.ink } else { k.off },
                x,
                mid,
                r.right - self.px(28) - x,
            );
            let size = 5.0 * self.app.scale;
            self.c.chevron(
                r.right - self.px(18),
                mid,
                size,
                false,
                if usable || !self.app.hc { k.soft } else { k.off },
            );
        }
        self.hit(r, act, name, help);
    }
    fn field(&mut self, id: Id, r: RECT, multi: bool) {
        let k = self.app.look;
        let focused = self.app.focus.is_some_and(|f| f.kind == Kind::Edit && f.id == id);
        if self.paint {
            self.boxed(r, k.field, if focused { k.accent } else { k.edge });
            if focused {
                let (c, w) = (self.px(6), self.px(2));
                self.c.stroke(r, c, w, k.accent);
            }
        }
        let font = if id == "try" { self.app.fonts.field } else { self.app.fonts.body };
        let line = self.c.text("Ậg", font, 0, 0, 0, self.w, false);
        let pad = self.px(if id == "try" { 14 } else { 10 });
        let inner = if multi {
            RECT {
                left: r.left + pad,
                top: r.top + self.px(8),
                right: r.right - self.px(16),
                bottom: r.bottom - self.px(8),
            }
        } else {
            let top = (r.top + r.bottom - line) / 2;
            RECT { left: r.left + pad, top, right: r.right - pad, bottom: top + line }
        };
        self.app.places.push(Place { id, rect: inner, clip: self.c.clip, multi });
        self.hit(r, Act { kind: Kind::Edit, id, row: 0 }, field_name(id).0, "");
        if self.app.dialog.is_some() {
            if !self.paint {
                return;
            }
            // The real field is hidden under the question; its words stay in the picture.
            let s = self.app.field_text(id);
            let (s, color) = if s.is_empty() { (field_name(id).1.to_string(), k.soft) } else { (s, k.ink) };
            let old = self.c.clip_to(inner);
            let w = inner.right - inner.left;
            if multi {
                self.c.text(&s, font, color, inner.left, inner.top, w, true);
            } else {
                self.c.line(&s, font, color, inner.left, (inner.top + inner.bottom) / 2, w);
            }
            self.c.set_clip(old);
        } else if multi {
            let (all, first) = self.app.field_lines(id);
            let seen = (inner.bottom - inner.top) / line.max(1);
            if all > seen {
                let t = thumb(
                    RECT {
                        left: r.right - self.px(12),
                        top: r.top + self.px(4),
                        right: r.right - self.px(4),
                        bottom: r.bottom - self.px(4),
                    },
                    all,
                    first,
                    seen,
                    self.px(24),
                );
                self.app.bars.push(ScrollBar { of: Bar::Field(id), thumb: t, area: r, all, seen });
                if self.paint {
                    self.c.fill(t, self.px(4), k.edge);
                }
            }
        }
    }
    fn side_width(&self, side: Side) -> i32 {
        match side {
            Side::None => 0,
            Side::Toggle(_) => self.px(46),
            Side::Choice(_) => self.px(232),
            Side::Keys(s) => self.c.width(s, self.app.fonts.typed),
            Side::Push(_, s) | Side::Main(_, s) => self.button_width(s),
            Side::Both(_, s, _) => self.button_width(s) + self.px(62),
        }
    }
    fn side(&mut self, side: Side, name: &str, help: &str, right: i32, mid: i32) {
        match side {
            Side::None => {}
            Side::Toggle(id) => self.toggle(id, name, help, right, mid),
            Side::Choice(id) => {
                let w = self.px(232);
                self.choice(id, name, help, right - w, w, mid)
            }
            Side::Keys(s) => {
                let f = self.app.fonts.typed;
                let (w, h) = (self.c.width(s, f), self.c.text(s, f, 0, 0, 0, self.w, false));
                let (k, more) = (self.app.look.ink, self.px(8));
                self.say(s, f, k, right - w, mid - h / 2, w + more);
            }
            Side::Main(id, s) => {
                let w = self.button_width(s);
                self.button(push(id), s, s, false, true, right - w, mid);
            }
            Side::Push(id, s) => {
                let w = self.button_width(s);
                self.button(push(id), s, s, false, false, right - w, mid);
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
        let parts = [
            (label, self.app.fonts.label, k.ink),
            (help, self.app.fonts.help, k.soft),
            (example, self.app.fonts.typed, k.accent),
        ];
        let (x, w) = (self.x + inset, self.w - 2 * inset);
        let sw = self.side_width(side);
        let mut tw = w - sw - if sw == 0 { 0 } else { self.px(32) };
        let under = tw < self.px(180) && !matches!(side, Side::None | Side::Toggle(_));
        if under {
            tw = w;
        }
        let gap = self.px(4);
        let mut h = -gap;
        for (s, f, c) in parts {
            if !s.is_empty() {
                h += self.c.text(s, f, c, 0, 0, tw, false) + gap;
            }
        }
        let pad = self.px(16);
        let full = h.max(self.px(26)) + 2 * pad + if under { self.px(48) } else { 0 };
        if inset > 0 && self.paint {
            let (r, c, e) = (
                RECT { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + full },
                self.px(8),
                self.px(1).max(1),
            );
            self.c.fill(r, c, k.tint);
            if self.app.hc {
                self.c.stroke(r, c, e, k.edge);
            }
        }
        let mut y = self.y + pad;
        // A switch or a choice says its label and help itself; the other rows say them as text.
        let own = matches!(side, Side::Toggle(_) | Side::Choice(_) | Side::Both(..));
        for (i, (s, f, c)) in parts.into_iter().enumerate() {
            if s.is_empty() {
                continue;
            }
            y += if own && i < 2 { self.c.text(s, f, c, x, y, tw, self.paint) } else { self.say(s, f, c, x, y, tw) }
                + gap;
        }
        if under {
            let mid = self.y + full - pad - self.px(18);
            self.side(side, label, help, x + sw, mid);
        } else {
            let mid = self.y + full / 2;
            self.side(side, label, help, x + w, mid);
        }
        self.y += full;
        if line {
            self.rule(k.hair);
        }
    }
    fn check(&mut self, id: Id, label: &'static str, help: &'static str) {
        let k = self.app.look;
        let (s, m, gap) = (self.px(20), self.px(32), self.px(4));
        let (body, small) = (self.app.fonts.body, self.app.fonts.help);
        let (x, y, w) = (self.x, self.y, self.w - m);
        let h = self.c.text(label, body, 0, 0, 0, w, false);
        let below = self.c.text(help, small, 0, 0, 0, w, false);
        let r = RECT { left: x, top: y, right: x + self.w, bottom: y + h + gap + below };
        if self.paint {
            let (on, usable) = (self.app.state.with_learned, self.app.state.enabled(id));
            let top = y + (h - s) / 2;
            let b = RECT { left: x, top, right: x + s, bottom: top + s };
            let edge = if usable { k.edge } else { k.off_fill };
            let fill = if usable { k.on } else { k.off_fill };
            self.boxed(b, if on { fill } else { k.field }, if on { fill } else { edge });
            if on {
                let (f, tick) = (self.app.fonts.icon, "\u{E73E}");
                let tw = self.c.width(tick, f);
                self.c.line(tick, f, if usable { k.on_ink } else { k.off_ink }, x + (s - tw) / 2, top + s / 2, s);
            }
            self.c.text(label, body, if usable { k.ink } else { k.off }, x + m, y, w, true);
            self.c.text(help, small, k.soft, x + m, y + h + gap, w, true);
        }
        self.hit(r, Act { kind: Kind::Check, id, row: 0 }, label, help);
        self.y = r.bottom + self.px(20);
        self.rule(k.hair);
    }
    /// A check of the machine: its state by shape and words, not by colour alone.
    fn machine(&mut self, ok: bool, title: &str, detail: &str, side: Side, line: bool) {
        let (k, m) = (self.app.look, self.px(36));
        let title_height = self.c.text(title, self.app.fonts.label, 0, 0, 0, self.w - m, false);
        let one = self.c.text("Ậg", self.app.fonts.label, 0, 0, 0, self.w, false);
        let mid = self.y + self.px(16) + one.min(title_height) / 2;
        if self.paint {
            let (mark, color) = if ok { ("\u{E73E}", k.accent) } else { ("\u{E783}", k.bad) };
            self.c.line(mark, self.app.fonts.icon, color, self.x + self.px(4), mid, m);
        }
        (self.x, self.w) = (self.x + m, self.w - m);
        self.row(title, detail, "", side, 0, line);
        (self.x, self.w) = (self.x - m, self.w + m);
    }
    fn swap(&mut self, [from, to]: [(Id, &'static str); 2]) {
        self.y -= self.px(6);
        let (h, gap) = (self.px(36), self.px(8));
        let w = ((self.w - h - 2 * gap) / 2).min(self.px(232));
        let (x, mid) = (self.x, self.y + h / 2);
        self.choice(from.0, from.1, "", x, w, mid);
        self.button(push("swap"), "\u{E8AB}", "Đổi chiều", true, false, x + w + gap, mid);
        self.choice(to.0, to.1, "", x + w + h + 2 * gap, w, mid);
        self.y += h + self.px(16);
        self.rule(self.app.look.hair);
    }
    fn pick(&mut self, id: Id, name: &'static str, (button, label): (Id, &'static str)) {
        let (h, gap, bw) = (self.px(36), self.px(8), self.button_width(label));
        self.y +=
            self.c.text(name, self.app.fonts.help, self.app.look.soft, self.x, self.y, self.w, self.paint) + self.px(4);
        let (w, mid) = (self.w - bw - gap, self.y + h / 2);
        self.choice(id, name, "", self.x, w, mid);
        self.button(push(button), label, label, false, false, self.x + w + gap, mid);
        self.y += h + self.px(12);
    }
    /// Under each other in a narrow window, where the longest item would not fit; each beside its name, as in a row.
    fn boxes(&mut self, all: [(Id, &'static str); 3]) {
        let (h, gap, n) = (self.px(36), self.px(12), all.len() as i32);
        let (f, k) = (self.app.fonts.help, self.app.look.soft);
        if self.w < self.px(560) {
            let w = self.px(232).min(self.w * 3 / 5);
            for (id, name) in all {
                let mid = self.y + h / 2;
                if self.paint {
                    self.c.line(name, f, k, self.x, mid, self.w - w - gap);
                }
                self.choice(id, name, "", self.x + self.w - w, w, mid);
                self.y += h + self.px(8);
            }
            self.y += self.px(4);
            return;
        }
        let w = (self.w - gap * (n - 1)) / n;
        let top = self.px(4) + self.c.text("Ậg", f, 0, 0, 0, w, false);
        for (i, (id, name)) in all.into_iter().enumerate() {
            let x = self.x + i as i32 * (w + gap);
            self.c.text(name, f, k, x, self.y, w, self.paint);
            self.choice(id, name, "", x, w, self.y + top + h / 2);
        }
        self.y += top + h + self.px(12);
    }
    /// The room a list's buttons take on the right of a row.
    fn row_buttons_width(&self, list: &str) -> i32 {
        let one = |b: &(Id, &str, bool)| if b.2 { self.px(40) } else { self.button_width(b.1) + self.px(4) };
        row_buttons(list).iter().map(one).sum::<i32>() + self.px(20)
    }
    /// Where the columns of the app list start; None in a narrow window, which says it all under the name.
    /// Each is as wide as its longest value, and the name takes the rest.
    fn app_columns(&self) -> Option<[i32; 3]> {
        let end = self.w - self.row_buttons_width("apps");
        let charset = end - self.px(110);
        let method = charset - self.px(140);
        let vietnamese = method - self.px(88);
        (vietnamese >= self.px(170)).then_some([vietnamese, method, charset])
    }
    /// The columns' names; a row reads them out itself.
    fn app_heads(&mut self) {
        let Some(at) = self.app_columns() else { return self.rule(self.app.look.edge) };
        let (f, k, h) = (self.app.fonts.help, self.app.look.soft, self.px(28));
        if self.paint {
            let starts = [self.px(12), at[0], at[1], at[2]];
            for (x, name) in starts.into_iter().zip(["Ứng dụng", "Tiếng Việt", "Kiểu gõ", "Bảng mã"]) {
                self.c.line(name, f, k, self.x + x, self.y + h / 2, self.w);
            }
        }
        self.y += h;
        self.rule(self.app.look.edge);
    }
    fn app_row(&self, row: usize, r: RECT, right: i32) {
        let Some(rule) = self.app.state.rules.get(row) else { return };
        let (k, fonts, columns) = (self.app.look, &self.app.fonts, self.app_columns());
        let (left, mid, gap) = (r.left + self.px(12), (r.top + r.bottom) / 2, self.px(10));
        let end = columns.map_or(right, |c| r.left + c[0]) - gap;
        let below = if columns.is_some() { rule.exe.clone() } else { apps::summary(rule) };
        self.c.line(&rule.name, fonts.label, k.ink, left, mid - gap, end - left);
        self.c.line(&below, fonts.help, k.soft, left, mid + gap, end - left);
        let Some(at) = columns else { return };
        for (n, cell) in apps::cells(rule).into_iter().enumerate() {
            let x = r.left + at[n];
            let w = at.get(n + 1).map_or(right, |next| r.left + next) - gap - x;
            let own = cell.is_some_and(|c| c != "–");
            self.c.line(cell.unwrap_or("Như chung"), fonts.body, if own { k.ink } else { k.soft }, x, mid, w);
        }
    }
    fn pair(&mut self, two: [Id; 2]) {
        let (gap, h) = (self.px(16), self.px(148));
        let w = (self.w - gap) / 2;
        let (f, k, y) = (self.app.fonts.label, self.app.look.ink, self.y);
        let top = y + self.c.text("Ậg", f, 0, 0, 0, w, false) + self.px(6);
        for (n, id) in two.into_iter().enumerate() {
            let left = self.x + n as i32 * (w + gap);
            self.say(field_name(id).0, f, k, left, y, w);
            self.field(id, RECT { left, top, right: left + w, bottom: top + h }, true);
        }
        self.y = top + h + self.px(10);
    }
    fn buttons(&mut self, all: &[(Id, &'static str)], main: Option<Id>, right: bool) {
        let (h, gap) = (self.px(36), self.px(8));
        let whole: i32 = all.iter().map(|b| self.button_width(b.1) + gap).sum::<i32>() - gap;
        let mut x = if right { self.x + (self.w - whole).max(0) } else { self.x };
        for (id, label) in all {
            // A narrow window takes the rest to another line.
            if x > self.x && x + self.button_width(label) > self.x + self.w {
                (x, self.y) = (self.x, self.y + h + gap);
            }
            x += self.button(push(id), label, label, false, main == Some(*id), x, self.y + h / 2) + gap;
        }
        self.y += h;
    }
    fn mark(&mut self, version: &str) {
        let (s, k) = (self.px(64), self.app.look);
        let (x, w, top) = (self.x, self.w, self.y);
        if self.paint {
            self.app.draw_mark(self.c, x, top, s);
        }
        let left = s + self.px(20);
        (self.x, self.w) = (x + left, w - left);
        self.y -= self.px(6);
        for (text, font, color, after) in [
            ("Ngó Sen", self.app.fonts.title, k.ink, 2),
            (version, self.app.fonts.body, k.soft, 10),
            ("Bộ gõ tiếng Việt cho Windows, cùng lõi gõ với Ngó Sen trên Linux.", self.app.fonts.body, k.ink, 4),
            ("Phát triển bởi Nguyen Phi.", self.app.fonts.help, k.soft, 20),
        ] {
            self.y += self.say(text, font, color, self.x, self.y, self.w) + self.px(after);
        }
        (self.x, self.w) = (x, w);
    }
    fn heading(&mut self, s: &str) {
        self.y += self.px(28);
        let (f, k) = (self.app.fonts.group, self.app.look);
        self.y += self.say(s, f, k.ink, self.x, self.y, self.w) + self.px(10);
        self.rule(k.edge);
    }
    fn macro_fields(&mut self, title: &str, label: &'static str, cancel: bool) {
        let (f, k) = (self.app.fonts.label, self.app.look.ink);
        self.y += self.say(title, f, k, self.x, self.y, self.w) + self.px(8);
        let (h, gap) = (self.px(36), self.px(8));
        let add = self.button_width(label);
        let stop = if cancel { self.button_width("Huỷ") + gap } else { 0 };
        let kw = self.px(170).min((self.w - add - stop) / 3);
        let (x, y, right) = (self.x, self.y, self.x + self.w);
        self.field("macro-key", RECT { left: x, top: y, right: x + kw, bottom: y + h }, false);
        let end = right - add - stop - gap;
        self.field("macro-text", RECT { left: x + kw + gap, top: y, right: end, bottom: y + h }, false);
        self.button(push("macro-add"), label, label, false, true, end + gap, y + h / 2);
        if cancel {
            self.button(push("macro-cancel"), "Huỷ", "Huỷ", false, false, end + 2 * gap + add, y + h / 2);
        }
        self.y += h + gap;
    }
    fn macro_find(&mut self) {
        let (import, export) = ("Nhập từ tệp…", "Lưu ra tệp…");
        let (h, gap) = (self.px(36), self.px(8));
        let (a, b) = (self.button_width(import), self.button_width(export));
        let beside = self.w - a - b - 2 * gap;
        let narrow = beside < self.px(160);
        let r = RECT {
            left: self.x,
            top: self.y,
            right: self.x + if narrow { self.w } else { beside },
            bottom: self.y + h,
        };
        self.field("macro-find", r, false);
        if narrow {
            self.y += h + gap;
        }
        let (x, mid) = (if narrow { self.x } else { r.right + gap }, self.y + h / 2);
        self.button(push("import"), import, import, false, false, x, mid);
        self.button(push("export"), export, export, false, false, x + a + gap, mid);
        self.y += h + self.px(12);
    }
    fn offer(&mut self, text: &str, id: Id, label: &'static str) {
        let (f, k) = (self.app.fonts.help, self.app.look.soft);
        let (w, h) = (self.button_width(label), self.px(36));
        let tw = self.w - w - self.px(12);
        let th = self.c.text(text, f, 0, 0, 0, tw, false);
        let all = h.max(th);
        self.say(text, f, k, self.x, self.y + (all - th) / 2, tw);
        self.button(push(id), label, label, false, false, self.x + self.w - w, self.y + all / 2);
        self.y += all + self.px(8);
    }
    fn small(&mut self, s: &str, after: i32) {
        let (f, k) = (self.app.fonts.help, self.app.look.soft);
        self.y += self.say(s, f, k, self.x, self.y, self.w) + self.px(after);
    }
    fn group(&mut self, id: Id, label: &str, help: &str, open: bool) {
        let k = self.app.look;
        let top = self.y;
        let hl = self.c.text(label, self.app.fonts.group, k.ink, 0, 0, self.w, false);
        let hh =
            if open { 0 } else { self.c.text(help, self.app.fonts.help, k.soft, 0, 0, self.w, false) + self.px(2) };
        let full = hl + hh + self.px(30);
        let r = RECT { left: self.x, top, right: self.x + self.w, bottom: top + full };
        let act = Act { kind: Kind::Group, id, row: 0 };
        if self.paint {
            if self.app.hover == Some(act) {
                self.c.fill(r, 0, k.tint);
            }
            let y = top + self.px(16);
            self.c.text(label, self.app.fonts.group, k.ink, self.x, y, self.w, true);
            if !open {
                self.c.text(help, self.app.fonts.help, k.soft, self.x, y + hl + self.px(2), self.w - self.px(40), true);
            }
            let size = 5.0 * self.app.scale;
            self.c.chevron(r.right - self.px(12), top + full / 2, size, open, k.soft);
        }
        self.hit(r, act, label, help);
        self.y += full;
        self.rule(if open { k.edge } else { k.hair });
    }
    /// A long list in its own box: every row has a place, only those in sight are drawn.
    fn list(&mut self, id: Id) {
        let k = self.app.look;
        if id == "apps" {
            self.app_heads();
        }
        let shown = self.app.state.shown(id).to_vec();
        let two = matches!(id, "macros" | "chat");
        let (body, tx) = (self.app.fonts.body, self.px(12));
        let kw = if two { self.px(150).min(self.w / 3) } else { 0 };
        let btns = self.row_buttons_width(id);
        let tw = self.w - btns - tx - kw;
        let key = (tw, shown.clone());
        if self.app.measured.get(id).is_none_or(|m| m.0 != key) {
            let mut tops = vec![0];
            for &i in &shown {
                let h = if two { self.c.text(&self.app.entry(id, i).1, body, 0, 0, 0, tw, false) } else { 0 };
                let least = self.px(if id == "apps" { 58 } else { 44 });
                tops.push(tops[tops.len() - 1] + (h + self.px(18)).max(least));
            }
            self.app.measured.insert(id, (key, tops));
        }
        let tops = self.app.measured[id].1.clone();
        let all = tops[tops.len() - 1];
        // Nothing stands below the apps, so the page scrolls alone.
        let view = if id == "apps" { all } else { all.min(self.px(308)) };
        let r = RECT { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + view };
        let at = self.app.lists_at.entry(id).or_default();
        *at = (*at).clamp(0, all - view);
        let scroll = *at;
        self.note(Node::List(id));
        let old = self.c.clip_to(r);
        let first = tops.partition_point(|t| *t <= scroll).saturating_sub(1);
        for n in first..shown.len() {
            let (top, bottom) = (r.top + tops[n] - scroll, r.top + tops[n + 1] - scroll);
            if top >= r.bottom {
                break;
            }
            let mid = (top + bottom) / 2;
            let (a, b) = self.app.entry(id, shown[n]);
            if self.paint {
                if id == "apps" {
                    if self.app.state.form.app.as_ref().is_some_and(|f| f.exe == a) {
                        self.c.fill(RECT { top, bottom, ..r }, 0, k.tint);
                    }
                    self.app_row(shown[n], RECT { top, bottom, ..r }, r.right - btns);
                } else {
                    self.c.line(
                        &a,
                        if two { self.app.fonts.label } else { body },
                        k.ink,
                        r.left + tx,
                        mid,
                        if two { kw - tx } else { tw },
                    );
                }
                if two {
                    let th = self.c.text(&b, body, 0, 0, 0, tw, false);
                    self.c.text(&b, body, k.ink, r.left + tx + kw, mid - th / 2, tw, true);
                }
                if n + 1 < shown.len() {
                    self.c.fill(RECT { left: r.left, top: bottom - 1, right: r.right, bottom }, 0, k.hair);
                }
            }
            let mut x = r.right - btns + self.px(4);
            let kept = self.app.state.is_kept(&a);
            for (bid, label, icon) in row_buttons(id) {
                let label = if *bid == "chat-keep" { keep_button(kept) } else { *label };
                x += self.button(
                    Act { kind: Kind::Push, id: bid, row: n as u32 },
                    label,
                    &button_name(bid, self.app.called(id, &a), kept),
                    *icon,
                    false,
                    x,
                    mid,
                ) + self.px(4);
            }
        }
        if all > view {
            let t = thumb(
                RECT {
                    left: r.right - self.px(10),
                    top: r.top + self.px(2),
                    right: r.right - self.px(2),
                    bottom: r.bottom - self.px(2),
                },
                all,
                scroll,
                view,
                self.px(28),
            );
            self.app.bars.push(ScrollBar { of: Bar::List(id), thumb: t, area: r, all, seen: view });
            if self.paint {
                self.c.fill(t, self.px(4), k.edge);
            }
        }
        self.c.set_clip(old);
        self.app.lists.push(ListBox { id, rect: r, scroll, tops, shown });
        self.y += view;
        self.rule(k.hair);
    }

    fn blocks(&mut self, blocks: Vec<Block>) {
        for b in blocks {
            match b {
                Block::Row { label, help, example, side, boxed, line } => {
                    let inset = if boxed { self.px(20) } else { 0 };
                    self.row(label, &help, &example, side, inset, line);
                }
                Block::Group { id, label, help, open } => self.group(id, label, &help, open),
                Block::Field(id) => {
                    self.y -= self.px(6);
                    let h = self.px(if id == "try" { 52 } else { 36 });
                    let r = RECT { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + h };
                    self.field(id, r, false);
                    self.y = r.bottom + self.px(20);
                    self.rule(self.app.look.hair);
                }
                Block::Entry(id, button, label) => {
                    let (h, w) = (self.px(36), self.button_width(label));
                    let right = self.x + self.w;
                    let r = RECT { left: self.x, top: self.y, right: right - w - self.px(8), bottom: self.y + h };
                    self.field(id, r, false);
                    self.button(push(button), label, label, false, true, right - w, self.y + h / 2);
                    self.y = r.bottom + self.px(8);
                }
                Block::List(id) => self.list(id),
                Block::Check(id, label, help) => self.check(id, label, help),
                Block::Card(title, help, side) => {
                    let inset = self.px(20);
                    self.row(&title, &help, "", side, inset, false);
                }
                Block::Machine { ok, title, detail, side, line } => self.machine(ok, &title, &detail, side, line),
                Block::Swap(two) => self.swap(two),
                Block::Pick(id, name, button) => self.pick(id, name, button),
                Block::Boxes(all) => self.boxes(all),
                Block::Pair(a, b) => self.pair([a, b]),
                Block::Buttons { all, main, right } => self.buttons(&all, main, right),
                Block::Mark(version) => self.mark(&version),
                Block::Heading(s) => self.heading(s),
                Block::Macro { title, button, cancel } => self.macro_fields(&title, button, cancel),
                Block::MacroFind => self.macro_find(),
                Block::Offer(s, id, label) => self.offer(&s, id, label),
                Block::Line(s) => {
                    let (f, k) = (self.app.fonts.label, self.app.look.ink);
                    self.y += self.say(&s, f, k, self.x, self.y, self.w) + self.px(10);
                }
                Block::Note(s) => self.small(&s, 8),
                Block::Gap(h) => self.y += self.px(h),
            }
        }
    }
}

pub fn push(id: Id) -> Act {
    Act { kind: Kind::Push, id, row: 0 }
}

/// Where a scroll bar's thumb sits in `r`.
pub fn thumb(r: RECT, all: i32, at: i32, seen: i32, least: i32) -> RECT {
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
    if paint {
        c.fill(whole, 0, k.paper);
    }
    let mut p = Pen { app, c, x: 0, y: 0, w: 0, paint };
    let (nav, thin) = (p.px(NAV), p.px(1).max(1));
    let toast_h = p.app.toast.clone().map_or(0, |t| {
        let buttons = if t.undo { p.button_width("Hoàn tác") + p.px(8) } else { 0 }
            + if t.stays { p.button_width("Đóng") + p.px(8) } else { 0 };
        let room = w - nav - p.px(if w < p.px(900) { 20 } else { 40 }) - p.px(32) - buttons;
        p.c.text(&t.text, p.app.fonts.body, 0, 0, 0, room, false)
    });
    // Taller for a message of more than one line.
    let bar = if toast_h > 0 { (toast_h + p.px(20)).max(p.px(56)) } else { 0 };
    let view = RECT { left: nav, top: 0, right: w, bottom: h - bar };
    p.app.view = view;
    p.c.set_clip(view);
    // Narrow windows give the margins to the text.
    let side = p.px(if w < p.px(900) { 20 } else { 40 });
    p.x = nav + side;
    p.w = (w - nav).min(p.px(860)) - 2 * side;
    p.y = p.px(28) - scroll;
    let title = sub.map_or(PAGES[page], sub_title);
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
    let blocks = pages::page(&p.app.state, page, sub);
    p.blocks(blocks);
    let height = p.y + scroll + p.px(48);
    p.app.height = height;
    let seen = view.bottom;
    if height > seen {
        let m = p.px(4);
        let t = thumb(
            RECT { left: w - m - p.px(8), top: m, right: w - m, bottom: seen - m },
            height,
            scroll,
            seen,
            p.px(32),
        );
        p.app.bars.insert(0, ScrollBar { of: Bar::Page, thumb: t, area: view, all: height, seen });
        if paint {
            p.c.fill(t, p.px(4), k.edge);
        }
    }
    p.c.set_clip(whole);
    if let Some(t) = p.app.toast.clone() {
        let (top, mid) = (h - bar, h - bar / 2);
        if paint {
            p.c.fill(RECT { left: nav, top, right: w, bottom: h }, 0, k.tint);
            p.c.fill(RECT { left: nav, top, right: w, bottom: top + thin }, 0, k.hair);
        }
        let (mut right, f) = (w - p.px(24), p.app.fonts.body);
        let mut buttons = vec![];
        if t.stays {
            buttons.push(("close-message", "Đóng"));
        }
        if t.undo {
            buttons.push(("undo", "Hoàn tác"));
        }
        let places: Vec<_> = buttons
            .into_iter()
            .map(|(id, s)| {
                right -= p.button_width(s);
                let x = right;
                right -= p.px(8);
                (id, s, x)
            })
            .collect();
        let left = nav + side;
        p.say(&t.text, f, k.ink, left, mid - toast_h / 2, right - p.px(8) - left);
        for (id, s, x) in places.into_iter().rev() {
            p.button(push(id), s, s, false, false, x, mid);
        }
    }
    if paint {
        p.c.fill(RECT { left: 0, top: 0, right: nav, bottom: h }, 0, k.pane);
        if p.app.hc {
            p.c.fill(RECT { left: nav - thin, top: 0, right: nav, bottom: h }, 0, k.edge);
        }
        p.c.text("Ngó Sen", p.app.fonts.wordmark, k.pane_ink, p.px(28), p.px(16), nav, true);
    }
    for (i, name) in PAGES.iter().enumerate() {
        let top = p.px(72 + 44 * i as i32);
        let r = RECT { left: p.px(16), top, right: nav - p.px(16), bottom: top + p.px(40) };
        let act = Act { kind: Kind::Page, id: "page", row: i as u32 };
        let on = i == page;
        if paint {
            if on {
                let c = p.px(6);
                p.c.fill(r, c, k.pane_on);
            }
            let color = if on {
                k.pane_on_ink
            } else if p.app.hover == Some(act) {
                k.pane_ink
            } else {
                k.pane_soft
            };
            let (left, mid) = (r.left + p.px(12), (r.top + r.bottom) / 2);
            p.c.line(PAGE_ICONS[i], p.app.fonts.icon, color, left, mid, nav);
            p.c.line(name, if on { p.app.fonts.label } else { p.app.fonts.body }, color, left + p.px(28), mid, nav);
        }
        p.hit(r, act, name, "");
    }
    let Some(id) = p.app.dialog else { return };
    if paint {
        p.c.shade(whole);
    }
    p.app.dialog_laying = true;
    p.app.hits.clear();
    p.app.bars.clear();
    let left_out = if id == "export" { p.app.state.left_out() } else { 0 };
    let Question { title, text, ok, second } = question(id, left_out);
    let text = &text;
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
    let s = second.map_or(0, |s| p.button_width(s) + gap);
    p.button(push("dialog-ok"), ok, ok, false, true, r.right - m - z - gap - s - a, mid);
    if let Some(label) = second {
        p.button(push("dialog-second"), label, label, false, false, r.right - m - z - s, mid);
    }
    p.button(push("dialog-cancel"), "Huỷ", "Huỷ", false, false, r.right - m - z, mid);
}
