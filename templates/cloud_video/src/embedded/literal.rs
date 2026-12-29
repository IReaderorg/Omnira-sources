// SPDX-License-Identifier: GPL-3.0-or-later
use super::{MAX_CONFIG, MAX_DEPTH, MAX_VALUES, bounded, invalid};
use omnira_source_sdk::capabilities::Failure;
use serde_json::{Map, Value};

type Result<T> = std::result::Result<T, Failure>;
const INVALID: Failure = Failure::InvalidResponse;

/// Accept a single object or array. In addition to JSON this supports bare
/// ASCII property names, single-quoted strings and trailing commas. No
/// references, expressions, functions, interpolation, or executable suffixes.
pub fn literal(input: &str) -> Result<Value> {
    bounded(input, MAX_CONFIG)?;
    let mut parser = Parser {
        rest: input.trim(),
        remaining: MAX_VALUES,
    };
    if !parser.rest.starts_with(['[', '{']) {
        return Err(INVALID);
    }
    let value = parser.value(0)?;
    if !parser.rest.trim().is_empty() {
        return Err(INVALID);
    }
    Ok(value)
}

/// Parse a single named assignment, optionally preceded by a declaration.
/// Call with an exact binding such as `window.player`. Never search arbitrary
/// JavaScript for a substring which may be inside a comment or string.
pub fn assignment(input: &str, name: &str) -> Result<Value> {
    bounded(input, MAX_CONFIG)?;
    bounded(name, 128)?;
    if !name.split('.').all(identifier) {
        return Err(INVALID);
    }
    let mut input = input.trim();
    for declaration in ["const", "let", "var"] {
        if let Some(rest) = input.strip_prefix(declaration)
            && rest.starts_with(char::is_whitespace)
        {
            input = rest.trim_start();
            if name.contains('.') {
                return Err(INVALID);
            }
            break;
        }
    }
    let rhs = input
        .strip_prefix(name)
        .ok_or(INVALID)?
        .trim_start()
        .strip_prefix('=')
        .ok_or(INVALID)?
        .trim();
    literal(rhs.strip_suffix(';').unwrap_or(rhs))
}

fn identifier(s: &str) -> bool {
    !s.is_empty()
        && !s.as_bytes()[0].is_ascii_digit()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'$'))
}

struct Parser<'a> {
    rest: &'a str,
    remaining: usize,
}

impl Parser<'_> {
    fn consume(&mut self, prefix: char) -> bool {
        self.rest = self.rest.trim_start();
        if let Some(rest) = self.rest.strip_prefix(prefix) {
            self.rest = rest;
            return true;
        }
        false
    }

    fn value(&mut self, depth: usize) -> Result<Value> {
        if self.remaining == 0 || depth > MAX_DEPTH {
            return Err(INVALID);
        }
        self.remaining -= 1;
        self.rest = self.rest.trim_start();
        match self.rest.as_bytes().first().copied() {
            Some(b'{') => self.object(depth),
            Some(b'[') => self.array(depth),
            Some(b'"' | b'\'') => self.string().map(Value::String),
            Some(b't' | b'f' | b'n' | b'-' | b'0'..=b'9') => {
                let end = self.rest.find([',', '}', ']']).unwrap_or(self.rest.len());
                let token = self.rest[..end].trim();
                if token.len() > 64 {
                    return Err(INVALID);
                }
                let value = serde_json::from_str(token).map_err(invalid)?;
                self.rest = &self.rest[end..];
                Ok(value)
            }
            _ => Err(INVALID),
        }
    }

    fn object(&mut self, depth: usize) -> Result<Value> {
        self.rest = &self.rest[1..];
        let mut map = Map::new();
        while !self.consume('}') {
            let name = if self.rest.starts_with(['"', '\'']) {
                self.string()?
            } else {
                let end = self
                    .rest
                    .find(|c: char| c == ':' || c.is_whitespace())
                    .ok_or(INVALID)?;
                let key = &self.rest[..end];
                if !identifier(key) {
                    return Err(INVALID);
                }
                self.rest = &self.rest[end..];
                key.to_owned()
            };
            if name.len() > 256
                || map.contains_key(&name)
                || matches!(name.as_str(), "__proto__" | "constructor" | "prototype")
                || !self.consume(':')
            {
                return Err(INVALID);
            }
            map.insert(name, self.value(depth + 1)?);
            if self.consume('}') {
                break;
            }
            if !self.consume(',') {
                return Err(INVALID);
            }
        }
        Ok(Value::Object(map))
    }

    fn array(&mut self, depth: usize) -> Result<Value> {
        self.rest = &self.rest[1..];
        let mut values = Vec::new();
        while !self.consume(']') {
            values.push(self.value(depth + 1)?);
            if self.consume(']') {
                break;
            }
            if !self.consume(',') {
                return Err(INVALID);
            }
        }
        Ok(Value::Array(values))
    }

    fn string(&mut self) -> Result<String> {
        let mut chars = self.rest.char_indices();
        let (_, quote) = chars.next().ok_or(INVALID)?;
        let mut json = String::from("\"");
        while let Some((i, c)) = chars.next() {
            match c {
                c if c == quote => {
                    self.rest = &self.rest[i + 1..];
                    json.push('"');
                    let s: String = serde_json::from_str(&json).map_err(invalid)?;
                    if s.contains('\0') {
                        return Err(INVALID);
                    }
                    return Ok(s);
                }
                '\\' => {
                    let (_, escaped) = chars.next().ok_or(INVALID)?;
                    if escaped != '\'' || quote != '\'' {
                        json.push('\\');
                    }
                    json.push(escaped);
                }
                '"' => json.push_str("\\\""),
                c if c.is_control() => return Err(INVALID),
                c => json.push(c),
            }
        }
        Err(INVALID)
    }
}
