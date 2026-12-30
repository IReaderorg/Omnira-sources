// SPDX-License-Identifier: Apache-2.0
//! Qtoon and MooToon publish query URLs. Keep those for existing ABI 1
//! records and use stable, query-free keys for new illustrated records.
use super::{LIST, WORK, store};
use crate::{SITE, reader::*};
use std::fmt::Write;

#[derive(Default)]
pub struct Store;
impl Profile for Store {
    const RELATIVE_PREFIX: Option<&'static str> = Some(WORK);
}

fn public(path: &str) -> ResultOf<String> {
    if let Some(code) = path.strip_prefix(WORK) {
        return Ok(format!("{LIST}{}", store::code(code)?));
    }
    store::validate(path)?;
    Ok(path.to_owned())
}

pub fn validate(path: &str) -> ResultOf<()> {
    public(path).map(drop)
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut page = store::catalog(mode, q, n, filters)?;
    let prefix = format!("{SITE}/{LIST}");
    for row in &mut page.books {
        let code = store::code(row.key.strip_prefix(&prefix).ok_or(BAD)?)?;
        row.key = format!("{WORK}{code}");
    }
    Ok(page)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let mut details = store::details(&public(path)?)?;
    if path.starts_with(WORK) {
        details.key = path.to_owned();
    }
    Ok(details)
}

// Viewer codes can contain query punctuation such as '='. Encode every
// byte so punctuation and literal escape-looking codes never collide.
fn projected(id: &str) -> ResultOf<String> {
    if id.is_empty() || id.len() > 200 {
        return Err(BAD.into());
    }
    let mut key = String::from("id-");
    for byte in id.bytes() {
        write!(key, "{byte:02x}").map_err(|_| BAD)?;
    }
    Ok(key)
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let route = public(path)?;
    let mut index = Index::from(store::chapters(&route, n)?);
    if path.starts_with(WORK) {
        let prefix = format!("{SITE}/{route}/episode/");
        let mut viewers = serde_json::Map::new();
        for row in &mut index.page.chapters {
            let code = row.key.strip_prefix(&prefix).ok_or(BAD)?;
            let id = projected(code)?;
            let key = format!("{SITE}/{path}/episode/{id}");
            viewers.insert(id, Value::String(code.to_owned()));
            row.key = key;
        }
        index.publication.current_index = Some(Value::Object(viewers));
    }
    Ok(index)
}

// Only use the exact viewer code from this selection's fresh free-only
// index. The projected key never supplies a query value to the site.
pub fn images(path: &Selection<'_>, id: &str) -> ResultOf<Images> {
    let route = public(path)?;
    let code = if path.starts_with(WORK) {
        path.index()?[id].as_str().ok_or(DENIED)?
    } else {
        id
    };
    store::images(&route, code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_codes_are_not_query_fragments() {
        assert_eq!(
            public(&format!("{WORK}A1")).as_deref(),
            Ok(format!("{LIST}A1").as_str())
        );
        assert!(public(&format!("{WORK}A1&other=1")).is_err());
        assert!(public(&format!("{WORK}../A1")).is_err());
    }

    #[test]
    fn viewer_codes_are_distinct() {
        assert_eq!(projected("abc=").as_deref(), Ok("id-6162633d"));
        assert_ne!(projected("abc="), projected("abc%3D"));
        assert_ne!(projected("abc="), projected("id-6162633d"));
    }
}
