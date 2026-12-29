//! Read the literal object and scalar dictionary in Nuxt 2 hydration data.
//! No JavaScript runtime. Expressions and mutations are unsupported.
use crate::reader::{BAD, LIMIT, Node, ResultOf, UNSUPPORTED, Value};
use std::collections::BTreeMap;

struct Parser<'a> {
    text: &'a str,
    dictionary: BTreeMap<String, Value>,
    remaining: usize,
    strings: usize,
}

impl<'a> Parser<'a> {
    fn eat(&mut self, token: &str) -> bool {
        self.text = self.text.trim_start();
        if let Some(tail) = self.text.strip_prefix(token) {
            self.text = tail;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, token: &str) -> ResultOf<()> {
        if self.eat(token) {
            Ok(())
        } else {
            Err(UNSUPPORTED.into())
        }
    }

    fn word(&mut self) -> ResultOf<&'a str> {
        self.text = self.text.trim_start();
        let n = self
            .text
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || b"$_".contains(b))
            .count();
        if n == 0 || n > 256 {
            return Err(UNSUPPORTED.into());
        }
        let (word, rest) = self.text.split_at(n);
        self.text = rest;
        Ok(word)
    }

    fn string(&mut self) -> ResultOf<String> {
        let mut stream = serde_json::Deserializer::from_str(self.text).into_iter::<String>();
        let value = stream.next().ok_or(BAD)?.map_err(|_| BAD)?;
        self.text = &self.text[stream.byte_offset()..];
        self.strings = self.strings.checked_sub(value.len()).ok_or(LIMIT)?;
        Ok(value)
    }

    fn value(&mut self, depth: usize) -> ResultOf<Value> {
        if depth > 40 {
            return Err(LIMIT.into());
        }
        self.remaining = self.remaining.checked_sub(1).ok_or(LIMIT)?;
        if self.eat("{") {
            let mut map = serde_json::Map::new();
            while !self.eat("}") {
                let key = if self.text.starts_with('"') {
                    self.string()?
                } else {
                    self.word()?.to_owned()
                };
                self.expect(":")?;
                if map.insert(key, self.value(depth + 1)?).is_some() {
                    return Err(BAD.into());
                }
                if !self.eat(",") {
                    self.expect("}")?;
                    break;
                }
            }
            return Ok(Value::Object(map));
        }
        if self.eat("[") {
            let mut items = vec![];
            while !self.eat("]") {
                items.push(self.value(depth + 1)?);
                if !self.eat(",") {
                    self.expect("]")?;
                    break;
                }
            }
            return Ok(Value::Array(items));
        }
        if self.text.starts_with('"') {
            return self.string().map(Value::String);
        }
        if self
            .text
            .starts_with(|c: char| c.is_ascii_digit() || c == '-')
        {
            let n = self
                .text
                .bytes()
                .take_while(|b| b"0123456789-.eE+".contains(b))
                .count();
            let (value, tail) = self.text.split_at(n);
            self.text = tail;
            return serde_json::from_str(value).map_err(|_| BAD.into());
        }
        match self.word()? {
            "null" | "undefined" => Ok(Value::Null),
            "true" => Ok(Value::Bool(true)),
            "false" => Ok(Value::Bool(false)),
            "void" => {
                self.expect("0")?;
                Ok(Value::Null)
            }
            name => {
                let value = self.dictionary.get(name).ok_or(UNSUPPORTED)?;
                if let Some(s) = value.as_str() {
                    self.strings = self.strings.checked_sub(s.len()).ok_or(LIMIT)?;
                }
                Ok(value.clone())
            }
        }
    }

    fn payload(&mut self) -> ResultOf<Value> {
        if self.text.trim_start().starts_with('{') {
            return self.value(0);
        }
        let wrapped = self.eat("(");
        self.expect("function")?;
        self.expect("(")?;
        let mut names = vec![];
        while !self.eat(")") {
            if names.len() >= 1024 {
                return Err(LIMIT.into());
            }
            names.push(self.word()?);
            if !self.eat(",") {
                self.expect(")")?;
                break;
            }
        }
        self.expect("{")?;
        self.expect("return")?;
        // Locate the close of the function body, skipping quoted delimiters.
        let mut depth = 1usize;
        let mut quoted = false;
        let mut escaped = false;
        let end = self
            .text
            .char_indices()
            .find_map(|(i, c)| {
                if escaped {
                    escaped = false;
                } else if quoted && c == '\\' {
                    escaped = true;
                } else if c == '"' {
                    quoted = !quoted;
                } else if !quoted && c == '{' {
                    depth += 1;
                } else if !quoted && c == '}' {
                    depth -= 1;
                }
                (depth == 0).then_some(i)
            })
            .ok_or(BAD)?;
        let (body, rest) = self.text.split_at(end);
        self.text = &rest[1..];
        let outside = wrapped && self.eat(")");
        self.expect("(")?;
        for (i, name) in names.into_iter().enumerate() {
            if i > 0 {
                self.expect(",")?;
            }
            let scalar = self.value(0)?;
            if scalar.is_array()
                || scalar.is_object()
                || self.dictionary.insert(name.to_string(), scalar).is_some()
            {
                return Err(UNSUPPORTED.into());
            }
        }
        self.expect(")")?;
        if wrapped && !outside {
            self.expect(")")?;
        }
        self.text = body;
        let result = self.value(0)?;
        if !self.text.trim().trim_end_matches(';').trim().is_empty() {
            return Err(UNSUPPORTED.into());
        }
        Ok(result)
    }
}

pub(crate) fn first(doc: &Node) -> ResultOf<Value> {
    for script in doc.select("script")? {
        let html = script.outer_html();
        let Some((_, rest)) = html.split_once("__NUXT__") else {
            continue;
        };
        let Some(text) = rest.trim_start().strip_prefix('=') else {
            continue;
        };
        let mut parser = Parser {
            text,
            dictionary: BTreeMap::new(),
            remaining: 65_536,
            strings: 2_097_152,
        };
        let mut state = parser.payload()?;
        let row = state
            .get_mut("data")
            .and_then(|data| data.get_mut(0))
            .ok_or(BAD)?;
        return Ok(row.take());
    }
    Err(BAD.into())
}
