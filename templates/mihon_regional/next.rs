//! Public Next.js inline props, adapted from Keiyoushi core NextJs (Apache-2.0).
//! Only plain JSON rows are eligible. No evaluation or remote references.
use crate::reader::*;

fn find(v: &Value, predicate: impl Fn(&Value) -> bool + Copy) -> Option<&Value> {
    if predicate(v) { return Some(v); }
    match v {
        Value::Object(map) => map.values().find_map(|item| find(item, predicate)),
        Value::Array(arr) => arr.iter().find_map(|item| find(item, predicate)),
        _ => None,
    }
}

pub fn props(doc: &Node, predicate: impl Fn(&Value) -> bool + Copy) -> ResultOf<Value> {
    let mut rows = String::new();
    for script in doc.select("script")? {
        let raw = script.outer_html();
        let Some((_, rest)) = raw.split_once('>') else { continue };
        let Some((body, _)) = rest.rsplit_once("</script>") else { continue };
        if script.attr("id").as_deref() == Some("__NEXT_DATA__") {
            let data: Value = serde_json::from_str(body).map_err(|_| BAD)?;
            if let Some(obj) = find(&data, predicate) {
                return Ok(obj.clone());
            }
        }
        if let Some(input) = body.trim().strip_prefix("self.__next_f.push(")
            && let Some(input) = input.trim_end_matches(';').strip_suffix(')')
            && let Ok(chunk) = serde_json::from_str::<Value>(input)
            && chunk[0] == 1
            && let Some(text) = chunk[1].as_str()
        {
            rows.push_str(text);
        }
    }
    flight(&rows, predicate)
}

pub fn flight(rows: &str, predicate: impl Fn(&Value) -> bool + Copy) -> ResultOf<Value> {
    for row in rows.lines() {
        if let Some((id, json)) = row.split_once(':')
            && id.bytes().all(|c| c.is_ascii_hexdigit())
            && let Ok(data) = serde_json::from_str::<Value>(json)
            && let Some(obj) = find(&data, predicate)
        {
            return Ok(obj.clone());
        }
    }
    Err(BAD.into())
}

/// A single public RSC response. Resolve only data in this response, never
/// component code, network addresses, module imports or server functions.
/// Based on Keiyoushi core NextJs outlined models and ByteText (Apache-2.0).
pub struct Models<'a> {
    rows: Vec<Value>,
    ids: std::collections::BTreeMap<&'a str, usize>,
    text: std::collections::BTreeMap<&'a str, &'a str>,
}

impl<'a> Models<'a> {
    pub fn parse(mut input: &'a str) -> ResultOf<Self> {
        let mut rows = vec![];
        let mut ids = std::collections::BTreeMap::new();
        let mut text = std::collections::BTreeMap::new();
        if input.len() > 2 * 1024 * 1024 { return Err(LIMIT.into()); }
        while !input.is_empty() {
            let (line, rest) = input.split_once('\n').unwrap_or((input, ""));
            let Some((id, body)) = line.split_once(':') else {
                input = rest;
                continue;
            };
            if !(1..=12).contains(&id.len()) || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(BAD.into());
            }
            if rows.len() + text.len() >= 4096 { return Err(LIMIT.into()); }
            if let Some(header) = body.strip_prefix('T') {
                let (hex, _) = header.split_once(',').ok_or(BAD)?;
                if !(1..=8).contains(&hex.len()) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return Err(BAD.into());
                }
                let length = usize::from_str_radix(hex, 16).map_err(|_| BAD)?;
                let bytes = input.get(id.len() + hex.len() + 3..).ok_or(BAD)?;
                let (chunk, tail) = bytes.split_at_checked(length).ok_or(BAD)?;
                if ids.contains_key(id) || text.insert(id, chunk).is_some() { return Err(BAD.into()); }
                input = tail;
                continue;
            }
            input = rest;
            if let Ok(row) = serde_json::from_str::<Value>(body) {
                // A duplicate identifier cannot be a reference target.
                ids.entry(id).and_modify(|slot| *slot = usize::MAX).or_insert(rows.len());
                if text.contains_key(id) { return Err(BAD.into()); }
                rows.push(row);
            }
        }
        if rows.is_empty() { return Err(BAD.into()); }
        Ok(Self { rows, ids, text })
    }

    pub fn select(&self, predicate: impl Fn(&Value) -> bool + Copy) -> ResultOf<Option<Value>> {
        let Some(value) = self.rows.iter().find_map(|row| find(row, predicate)) else {
            return Ok(None);
        };
        let mut budget = 2 * 1024 * 1024;
        self.expand(value, 0, &mut budget).map(Some)
    }

    fn expand(&self, value: &Value, depth: u8, budget: &mut usize) -> ResultOf<Value> {
        if depth > 32 { return Err(LIMIT.into()); }
        *budget = budget.checked_sub(32).ok_or(LIMIT)?;
        match value {
            Value::Array(values) => {
                let mut items = Vec::new();
                for child in values {
                    items.push(self.expand(child, depth + 1, budget)?);
                }
                Ok(Value::Array(items))
            }
            Value::Object(fields) => {
                let mut map = serde_json::Map::new();
                for (key, child) in fields {
                    *budget = budget.checked_sub(key.len()).ok_or(LIMIT)?;
                    map.insert(key.clone(), self.expand(child, depth + 1, budget)?);
                }
                Ok(Value::Object(map))
            }
            Value::String(raw) => {
                *budget = budget.checked_sub(raw.len()).ok_or(LIMIT)?;
                let Some(marker) = raw.strip_prefix('$') else { return Ok(value.clone()); };
                if marker == "undefined" { return Ok(Value::Null); }
                if marker.is_empty() { return Ok(value.clone()); }
                if marker.starts_with('$') { return Ok(Value::from(marker)); }
                if let Some(label) = marker.strip_prefix('D').or_else(|| marker.strip_prefix('n')) {
                    return Ok(Value::from(label));
                }
                let address = marker.strip_prefix(['L', '@']).unwrap_or(marker);
                let mut path = address.split(':');
                let id = path.next().ok_or(BAD)?;
                if let Some(text) = self.text.get(id) {
                    if path.next().is_some() { return Err(BAD.into()); }
                    *budget = budget.checked_sub(text.len()).ok_or(LIMIT)?;
                    return Ok(Value::from(*text));
                }
                let mut target = self.ids.get(id).and_then(|i| self.rows.get(*i)).ok_or(BAD)?;
                for key in path {
                    target = match target {
                        Value::Object(fields) => fields.get(key),
                        Value::Array(items) => key.parse::<usize>().ok().and_then(|i| items.get(i)),
                        _ => None,
                    }.ok_or(BAD)?;
                }
                self.expand(target, depth + 1, budget)
            }
            _ => Ok(value.clone()),
        }
    }
}
