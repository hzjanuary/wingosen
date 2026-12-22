//! JSON as backup files hold it. Read strictly: a file cut short, or a list without its commas, must
//! not pass for a shorter one, which would then replace the user's whole list.

pub enum Json {
    Null,
    Bool(bool),
    /// As written.
    Number(String),
    /// Half of a surrogate pair alone becomes a NUL, which no setting, key, text or word may hold.
    Text(String),
    List(Vec<Json>),
    Map(Vec<(String, Json)>),
}

const MAX_DEPTH: usize = 16;

impl Json {
    pub fn read(text: &str) -> Option<Json> {
        let mut r = Reader { rest: text };
        let value = r.value(0)?;
        r.next().is_none().then_some(value)
    }
    /// The last entry of that name, as most readers take it.
    pub fn get(&self, name: &str) -> Option<&Json> {
        match self {
            Json::Map(all) => all.iter().rev().find(|e| e.0 == name).map(|e| &e.1),
            _ => None,
        }
    }
    /// Text, or a number or true/false edited in by hand.
    pub fn scalar(&self) -> Option<&str> {
        match self {
            Json::Text(s) | Json::Number(s) => Some(s),
            Json::Bool(b) => Some(if *b { "1" } else { "0" }),
            _ => None,
        }
    }
    pub fn write(&self) -> String {
        let mut out = String::new();
        self.put(&mut out, 0);
        out
    }
    fn put(&self, out: &mut String, depth: usize) {
        let line = |out: &mut String, n: usize, depth: usize| {
            out.push_str(if n > 0 { ",\n" } else { "\n" });
            out.push_str(&"  ".repeat(depth));
        };
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Json::Number(n) => out.push_str(n),
            Json::Text(s) => quote(out, s),
            Json::List(all) => {
                out.push('[');
                for (n, value) in all.iter().enumerate() {
                    line(out, n, depth + 1);
                    value.put(out, depth + 1);
                }
                if !all.is_empty() {
                    line(out, 0, depth);
                }
                out.push(']');
            }
            Json::Map(all) => {
                out.push('{');
                for (n, (name, value)) in all.iter().enumerate() {
                    line(out, n, depth + 1);
                    quote(out, name);
                    out.push_str(": ");
                    value.put(out, depth + 1);
                }
                if !all.is_empty() {
                    line(out, 0, depth);
                }
                out.push('}');
            }
        }
    }
}

fn quote(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

struct Reader<'a> {
    rest: &'a str,
}

impl Reader<'_> {
    /// The next character that is not a space.
    fn next(&mut self) -> Option<char> {
        self.rest = self.rest.trim_start_matches([' ', '\t', '\r', '\n']);
        self.rest.chars().next()
    }
    fn take(&mut self, what: &str) -> bool {
        self.next();
        let after = self.rest.strip_prefix(what);
        self.rest = after.unwrap_or(self.rest);
        after.is_some()
    }
    fn value(&mut self, depth: usize) -> Option<Json> {
        match self.next()? {
            '{' | '[' if depth >= MAX_DEPTH => None,
            '{' => {
                self.take("{");
                self.items("}", |r| {
                    let name = if r.next()? == '"' { r.text()? } else { return None };
                    if r.take(":") { Some((name, r.value(depth + 1)?)) } else { None }
                })
                .map(Json::Map)
            }
            '[' => {
                self.take("[");
                self.items("]", |r| r.value(depth + 1)).map(Json::List)
            }
            '"' => self.text().map(Json::Text),
            't' => self.take("true").then_some(Json::Bool(true)),
            'f' => self.take("false").then_some(Json::Bool(false)),
            'n' => self.take("null").then_some(Json::Null),
            _ => self.number(),
        }
    }
    fn items<T>(&mut self, end: &str, one: impl Fn(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        let mut all = vec![];
        if self.take(end) {
            return Some(all);
        }
        loop {
            all.push(one(self)?);
            if !self.take(",") {
                return self.take(end).then_some(all);
            }
        }
    }
    fn hex(&mut self) -> Option<u16> {
        let four = self.rest.get(..4).filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()))?;
        self.rest = &self.rest[4..];
        u16::from_str_radix(four, 16).ok()
    }
    fn text(&mut self) -> Option<String> {
        self.rest = self.rest.strip_prefix('"')?;
        let mut out = String::new();
        loop {
            let plain = self.rest.find(|c| c == '"' || c == '\\' || c < ' ')?;
            out.push_str(&self.rest[..plain]);
            let stop = self.rest[plain..].chars().next()?;
            self.rest = &self.rest[plain + 1..];
            match stop {
                '"' => return Some(out),
                '\\' => {}
                _ => return None,
            }
            let c = self.rest.chars().next().filter(char::is_ascii)?;
            self.rest = &self.rest[1..];
            out.push(match c {
                '"' | '\\' | '/' => c,
                'b' => '\u{8}',
                'f' => '\u{c}',
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                'u' => {
                    let first = self.hex()?;
                    let mut units = vec![first];
                    // The other half is taken only when it makes a character.
                    if (0xD800..0xDC00).contains(&first) && self.rest.starts_with("\\u") {
                        let here = self.rest;
                        self.rest = &here[2..];
                        units.push(self.hex()?);
                        if !(0xDC00..0xE000).contains(&units[1]) {
                            units.pop();
                            self.rest = here;
                        }
                    }
                    char::decode_utf16(units).next()?.unwrap_or('\0')
                }
                _ => return None,
            });
        }
    }
    fn digits(&mut self) -> bool {
        let after = self.rest.trim_start_matches(|c: char| c.is_ascii_digit());
        let any = after.len() < self.rest.len();
        self.rest = after;
        any
    }
    fn sign(&mut self, of: &[char]) {
        self.rest = self.rest.strip_prefix(of).unwrap_or(self.rest);
    }
    fn number(&mut self) -> Option<Json> {
        let from = self.rest;
        self.sign(&['-']);
        if let Some(after) = self.rest.strip_prefix('0') {
            self.rest = after;
        } else if !self.digits() {
            return None;
        }
        if let Some(after) = self.rest.strip_prefix('.') {
            self.rest = after;
            if !self.digits() {
                return None;
            }
        }
        if let Some(after) = self.rest.strip_prefix(['e', 'E']) {
            self.rest = after;
            self.sign(&['+', '-']);
            if !self.digits() {
                return None;
            }
        }
        Some(Json::Number(from[..from.len() - self.rest.len()].into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_whole_json_is_read() {
        for bad in [
            "",
            "x",
            "[1 2]",
            "[1,]",
            "[,1]",
            "{\"a\" 1}",
            "{a:1}",
            "{\"a\":1,}",
            "[] x",
            "[01]",
            "[1.]",
            "[1e]",
            "[tru]",
            "[\"\\x\"]",
            "[\"\\u12g4\"]",
            "[\"\\u12\"]",
            "[\"a\nb\"]",
            "[\"a]",
            "[",
            "{\"a\":",
            "[-]",
            "\"\\é\"",
        ] {
            assert!(Json::read(bad).is_none(), "{bad}");
        }
        assert!(Json::read(&"[".repeat(100_000)).is_none());
        assert!(Json::read(&format!("{}{}", "[".repeat(16), "]".repeat(16))).is_some());
        assert!(Json::read(&format!("{}{}", "[".repeat(17), "]".repeat(17))).is_none());
        let every = " [-0.5e+3, 0, true, false, null, \"\\\"\\\\\\/\\b\\f\\n\\r\\t\\u00e0\", {}, [ ]] ";
        let Some(Json::List(all)) = Json::read(every) else { panic!() };
        assert_eq!((all.len(), all[0].scalar(), all[5].scalar()), (8, Some("-0.5e+3"), Some("\"\\/\u{8}\u{c}\n\r\tà")));
    }

    #[test]
    fn half_a_pair_is_told_apart() {
        let text = |s: &str| Json::read(s).unwrap().scalar().unwrap().to_string();
        assert_eq!(text("\"\\ud83d\\ude00\""), "😀");
        assert_eq!(text("\"\\udc00\""), "\0");
        assert_eq!(text("\"x\\ud83d\""), "x\0");
        assert_eq!(text("\"\\ud83d\\u0061\""), "\0a");
    }

    #[test]
    fn what_is_written_reads_back() {
        let all = Json::Map(vec![
            ("a".into(), Json::Text("\"/\\\" 😀\n\t\u{1}".into())),
            ("b".into(), Json::List(vec![Json::Null, Json::Bool(true), Json::Number("1".into()), Json::List(vec![])])),
            ("a".into(), Json::Text("last".into())),
        ]);
        let text = all.write();
        assert_eq!(Json::read(&text).unwrap().write(), text);
        assert_eq!(all.get("a").and_then(Json::scalar), Some("last"));
        assert!(text.starts_with("{\n  \"a\": \"\\\"/"));
    }
}
