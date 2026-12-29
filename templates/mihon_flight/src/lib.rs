//! Bounded public JSON model reader adapted from Keiyoushi core/src/main/kotlin/
//! keiyoushi/utils/NextJs.kt, revision 79b9d048914d, Apache-2.0.
//! No script execution, bytecode, network requests or binary media.
use mihon_illustrated::{INVALID, LIMIT, ResultOf};
use omnira_source_sdk::host::html::Node;
use serde_json::Value;
use std::collections::BTreeMap;

pub struct Models {
    rows: BTreeMap<String, Value>,
}
impl Models {
    pub fn document(doc: &Node) -> ResultOf<Self> {
        let mut data = String::new();
        for node in doc.select("script")? {
            let html = node.outer_html();
            let Some((_, script)) = html.split_once('>') else {
                continue;
            };
            let Some(script) = script.strip_suffix("</script>") else {
                continue;
            };
            let Some((_, body)) = script.trim().split_once("self.__next_f.push(") else {
                continue;
            };
            let Some(payload) = body
                .trim()
                .trim_end_matches(';')
                .trim_end()
                .strip_suffix(')')
            else {
                continue;
            };
            let message: Value = serde_json::from_str(payload).map_err(|_| INVALID)?;
            if message[0].as_u64() != Some(1) {
                continue;
            }
            let text = message[1].as_str().ok_or(INVALID)?;
            if data.len() + text.len() > 2 * 1024 * 1024 {
                return Err(LIMIT.into());
            }
            data.push_str(text);
        }
        Self::rows(&data)
    }

    pub fn rows(mut input: &str) -> ResultOf<Self> {
        let mut rows = BTreeMap::new();
        if input.len() > 2 * 1024 * 1024 {
            return Err(LIMIT.into());
        }
        while !input.is_empty() {
            input = input.trim_start_matches(['\r', '\n']);
            if input.is_empty() {
                break;
            }
            let (id, body) = input.split_once(':').ok_or(INVALID)?;
            if id.len() > 12 || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
                return Err(INVALID.into());
            }
            if rows.len() >= 4096 {
                return Err(LIMIT.into());
            }
            let value = if let Some(text) = body.strip_prefix('T') {
                let (size, rest) = text.split_once(',').ok_or(INVALID)?;
                let bytes = usize::from_str_radix(size, 16).map_err(|_| INVALID)?;
                let value = rest.get(..bytes).ok_or(INVALID)?;
                input = &rest[bytes..];
                Value::String(value.into())
            } else {
                let (line, rest) = body.split_once('\n').unwrap_or((body, ""));
                input = rest;
                if !line.starts_with(['[', '{', '"']) {
                    continue;
                }
                serde_json::from_str(line).map_err(|_| INVALID)?
            };
            if rows.insert(id.to_string(), value).is_some() {
                return Err(INVALID.into());
            }
        }
        Ok(Self { rows })
    }

    pub fn select(&self, predicate: impl Fn(&Value) -> bool) -> ResultOf<Value> {
        let mut stack: Vec<_> = self.rows.values().rev().collect();
        let mut nodes = 0;
        while let Some(value) = stack.pop() {
            nodes += 1;
            if nodes > 120_000 {
                return Err(LIMIT.into());
            }
            if predicate(value) {
                let mut budget = 4 * 1024 * 1024;
                return self.resolve(value, 0, &mut budget);
            }
            match value {
                Value::Object(obj) => stack.extend(obj.values().rev()),
                Value::Array(arr) => stack.extend(arr.iter().rev()),
                _ => {}
            }
        }
        Err(INVALID.into())
    }

    fn resolve(&self, value: &Value, depth: usize, budget: &mut usize) -> ResultOf<Value> {
        if depth > 40 {
            return Err(LIMIT.into());
        }
        *budget = budget.checked_sub(64).ok_or(LIMIT)?;
        match value {
            Value::Array(items) => items
                .iter()
                .map(|v| self.resolve(v, depth + 1, budget))
                .collect::<ResultOf<Vec<_>>>()
                .map(Value::Array),
            Value::Object(fields) => {
                let mut result = serde_json::Map::new();
                for (k, v) in fields {
                    *budget = budget.checked_sub(k.len()).ok_or(LIMIT)?;
                    result.insert(k.clone(), self.resolve(v, depth + 1, budget)?);
                }
                Ok(Value::Object(result))
            }
            Value::String(s) => {
                *budget = budget.checked_sub(s.len()).ok_or(LIMIT)?;
                if s == "$undefined" {
                    return Ok(Value::Null);
                }
                if s.starts_with("$$") {
                    return Ok(Value::String(s[1..].to_string()));
                }
                if s.starts_with("$D") || s.starts_with("$n") {
                    return Ok(Value::String(s[2..].to_string()));
                }
                if let Some(raw) = s.strip_prefix('$') {
                    let mut fields = raw.strip_prefix(['L', '@', 'W']).unwrap_or(raw).split(':');
                    let id = fields.next().ok_or(INVALID)?;
                    if !id.is_empty()
                        && id.bytes().all(|v| v.is_ascii_hexdigit())
                        && let Some(mut row) = self.rows.get(id)
                    {
                        for key in fields {
                            row = if row.is_array() {
                                row.get(key.parse::<usize>().map_err(|_| INVALID)?)
                            } else {
                                row.get(key)
                            }
                            .ok_or(INVALID)?;
                        }
                        return self.resolve(row, depth + 1, budget);
                    }
                }
                Ok(value.clone())
            }
            _ => Ok(value.clone()),
        }
    }
}
