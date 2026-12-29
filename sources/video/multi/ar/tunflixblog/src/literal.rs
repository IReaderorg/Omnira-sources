// SPDX-License-Identifier: Apache-2.0
//! Read the two public object shapes in the post and player.
//! Only text, integer episode IDs and flat lists of text are data.
use serde_json::{Map, Value};

pub(super) struct Literal<'a>(pub(super) &'a str);

impl Literal<'_> {
    pub fn take(&mut self, value: &str) -> bool {
        if let Some(next) = self.0.trim_start().strip_prefix(value) {
            self.0 = next;
            true
        } else {
            false
        }
    }

    fn text(&mut self) -> Option<String> {
        let s = self.0.trim_start();
        let mark = s.chars().next().filter(|m| matches!(m, '\'' | '"'))?;
        let mut escaped = false;
        let mut value = String::new();
        for (i, c) in s.char_indices().skip(1) {
            if i > 4096 || c.is_control() {
                return None;
            }
            if escaped {
                if mark == '\'' && !matches!(c, '\\' | '/' | '\'' | '"') {
                    return None;
                }
                escaped = false;
            } else if c == mark {
                self.0 = &s[i + 1..];
                if mark == '"' && s[..=i].contains('\\') {
                    let decoded = serde_json::from_str::<String>(&s[..=i]).ok()?;
                    return (!decoded.chars().any(char::is_control)).then_some(decoded);
                }
                return Some(value);
            } else if c == '\\' {
                escaped = true;
                continue;
            }
            value.push(c);
        }
        None
    }

    fn list(&mut self) -> Option<Value> {
        if !self.take("[") { return None; }
        let mut entries = Vec::new();
        while !self.take("]") {
            if entries.len() == 64 { return None; }
            entries.push(Value::String(self.text()?));
            if self.take("]") { break; }
            if !self.take(",") { return None; }
        }
        Some(Value::Array(entries))
    }

    pub fn object(&mut self, series: bool) -> Option<Map<String, Value>> {
        if !self.take("{") { return None; }
        let mut fields = Map::new();
        while !self.take("}") {
            let s = self.0.trim_start();
            let key = if s.starts_with(['\'', '"']) {
                self.text()?
            } else {
                let n = s.bytes().take_while(u8::is_ascii_alphabetic).count();
                if !(1..=8).contains(&n) { return None; }
                self.0 = &s[n..];
                s[..n].into()
            };
            if !self.take(":") || fields.contains_key(&key) { return None; }
            let value = match key.as_str() {
                "title" => Value::String(self.text()?),
                "links" | "names" if series => self.list()?,
                "baseURL" if !series => Value::String(self.text()?),
                "id" if !series => {
                    let s = self.0.trim_start();
                    let n = s.bytes().take_while(u8::is_ascii_digit).count();
                    if !(1..=6).contains(&n) || s.starts_with('0') { return None; }
                    self.0 = &s[n..];
                    Value::from(s[..n].parse::<u32>().ok()?)
                }
                _ => return None,
            };
            fields.insert(key, value);
            if self.take("}") { break; }
            if !self.take(",") { return None; }
        }
        Some(fields)
    }
}

pub(super) fn episodes(text: &str) -> Option<Vec<(u32, String, String)>> {
    if text.len() > 256 * 1024 { return None; }
    let text = text.trim();
    let mut data = Literal(text);
    if !text.starts_with(['[', '{']) {
        let (left, right) = text.split_once('=')?;
        let mut words = left.split_whitespace();
        if !matches!(words.next()?, "const" | "let" | "var") { return None; }
        let name = words.next()?;
        if words.next().is_some() || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
            return None;
        }
        data = Literal(right);
    }
    let list = data.take("[");
    let mut entries = Vec::new();
    loop {
        if list && data.take("]") { break; }
        if entries.len() >= 512 { return None; }
        let mut row = data.object(false)?;
        let id = u32::try_from(row.remove("id")?.as_u64()?).ok()?;
        let Value::String(title) = row.remove("title")? else { return None };
        let Value::String(file) = row.remove("baseURL")? else { return None };
        entries.push((id, title, file));
        if !list || data.take("]") { break; }
        if !data.take(",") { return None; }
    }
    data.0.trim().is_empty().then_some(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_literal_public_fields_are_data() {
        let object = Literal("{id:4, title:'Episode 4', baseURL:\"https://media.example.org/a.mp4\"}")
            .object(false).unwrap();
        assert_eq!(object["id"], 4);
        for text in [
            "{id:4, id:5}", "{baseURL:compute()}", "{id:2, title:'A'+private}",
            "{baseURL:'film', premium:1}", "{id:02}", "{links:['episode']}",
        ] {
            assert!(Literal(text).object(false).is_none());
        }
    }
}
