//! Keiyoushi ManhwaIndo.kt, Filters.kt and ChapterDto. Apache-2.0.
use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Urutkan",
    options: &[
        ("Update Terbaru", "modified"),
        ("Paling Banyak Dibaca", "views"),
        ("Terbaru Ditambahkan", "date"),
        ("Judul A–Z", "title"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("Semua", ""),
        ("Ongoing", "Ongoing"),
        ("Completed", "Completed"),
        ("Hiatus", "Hiatus"),
    ],
};
const TYPE: Select<'static> = Select {
    id: "type",
    label: "Tipe",
    options: &[
        ("Semua", ""),
        ("Manga", "Manga"),
        ("Manhua", "Manhua"),
        ("Manhwa", "Manhwa"),
        ("Comic", "Comic"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    let mut defs = vec![SORT.definition(), STATUS.definition(), TYPE.definition()];
    for (id, label) in [
        ("author", "Penulis"),
        ("artist", "Artist"),
        ("genre", "Genre"),
    ] {
        defs.push(FilterDef::Text {
            id: id.into(),
            label: label.into(),
        });
    }
    defs
}

pub fn validate(path: &str) -> ResultOf<()> {
    let slug = path
        .strip_prefix("series/")
        .and_then(|p| p.strip_suffix('/'))
        .ok_or(DENIED)?;
    if slug.is_empty()
        || !slug
            .chars()
            .all(|c| c.is_alphanumeric() || "-_".contains(c))
    {
        return Err(DENIED.into());
    }
    Ok(())
}

fn local(raw: &str) -> ResultOf<String> {
    let url = image(SITE, raw)?;
    Ok(url
        .strip_prefix(SITE)
        .and_then(|p| p.strip_prefix('/'))
        .ok_or(DENIED)?
        .into())
}

// The public series link can omit the final slash. Keep one canonical
// identity for search, direct links and reader-cover links.
fn series_path(mut path: String) -> ResultOf<String> {
    if !path.ends_with('/') {
        path.push('/');
    }
    validate(&path)?;
    Ok(path)
}

fn thumbnail(doc: &Node, selector: &str) -> ResultOf<Option<String>> {
    let src = doc
        .select_first(selector)?
        .and_then(|el| el.attr("src"))
        .map(|s| s.replacen("http://", "https://", 1));
    Ok(cover(src.as_deref()))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if q.starts_with(&format!("{SITE}/")) {
        let mut path = local(q)?;
        if !path.trim_matches('/').contains('/') && path.contains("-chapter-") {
            let link = document(q)?
                .select_first("a.agc-reader-cover")?
                .and_then(|el| el.attr("href"))
                .ok_or(BAD)?;
            path = local(&link)?;
        }
        let path = series_path(path)?;
        if n == 1 {
            let row = details(&path)?;
            books.push(BookItem {
                key: row.key,
                title: row.title,
                author: row.author,
                cover_url: row.cover_url,
            });
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let mut params = vec![];
    if !q.is_empty() {
        params.push(format!("title={}", encode(q)));
    }
    for f in filters
        .iter()
        .filter(|f| matches!(f.id.as_str(), "author" | "artist") && !f.value.trim().is_empty())
    {
        params.push(format!("{}={}", f.id, encode(f.value.trim())));
    }
    let default = if mode == "popular" {
        "views"
    } else {
        "modified"
    };
    params.push(format!(
        "sort={}",
        SORT.selected(filters)?.unwrap_or(default)
    ));
    for def in [STATUS, TYPE] {
        if let Some(val) = def.selected(filters)?.filter(|s| !s.is_empty()) {
            params.push(format!("{}={val}", def.id));
        }
    }
    if let Some(f) = filters
        .iter()
        .find(|f| f.id == "genre" && !f.value.is_empty())
    {
        let doc = document(&format!("{SITE}/series/"))?;
        let values = doc
            .select("#bm-filter-panel input[name='genre[]'][value]")?
            .iter()
            .filter_map(|el| el.attr("value"))
            .collect::<Vec<_>>();
        for tag in f.value.split(',').map(str::trim) {
            if !values.iter().any(|v| v == tag) {
                return Err(UNSUPPORTED.into());
            }
            params.push(format!("genre%5B%5D={}", encode(tag)));
        }
    }
    let page = if n > 1 {
        format!("page/{n}/")
    } else {
        String::new()
    };
    let doc = document(&format!("{SITE}/series/{page}?{}", params.join("&")))?;
    for card in doc.select("a.bm-card")? {
        let path = series_path(local(&card.attr("href").ok_or(BAD)?)?)?;
        let title = card.select_first(".bm-card__title")?.ok_or(BAD)?.text();
        books.push(book(&path, &title, thumbnail(&card, "img")?.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select_first("nav.bm-pager a.next")?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut author = None;
    for row in doc.select(".bm-meta div")? {
        if row
            .select_first("dt")?
            .is_some_and(|node| node.text().contains("Penulis"))
        {
            author = row.select_first("dd")?.map(|el| el.text());
        }
    }
    let mut genres = vec![];
    for tag in
        doc.select(".bm-series__badges .bm-badge:not(.bm-badge--status), .bm-chips a.bm-chip")?
    {
        let name = tag.text();
        if !genres
            .iter()
            .any(|s: &String| s.eq_ignore_ascii_case(&name))
        {
            genres.push(name);
        }
    }
    Ok(BookDetails {
        key,
        title: doc.select_first("h1.bm-series__title")?.ok_or(BAD)?.text(),
        cover_url: thumbnail(&doc, ".bm-series__cover img")?,
        author,
        genres,
        status: doc
            .select_first(".bm-series__badges .bm-badge--status")?
            .map(|el| el.text()),
        description: doc.select_first(".bm-synopsis__body")?.map(|el| el.text()),
    })
}

fn integer(script: &str, marker: &str) -> ResultOf<u64> {
    script
        .split_once(marker)
        .ok_or(BAD)?
        .1
        .trim_start()
        .split(|c: char| !c.is_ascii_digit())
        .next()
        .ok_or(BAD)?
        .parse()
        .map_err(|_| BAD.into())
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let work = format!("{SITE}/{path}");
        let doc = document(&work)?;
        let script = doc
            .select("script")?
            .iter()
            .map(Node::outer_html)
            .find(|s| s.contains("agcChapterListConfig"))
            .ok_or(BAD)?;
        let total = integer(&script, "total:")?;
        if total > 4096 {
            return Err(LIMIT.into());
        }
        let raw = script
            .split_once("agcInitialChapters")
            .ok_or(BAD)?
            .1
            .split_once('=')
            .ok_or(BAD)?
            .1;
        let initial: Value = serde_json::Deserializer::from_str(raw)
            .into_iter()
            .next()
            .ok_or(BAD)?
            .map_err(|_| BAD)?;
        let first = array(&initial)?;
        let full;
        let rows = if (first.len() as u64) < total {
            let series = integer(&script, "seriesId:")?;
            full = chapter_json(
                &format!("{SITE}/wp-json/agc/v1/chapters?series={series}"),
                &work,
            )?;
            array(&full)?
        } else {
            first
        };
        // Do not replace an existing index with a truncated continuation.
        if (rows.len() as u64) < total {
            return Err(BAD.into());
        }
        let dates = first
            .iter()
            .filter_map(|row| Some((row["id"].as_u64()?, row["date"].as_i64()?)))
            .collect::<std::collections::BTreeMap<_, _>>();
        for row in rows {
            let id = local(required(&row["url"])?)?;
            let num = required(&row["chapter"])?;
            let mut item = chapter(path, &id, &format!("Chapter {num}"), num.parse().ok())?;
            item.date_upload = row["date"]
                .as_i64()
                .or_else(|| dates.get(&row["id"].as_u64()?).copied())
                .and_then(|s| s.checked_mul(1000));
            chapters.push(item);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{id}"))?;
    let mut urls = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for el in doc.select(".reader-area img")? {
        let raw = el
            .attr("src")
            .ok_or(BAD)?
            .replacen("http://", "https://", 1);
        let url = image(SITE, &raw)?;
        if seen.insert(url.clone()) {
            urls.push(url);
        }
    }
    Ok(Images::Direct(urls))
}
