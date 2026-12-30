//! Search feeds for the five French registrations. Index membership, details,
//! filter definitions and page access remain in the regional adapters.
use crate::{CONFIG, MODULE, SITE, reader::*};

#[path = "mihon_romance/api.rs"]
mod api;
pub use api::{Api, chapters, details, filters, images, validate};

fn empty() -> BookPage {
    BookPage {
        books: vec![],
        has_next_page: false,
    }
}

fn linked(query: &str, n: u32) -> ResultOf<BookPage> {
    let tail = api::public_link(query, &[])?;
    let path = tail.split('?').next().ok_or(DENIED)?.trim_end_matches('/');
    let segments: Vec<_> = path.split('/').collect();
    let slug = match (MODULE, segments.as_slice()) {
        ("aralosbd", ["manga", "display"]) => decimal(api::query_arg(tail, "id").ok_or(DENIED)?)?,
        ("aniverse" | "astralmanga" | "bigsolo", ["manga", slug])
        | ("aniverse", ["read", slug, _])
        | ("astralmanga", ["manga", slug, "chapter", _])
        | ("bigsolo", ["manga", slug, _]) => api::clean(slug)?,
        _ => return Err(DENIED.into()),
    };
    if n > 1 {
        return Ok(empty());
    }
    Ok(one_book(details(slug)?))
}

fn item(row: &Value) -> Option<BookItem> {
    let [_, id, title, poster, _] = CONFIG.catalog;
    let key = if MODULE == "aralosbd" {
        row[id].as_u64()?.to_string()
    } else {
        api::clean(row[id].as_str()?).ok()?.to_owned()
    };
    let title = required(&row[title]).ok()?;
    let src = row.pointer(&format!("/{poster}")).and_then(Value::as_str);
    let cover = if MODULE == "astralmanga" {
        src.map(|s| {
            format!(
                "https://cdn.astral-manga.fr/{}",
                s.trim_start_matches("s3:").trim_start_matches('/')
            )
        })
    } else {
        src.map(str::to_owned)
    };
    book(&key, title, cover.as_deref()).ok()
}

fn local(data: &Value, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    let query = api::fold_latin(q);
    let matches = |value: &Value| {
        value
            .as_str()
            .is_some_and(|s| api::fold_latin(s).contains(&query))
    };
    let mut books = vec![];
    if MODULE == "bigsolo" {
        let mut items = array(&data["series"])?
            .iter()
            .chain(array(&data["os"])?)
            .collect::<Vec<_>>();
        items.sort_by_key(|r| std::cmp::Reverse(r["last_chapter"]["timestamp"].as_u64()));
        for row in items {
            if (matches(&row["title"])
                || matches(&row["ja_title"])
                || row["alternative_titles"]
                    .as_array()
                    .is_some_and(|list| list.iter().any(matches)))
                && let Some(book) = item(row)
            {
                books.push(book);
            }
        }
    } else {
        let published: std::collections::BTreeSet<_> = array(&data["publishedWebtoonIds"])?
            .iter()
            .filter_map(Value::as_str)
            .collect();
        let genres = filter_text(f, "_genres");
        for row in array(&data["webtoons"])? {
            if row["id"].as_str().is_some_and(|id| published.contains(id))
                && (matches(&row["title"]) || matches(&row["alt_title"]))
                && genres
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .all(|tag| {
                        row["genres"]
                            .as_array()
                            .is_some_and(|items| items.iter().any(|v| v == tag))
                    })
                && let Some(book) = item(row)
            {
                books.push(book);
            }
        }
        books.sort_by(|a, b| a.title.cmp(&b.title));
    }
    let mut seen = std::collections::BTreeSet::new();
    books.retain(|b| seen.insert(b.key.clone()));
    let mut has_next_page = false;
    if MODULE == "banchanscan" {
        let start = (n as usize - 1) * 20;
        has_next_page = books.len() > start + 20;
        books = books.into_iter().skip(start).take(20).collect();
    }
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    if mode != "search" {
        return api::catalog(mode, q, n, f);
    }
    if q.contains("://") || q.starts_with("//") {
        if MODULE == "banchanscan" && q.starts_with("https://") {
            return api::catalog(mode, q, n, f);
        }
        return linked(q, n);
    }
    if MODULE == "bigsolo" && n > 1 {
        return Ok(empty());
    }
    let route = api::params(CONFIG.routes[2], n, q).replace("{zero}", &(n - 1).to_string());
    let mut url = format!("{SITE}{route}");
    for entry in f
        .iter()
        .filter(|v| !v.id.starts_with('_') && !v.value.trim().is_empty())
    {
        api::parameter(&mut url, &entry.id, entry.value.trim());
    }
    let data = json(&url)?;
    if matches!(MODULE, "banchanscan" | "bigsolo") {
        return local(&data, q, n, f);
    }
    let mut seen = std::collections::BTreeSet::new();
    let books = array(data.pointer(CONFIG.catalog[0]).ok_or(BAD)?)?
        .iter()
        .filter_map(item)
        .filter(|b| seen.insert(b.key.clone()))
        .collect();
    let page = u64::from(n);
    let has_next_page = match MODULE {
        "aralosbd" => data["page_count"]
            .as_u64()
            .is_some_and(|count| page < count),
        "aniverse" => {
            let size = data["pageSize"].as_u64().filter(|&x| x > 0).unwrap_or(40);
            data["hasNextPage"] == true
                || data["total"].as_u64().is_some_and(|total| {
                    total > data["page"].as_u64().unwrap_or(page).saturating_mul(size)
                })
        }
        _ => data["total"]
            .as_u64()
            .is_some_and(|total| total > page * 12),
    };
    Ok(BookPage {
        books,
        has_next_page,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_search_rejects_untrusted_authorities() {
        for suffix in [".invalid", "@invalid.test"] {
            let link = format!("{SITE}{suffix}/manga/hiver");
            assert!(matches!(linked(&link,1),Err(e) if e==DENIED));
        }
    }

    #[test]
    fn do_not_publish_a_broken_card() {
        assert!(item(&serde_json::json!({"title":"Le Thé"})).is_none());
        assert!(
            item(&serde_json::json!({"id":8,"slug":"hiver","urlId":"hiver","title":"  "}))
                .is_none()
        );
    }
}
