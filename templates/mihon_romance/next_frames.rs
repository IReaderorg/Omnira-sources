// SPDX-License-Identifier: Apache-2.0
// Public Next.js data shared by Keiyoushi adaptations. Read inert JSON
// frames only. No script execution or remote reference resolution.
fn find(v: &Value, keys: &[&str], depth: usize, budget: &mut usize) -> Option<Value> {
    if depth > 40 || *budget == 0 {
        return None;
    }
    *budget -= 1;
    if keys.iter().all(|key| v.pointer(key).is_some()) {
        return Some(v.clone());
    }
    match v {
        Value::Array(values) => values.iter().find_map(|x| find(x, keys, depth + 1, budget)),
        Value::Object(fields) => fields
            .values()
            .find_map(|x| find(x, keys, depth + 1, budget)),
        _ => None,
    }
}

pub fn payload(doc: &Node, keys: &[&str]) -> ResultOf<Value> {
    payload_visit(doc, |root, budget| Ok(find(root, keys, 0, budget)))?
        .ok_or_else(|| "source.unavailable".into())
}

pub fn payload_visit(
    doc: &Node,
    mut visit: impl FnMut(&Value, &mut usize) -> ResultOf<Option<Value>>,
) -> ResultOf<Option<Value>> {
    let mut wire = String::new();
    let mut budget = 48_000;
    for script in doc.select("script")? {
        let html = script.outer_html();
        let Some((_, inner)) = html.split_once('>') else {
            continue;
        };
        let Some((text, _)) = inner.rsplit_once("</script>") else {
            continue;
        };
        if script.attr("id").as_deref() == Some("__NEXT_DATA__")
            && let Ok(root) = serde_json::from_str::<Value>(text)
            && let Some(value) = visit(&root, &mut budget)?
        {
            return Ok(Some(value));
        }
        for rest in text.split("self.__next_f.push(").skip(1) {
            let Some(Ok(frame)) = serde_json::Deserializer::from_str(rest)
                .into_iter::<Value>()
                .next()
            else {
                continue;
            };
            if frame[0] != 1 {
                continue;
            }
            let Some(fragment) = frame[1].as_str() else {
                continue;
            };
            if wire.len() + fragment.len() > 3 * 1024 * 1024 {
                return Err(LIMIT.into());
            }
            wire.push_str(fragment);
        }
    }
    for row in wire.lines() {
        let Some((_, data)) = row.split_once(':') else {
            continue;
        };
        if !data.starts_with(['{', '[']) {
            continue;
        }
        if let Ok(root) = serde_json::from_str::<Value>(data)
            && let Some(value) = visit(&root, &mut budget)?
        {
            return Ok(Some(value));
        }
    }
    Ok(None)
}
