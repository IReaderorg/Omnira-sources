//! Public Next.js inline props, adapted from Keiyoushi core NextJs (Apache-2.0).
//! Only plain JSON rows are eligible. No evaluation or remote references.
use crate::reader::{BAD, Node, ResultOf, Value};

pub(super) fn find(v: &Value, predicate: impl Fn(&Value) -> bool + Copy) -> Option<&Value> {
    if predicate(v) {
        return Some(v);
    }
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
        let Some((_, rest)) = raw.split_once('>') else {
            continue;
        };
        let Some((body, _)) = rest.rsplit_once("</script>") else {
            continue;
        };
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
