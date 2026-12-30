// SPDX-License-Identifier: Apache-2.0
// The caller supplies a stable chapter identity, never a reader URL.
// Only this invocation's series index can supply a request destination.
pub fn direct() -> Option<LinkHandler> {
    Some(details)
}

fn segment(raw: &str) -> Reply<&str> {
    if raw.is_empty()
        || raw.len() > 120
        || raw.contains("..")
        || raw.starts_with('.')
        || !raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    {
        return Err(DENIED.into());
    }
    Ok(raw)
}

fn slug(key: &str) -> Reply<&str> {
    segment(path(key)?.strip_prefix(PREFIX).ok_or(DENIED)?)
}

fn options(id: &str, label: &str, choices: &[(&str, &str)]) -> FilterDef {
    FilterDef::Select {
        id: id.into(),
        label: label.into(),
        options: choices.iter().map(|(label, _)| label.to_string()).collect(),
    }
}

fn selection(
    values: &[FilterValue],
    id: &str,
    options: &[(&str, &'static str)],
) -> Reply<&'static str> {
    let Some(value) = values.iter().find(|v| v.id == id && !v.value.is_empty()) else {
        return Ok("");
    };
    options
        .iter()
        .find(|(label, _)| *label == value.value)
        .map(|(_, key)| *key)
        .ok_or_else(|| INVALID.into())
}

pub fn pages(key: &str) -> Reply<Vec<String>> {
    let (work, id) = key.rsplit_once("/chapter/").ok_or(DENIED)?;
    segment(id)?;
    slug(work)?;
    let current = chapters(work)?
        .into_iter()
        .find(|row| row.key == key)
        .ok_or(DENIED)?;
    let plan = current.reader.ok_or(INVALID)?;
    (plan.pages)(key, &plan.id)
}

#[test]
fn only_canonical_segments_are_keys() {
    assert!(segment("chapter-2.5").is_ok());
    for bad in ["", ".", "..", "/x", "joe%2f", "x?id=1", "a#b"] {
        assert!(segment(bad).is_err());
    }
}
