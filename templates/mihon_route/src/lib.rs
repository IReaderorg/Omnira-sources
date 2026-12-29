//! Public JSON reference tables adapted from Keiyoushi src/all/doudoudoujin,
//! src/en/tailspace and src/en/pornhwa18, 79b9d048914d Apache-2.0. See guest notices.
use mihon_illustrated::*;
use serde_json::Value;
use std::collections::BTreeMap;

pub fn slug(value: &str) -> ResultOf<&str> {
    safe_path(value)?;
    if value.contains(['/', ':', '?']) {
        return Err(DENIED.into());
    }
    Ok(value)
}
struct Table {
    values: Vec<Value>,
    deferred: BTreeMap<i64, i64>,
    qwik: bool,
}
fn cost(budget: &mut usize, n: usize) -> ResultOf<()> {
    *budget = budget.checked_sub(n).ok_or(LIMIT)?;
    Ok(())
}
impl Table {
    fn index(&self, v: &Value) -> ResultOf<i64> {
        if self.qwik && v.is_string() {
            return i64::from_str_radix(v.as_str().ok_or(INVALID)?, 36).map_err(|_| INVALID.into());
        }
        v.as_i64().ok_or_else(|| INVALID.into())
    }
    fn resolve(&self, idx: i64, depth: u8, budget: &mut usize) -> ResultOf<Value> {
        if depth > 36 {
            return Err(LIMIT.into());
        }
        cost(budget, 64)?;
        if idx < 0 {
            return Ok(Value::Null);
        }
        let value = self
            .values
            .get(usize::try_from(idx).map_err(|_| INVALID)?)
            .ok_or(INVALID)?;
        match value {
            Value::Object(map) => {
                let mut out = serde_json::Map::new();
                for (k, v) in map {
                    let key = if self.qwik {
                        k.as_str()
                    } else {
                        let i = k
                            .trim_start_matches('_')
                            .parse::<usize>()
                            .map_err(|_| INVALID)?;
                        self.values.get(i).and_then(Value::as_str).ok_or(INVALID)?
                    };
                    cost(budget, key.len())?;
                    let value = self.resolve(self.index(v)?, depth + 1, budget)?;
                    if out.insert(key.to_string(), value).is_some() {
                        return Err(INVALID.into());
                    }
                }
                Ok(Value::Object(out))
            }
            Value::Array(items) => {
                if !self.qwik && items.first().is_some_and(Value::is_string) {
                    let v = items.get(1).and_then(Value::as_i64).ok_or(INVALID)?;
                    return match items[0].as_str() {
                        Some("P") => match self.deferred.get(&v) {
                            Some(&i) => self.resolve(i, depth + 1, budget),
                            None => Ok(Value::Null),
                        },
                        Some("Z") => self.resolve(v, depth + 1, budget),
                        Some("D") => Ok(Value::from(v)),
                        _ => Err(UNSUPPORTED.into()),
                    };
                }
                let mut out = vec![];
                for item in items {
                    out.push(self.resolve(self.index(item)?, depth + 1, budget)?);
                }
                Ok(Value::Array(out))
            }
            Value::String(s) => {
                cost(budget, s.len())?;
                if self.qwik && s == "\u{1}" {
                    return Ok(Value::Null);
                }
                let raw = if self.qwik && s.as_bytes().first().is_some_and(|b| *b < 32) {
                    &s[1..]
                } else {
                    s
                };
                Ok(Value::String(raw.into()))
            }
            _ => Ok(value.clone()),
        }
    }
}
pub fn turbo(raw: &str, route: Option<&str>) -> ResultOf<Value> {
    if raw.len() > 2 * 1024 * 1024 {
        return Err(LIMIT.into());
    }
    let mut lines = raw.lines();
    let mut values: Vec<Value> =
        serde_json::from_str(lines.next().ok_or(INVALID)?).map_err(|_| INVALID)?;
    let mut deferred = BTreeMap::new();
    for line in lines.filter(|v| !v.is_empty()) {
        let (head, payload) = line.split_once(':').ok_or(INVALID)?;
        let v: Value = serde_json::from_str(payload).map_err(|_| INVALID)?;
        let idx = if let Value::Array(arr) = v {
            let start = values.len();
            values.extend(arr);
            start as i64
        } else {
            v.as_i64().ok_or(INVALID)?
        };
        if let Some(key) = head.strip_prefix('P')
            && deferred
                .insert(key.parse::<i64>().map_err(|_| INVALID)?, idx)
                .is_some()
        {
            return Err(INVALID.into());
        }
    }
    let table = Table {
        values,
        deferred,
        qwik: false,
    };
    let mut budget = 4 * 1024 * 1024;
    let mut obj = table.resolve(0, 0, &mut budget)?;
    if let Some(route) = route {
        return obj
            .get_mut(route)
            .and_then(|v| v.get_mut("data"))
            .map(Value::take)
            .ok_or_else(|| INVALID.into());
    }
    let fields = obj.as_object_mut().ok_or(INVALID)?;
    fields
        .values_mut()
        .find_map(|v| {
            let data = v.get_mut("data")?;
            (data.get("series").is_some() || data.get("manga").is_some()).then(|| data.take())
        })
        .ok_or_else(|| INVALID.into())
}
pub fn qwik(raw: &str) -> ResultOf<Value> {
    if raw.len() > 2 * 1024 * 1024 {
        return Err(LIMIT.into());
    }
    let mut data: Value = serde_json::from_str(raw).map_err(|_| INVALID)?;
    let Value::Array(values) = data["_objs"].take() else {
        return Err(INVALID.into());
    };
    let table = Table {
        values,
        deferred: BTreeMap::new(),
        qwik: true,
    };
    let mut budget = 4 * 1024 * 1024;
    let mut root = table.resolve(table.index(&data["_entry"])?, 0, &mut budget)?;
    let loaders = root["loaders"].as_object_mut().ok_or(INVALID)?;
    loaders
        .values_mut()
        .find(|v| !v.is_null())
        .map(Value::take)
        .ok_or_else(|| INVALID.into())
}
