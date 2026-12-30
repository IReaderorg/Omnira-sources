//! Pasted series links in the Russian regional guests. Never forward a URL
//! as a search term or use a pasted host as the destination of a request.
use crate::{SITE, provider, reader::*};

pub fn linked(
    query: &str,
    page: u32,
    prefix: &str,
    keep_slash: bool,
) -> ResultOf<Option<BookPage>> {
    if !query.contains("://") && !query.starts_with("//") {
        return Ok(None);
    }
    let path = query
        .strip_prefix(SITE)
        .and_then(|s| s.strip_prefix('/'))
        .and_then(|s| s.split(['?', '#']).next())
        .ok_or(DENIED)?;
    let tail = path.strip_prefix(prefix).ok_or(DENIED)?;
    let slug = tail
        .split('/')
        .next()
        .filter(|s| !s.is_empty())
        .ok_or(DENIED)?;
    if prefix.is_empty() && tail.trim_end_matches('/') != slug {
        return Err(DENIED.into());
    }
    let mut key = format!("{prefix}{slug}");
    if keep_slash && tail.contains('/') {
        key.push('/');
    }
    provider::validate(&key)?;
    if page > 1 {
        return Ok(Some(BookPage {
            books: vec![],
            has_next_page: false,
        }));
    }
    Ok(Some(one_book(provider::details(&key)?)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pasted_host_is_exact() {
        for url in [
            format!("{SITE}.invalid/manga/one"),
            format!("{SITE}@invalid.test/manga/one"),
            format!("{SITE}/manga/"),
            format!("{SITE}/manga/../"),
        ] {
            assert!(linked(&url, 1, "manga/", false).is_err());
        }
        assert!(matches!(linked("Туман", 1, "manga/", false), Ok(None)));
    }
}
