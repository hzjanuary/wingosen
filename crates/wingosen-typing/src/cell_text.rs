//! Where the caret is in a cell being edited, told from its text alone:
//! Excel gives the text right, but the caret only while a composition is open.

/// Where a key takes the caret, unless it changes the text.
#[derive(Clone, Copy)]
pub enum CaretMove {
    Left,
    Right,
    Home,
    End,
    Unknown,
}

/// The text of the cell at the last key, and the caret as far as known.
#[derive(Default)]
pub struct CellText {
    last: Option<Vec<char>>,
    caret: Option<usize>,
    /// A click since then may have moved the caret, maybe after a change
    /// not seen yet.
    clicked: bool,
}

impl CellText {
    /// A key opens the cell: typing, or F2, starts at the end of the text.
    pub fn opened(&mut self) {
        *self = Self::default();
    }

    /// A key that types nothing, pressed with `text` in the cell.
    pub fn moved(&mut self, text: &str, to: CaretMove) {
        self.formula_takes_key(text);
        let len = self.last.as_ref().map_or(0, Vec::len);
        self.caret = match to {
            CaretMove::Left => self.caret.map(|at| at.saturating_sub(1)),
            CaretMove::Right => self.caret.map(|at| (at + 1).min(len)),
            CaretMove::Home => Some(0),
            CaretMove::End => Some(len),
            CaretMove::Unknown => None,
        };
    }

    pub fn clicked(&mut self) {
        self.clicked = true;
    }

    /// Whether a key typed now, with `text` in the cell, is part of a formula:
    /// its names and cells (`=aa1`) go in as typed, text in double quotes is
    /// written as elsewhere. With the caret unknown, a formula that has
    /// quotes counts as text.
    pub fn formula_takes_key(&mut self, text: &str) -> bool {
        let now: Vec<char> = text.chars().collect();
        let clicked = std::mem::take(&mut self.clicked);
        self.caret = match &self.last {
            _ if clicked => None,
            None => Some(now.len()),
            Some(last) if *last == now => self.caret,
            Some(last) => Some(typed_at(self.caret, last, &now).unwrap_or_else(|| end_of_change(last, &now))),
        };
        let quoted = |part: &[char]| part.iter().filter(|c| **c == '"').count();
        let takes = now.first() == Some(&'=')
            && match self.caret {
                Some(at) => at > 0 && quoted(&now[..at]).is_multiple_of(2),
                None => quoted(&now) == 0,
            };
        self.last = Some(now);
        takes
    }
}

/// The caret after text typed at `at`: tells which of two quotes side by
/// side is the new one.
fn typed_at(at: Option<usize>, last: &[char], now: &[char]) -> Option<usize> {
    let at = at.filter(|at| *at <= last.len())?;
    let end = at + now.len().checked_sub(last.len())?;
    (now[..at] == last[..at] && now[end..] == last[at..]).then_some(end)
}

/// Where in `now` the part that differs from `last` ends: the caret, right
/// after typing, deleting, or a key that put text in.
fn end_of_change(last: &[char], now: &[char]) -> usize {
    let start = last.iter().zip(now).take_while(|(a, b)| a == b).count();
    let kept = last[start..].iter().rev().zip(now[start..].iter().rev()).take_while(|(a, b)| a == b).count();
    now.len() - kept
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Types `keys` one by one at the end of the cell: which of them a
    /// formula takes, as `x`, or text, as `.`.
    fn typed(cell: &mut CellText, text: &mut String, keys: &str) -> String {
        keys.chars()
            .map(|c| {
                let takes = cell.formula_takes_key(text);
                text.push(c);
                if takes { 'x' } else { '.' }
            })
            .collect()
    }

    #[test]
    fn text_in_quotes_is_not_the_formula() {
        let (mut cell, mut text) = (CellText::default(), String::new());
        assert_eq!(typed(&mut cell, &mut text, "=aa1&\"a \"\"b\"&dd"), ".xxxxx...x..xxx");
        let (mut cell, mut text) = (CellText::default(), String::new());
        assert_eq!(typed(&mut cell, &mut text, "a = b"), ".....");
        let (mut cell, mut text) = (CellText::default(), String::new());
        assert_eq!(typed(&mut cell, &mut text, "- b"), "...");
    }

    #[test]
    fn the_caret_follows_changes_in_the_middle() {
        let mut cell = CellText::default();
        assert!(cell.formula_takes_key("=A1&\"b\""));
        cell.moved("=A1&\"b\"", CaretMove::Unknown);
        // Unknown until something is typed there.
        assert!(!cell.formula_takes_key("=A1&\"b\""));
        assert!(!cell.formula_takes_key("=A1&\"xb\""));
        cell.moved("=A1&\"xb\"", CaretMove::Unknown);
        assert!(cell.formula_takes_key("=A1+&\"xb\""));
        assert!(cell.formula_takes_key("=A1&\"xb\""));
        // A formula without quotes needs no caret.
        cell.opened();
        cell.clicked();
        assert!(cell.formula_takes_key("=A1+B2"));
        cell.clicked();
        assert!(cell.formula_takes_key("=A1+C3"));
    }

    #[test]
    fn a_click_hides_the_caret_until_the_next_change() {
        let mut cell = CellText::default();
        assert!(cell.formula_takes_key("=\"a\"&AA"));
        // The last `1` was typed, then the click went into the string.
        cell.clicked();
        assert!(!cell.formula_takes_key("=\"a\"&AA1"));
        assert!(!cell.formula_takes_key("=\"ab\"&AA1"));
        // An arrow key shows the change before it moves the caret.
        let mut cell = CellText::default();
        assert!(cell.formula_takes_key("=\"a\"&AA"));
        cell.moved("=\"a\"&AA1", CaretMove::Unknown);
        assert!(!cell.formula_takes_key("=\"a\"&AA1"));
    }

    #[test]
    fn quotes_typed_beside_a_quote() {
        let mut cell = CellText::default();
        assert!(cell.formula_takes_key("=\"a\""));
        cell.moved("=\"a\"", CaretMove::Left);
        assert!(!cell.formula_takes_key("=\"a\""));
        assert!(!cell.formula_takes_key("=\"ab\""));
        assert!(cell.formula_takes_key("=\"ab\"\""));
        assert!(!cell.formula_takes_key("=\"ab\"\"\""));
    }

    #[test]
    fn arrows_home_and_end_move_the_caret() {
        let text = "=C2&\"xy\"";
        let mut cell = CellText::default();
        cell.moved(text, CaretMove::Left);
        assert!(!cell.formula_takes_key(text));
        cell.moved(text, CaretMove::Right);
        assert!(cell.formula_takes_key(text));
        for _ in 0..4 {
            cell.moved(text, CaretMove::Left);
        }
        assert!(cell.formula_takes_key(text));
        cell.clicked();
        cell.moved(text, CaretMove::End);
        assert!(cell.formula_takes_key(text));
        // Before the `=` the cell is a formula no more.
        cell.moved(text, CaretMove::Home);
        assert!(!cell.formula_takes_key(text));
    }
}
