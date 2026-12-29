//! Shared public Blogger feed fields for ZeistManga and BocchiManga (Apache-2.0).
use crate::{SITE, reader::*};

pub fn validate(path: &str) -> ResultOf<()> {
    let mut parts = path.split('/');
    let year = decimal(parts.next().ok_or(DENIED)?)?;
    let month = decimal(parts.next().ok_or(DENIED)?)?;
    let slug = parts.next().ok_or(DENIED)?;
    if year.len() != 4
        || month.len() != 2
        || parts.next().is_some()
        || !slug.ends_with(".html")
        || slug.len() > 256
        || !slug
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    {
        return Err(DENIED.into());
    }
    Ok(())
}

pub fn local(url: &str) -> ResultOf<&str> {
    let path = url
        .strip_prefix(SITE)
        .unwrap_or(url)
        .strip_prefix('/')
        .ok_or(DENIED)?;
    validate(path)?;
    Ok(path)
}

pub fn alternate(row: &Value) -> ResultOf<&str> {
    let link = array(&row["link"])?
        .iter()
        .find(|link| link["rel"] == "alternate")
        .ok_or(BAD)?;
    local(required(&link["href"])?)
}

pub fn entries(data: &Value) -> ResultOf<&[Value]> {
    let feed = data["feed"].as_object().ok_or(BAD)?;
    match feed.get("entry") {
        None => Ok(&[]),
        Some(list) => array(list),
    }
}

pub fn tagged(row: &Value, label: &str) -> bool {
    row["category"]
        .as_array()
        .is_some_and(|labels| labels.iter().any(|l| l["term"] == label))
}
