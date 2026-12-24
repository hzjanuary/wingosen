//! Where the caret is in a cell being edited, told from its text alone:
//! Excel gives the text right, but the caret only while a composition is open.

/// The text of the cell at the last key, and the caret as far as known.
#[derive(Default)]
pub struct CellText {
    last: Option<Vec<char>>,
    caret: Option<usize>,
    /// A key or click since then may have moved the caret.
    moved: bool,
}

impl CellText {
    /// A key opens the cell: typing, or F2, starts at the end of the text.
    pub fn opened(&mut self) {
        *self = Self::default();
    }

    pub fn moved(&mut self) {
        self.moved = true;
    }

    /// Whether a key typed now, with `text` in the cell, is part of a formula:
    /// its names and cells (`=aa1`) go in as typed, text in double quotes is
    /// written as elsewhere. With the caret unknown, a formula that has
    /// quotes counts as text.
    pub fn formula_takes_key(&mut self, text: &str) -> bool {
        let now: Vec<char> = text.chars().collect();
        let moved = std::mem::take(&mut self.moved);
        self.caret = match &self.last {
            None if moved => None,
            None => Some(now.len()),
            Some(last) if *last == now => self.caret.filter(|_| !moved),
            Some(last) => Some(end_of_change(last, &now)),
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

/// Where in `now` the part that differs from `last` ends: the caret, right
/// after typing, deleting, or a click that put a cell's name in.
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
        cell.moved();
        // Unknown until something is typed there.
        assert!(!cell.formula_takes_key("=A1&\"b\""));
        assert!(!cell.formula_takes_key("=A1&\"xb\""));
        cell.moved();
        assert!(cell.formula_takes_key("=A1+&\"xb\""));
        assert!(cell.formula_takes_key("=A1&\"xb\""));
        // A formula without quotes needs no caret.
        cell.opened();
        cell.moved();
        assert!(cell.formula_takes_key("=A1+B2"));
        // A clicked cell puts its name in.
        cell.moved();
        assert!(cell.formula_takes_key("=A1+C3"));
    }
}
