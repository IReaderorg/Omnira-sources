//! Preserve numeric guest keys when opening an upstream public series link.
pub use crate::submission::{chapters, filters, images, validate};
use crate::{SITE, reader::*, submission};

pub fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    if mode != "search" || !q.contains("://") {
        return submission::catalog(mode, q, n, f);
    }
    if n != 1 {
        return Err("source.removed".into());
    }
    let input = q
        .strip_prefix(SITE)
        .and_then(|s| s.strip_prefix("/hq/"))
        .ok_or(DENIED)?;
    let (id, slug) = input.trim_end_matches('/').split_once('/').ok_or(DENIED)?;
    if slug.is_empty()
        || !slug
            .chars()
            .all(|c| c.is_alphanumeric() || "-_".contains(c))
        || id.starts_with('0')
    {
        return Err(DENIED.into());
    }
    validate(id)?;
    Ok(one_book(details(id)?))
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let mut row = submission::details(path)?;
    row.status = match row.status.as_deref() {
        Some("Concluído") => Some("Completed".into()),
        Some("Em Andamento") => Some("Ongoing".into()),
        _ => row.status,
    };
    Ok(row)
}
