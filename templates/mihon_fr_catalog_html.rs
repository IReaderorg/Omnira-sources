//! The two French HTML catalogs are single public lists. Keep their existing
//! filters and card validation, then match local titles without accents.
use crate::{MODULE, reader::*};

#[path = "mihon_romance/html.rs"]
mod html;
pub use html::{Layout, chapters, details, filters, images, validate};

fn series_link(q: &str) -> ResultOf<String> {
    let tail = html::public_link(q, &[])?;
    let path = tail.split('?').next().ok_or(DENIED)?;
    let segments: Vec<_> = path.trim_end_matches('/').split('/').collect();
    let key = match (MODULE, segments.as_slice()) {
        ("chaostrad", ["comics", slug] | ["comics", slug, _]) => {
            format!("comics/{}", html::clean(slug)?)
        }
        ("furyosquad", ["read", slug, ..]) => format!("series/{}/", html::clean(slug)?),
        ("furyosquad", ["series", slug]) => {
            html::clean(slug)?;
            path.to_owned()
        }
        _ => return Err(DENIED.into()),
    };
    validate(&key)?;
    Ok(key)
}

pub fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    if mode != "search" || q.is_empty() {
        return html::catalog(mode, q, n, f);
    }
    if q.contains("://") || q.starts_with("//") {
        let path = series_link(q)?;
        if n > 1 {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        return Ok(one_book(details(&path)?));
    }
    let query = html::fold_latin(q);
    let mut page = html::catalog(mode, "", n, f)?;
    page.books
        .retain(|book| html::fold_latin(&book.title).contains(&query));
    Ok(page)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readers_use_their_own_series_route() {
        let (chapter, series) = match MODULE {
            "chaostrad" => ("comics/hiver/5", "comics/hiver"),
            _ => ("read/hiver/5", "series/hiver/"),
        };
        let url = format!("{}/{chapter}", crate::SITE);
        assert_eq!(series_link(&url).as_deref(), Ok(series));
        assert!(series_link(&url.replace("hiver", "..")).is_err());
    }
}
