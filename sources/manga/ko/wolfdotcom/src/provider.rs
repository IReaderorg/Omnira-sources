//! Keiyoushi Wolf.kt and Filters.kt. The two sections can reuse a numeric
//! identifier. Bind every work, page and chapter to its selected section.
use crate::{SITE, reader::*};
use omnira_source_sdk::templates::catalog::Select;

const SECTION: Select<'static> = Select {
    id: "section",
    label: "늑대닷컴",
    options: &[("늑대닷컴 - 웹툰", "list"), ("늑대닷컴 - 만화책", "cl")],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "정렬 기준",
    options: &[("최신순", "n"), ("신작순", "r"), ("인기순", "f")],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "상태",
    options: &[("연재", "ing"), ("완결", "end")],
};
pub fn filters() -> Vec<FilterDef> {
    vec![SECTION.definition(), SORT.definition(), STATUS.definition()]
}

fn split(path: &str) -> ResultOf<(&str, &str)> {
    let (kind, id) = path.split_once('/').ok_or(DENIED)?;
    if !matches!(kind, "list" | "cl") {
        return Err(DENIED.into());
    }
    Ok((kind, decimal(id)?))
}
pub fn validate(path: &str) -> ResultOf<()> {
    split(path).map(|_| ())
}
fn reader_route(kind: &str) -> &'static str {
    if kind == "list" { "view" } else { "cv" }
}

fn parameter<'a>(args: &'a str, key: &str) -> ResultOf<&'a str> {
    let mut values = args
        .split('&')
        .filter_map(|p| p.split_once('='))
        .filter(|(name, _)| *name == key);
    let (_, value) = values.next().ok_or(DENIED)?;
    if values.next().is_some() {
        return Err(DENIED.into());
    }
    decimal(value)
}
fn params<'a>(raw: &'a str, route: &str) -> ResultOf<&'a str> {
    raw.strip_prefix(SITE)
        .unwrap_or(raw)
        .strip_prefix('/')
        .and_then(|v| v.strip_prefix(route))
        .and_then(|v| v.strip_prefix('?'))
        .ok_or_else(|| DENIED.into())
}

// Wolf's search form uses EUC-KR. Leave response charset decoding to the host.
fn search_term(q: &str) -> ResultOf<String> {
    if q.chars().count() < 2 || q.chars().any(char::is_control) {
        return Err(UNSUPPORTED.into());
    }
    let (bytes, _, invalid) = encoding_rs::EUC_KR.encode(q);
    if invalid {
        return Err(UNSUPPORTED.into());
    }
    let mut result = String::new();
    for &b in bytes.as_ref() {
        match b {
            b' ' => result.push('+'),
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'*' => {
                result.push(b as char)
            }
            _ => result.push_str(&format!("%{b:02X}")),
        }
    }
    Ok(result)
}
fn load(path: &str) -> ResultOf<Node> {
    let doc = document(&format!("{SITE}/{path}"))?;
    if doc
        .select_first(".card a.main-btn, .access-denied, .content-warning")?
        .is_some()
    {
        return Err(DENIED.into());
    }
    Ok(doc)
}
fn more(doc: &Node) -> ResultOf<bool> {
    Ok(doc.select_first(".pagi .pg-btn.on + a.pg-btn")?.is_some())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let section = SECTION.selected(filters)?;
    let kind = section.unwrap_or("list");
    if q.contains("://") {
        let raw = q.strip_prefix(&format!("{SITE}/")).ok_or(DENIED)?;
        let (route, args) = raw.split_once('?').ok_or(DENIED)?;
        let group = match route {
            "list" | "view" => "list",
            "cl" | "cv" => "cl",
            _ => return Err(DENIED.into()),
        };
        if section.is_some() && group != kind {
            return Err(DENIED.into());
        }
        return Ok(one_book(details(&format!(
            "{group}/{}",
            parameter(args, "toon")?
        ))?));
    }
    let path = if q.is_empty() {
        let sort = SORT
            .selected(filters)?
            .unwrap_or(if mode == "popular" { "f" } else { "n" });
        let status = STATUS.selected(filters)?.unwrap_or("ing");
        let browse = if kind == "cl" {
            if status == "end" || sort == "r" {
                return Err(UNSUPPORTED.into());
            }
            "cm"
        } else {
            status
        };
        format!("{browse}?o={sort}&pg={n}")
    } else {
        format!("sh?q={}&pg={n}", search_term(q)?)
    };
    let doc = load(&path)?;
    let mut books = vec![];
    for card in doc.select(&format!("a.t-card[href*='/{kind}?']"))? {
        let href = card.attr("href").ok_or(BAD)?;
        let id = parameter(params(&href, kind)?, "toon")?;
        books.push(book(
            &format!("{kind}/{id}"),
            &field(&card, ".t-title")?.ok_or(BAD)?,
            attr(&card, ".t-img img", "src")?.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: more(&doc)?,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let (kind, id) = split(path)?;
    let doc = load(&format!("{kind}?toon={id}"))?;
    let status = match attr(&doc, ".nav-item.active", "href")?.as_deref() {
        Some("/ing") => Some("Ongoing".into()),
        Some("/end") => Some("Completed".into()),
        _ => None,
    };
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: field(&doc, "h1.w-title")?.ok_or(BAD)?,
        author: None,
        status,
        genres: doc
            .select(".genre-tags a.gtag")?
            .iter()
            .map(|a| a.text().trim_start_matches('#').to_owned())
            .collect(),
        description: field(&doc, ".summary")?,
        cover_url: cover(attr(&doc, ".thumb-wrap img", "src")?.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let (kind, id) = split(path)?;
    let suffix = if n == 1 {
        String::new()
    } else {
        format!("&s=n&pg={n}")
    };
    let doc = load(&format!("{kind}?toon={id}{suffix}"))?;
    let mut chapters = vec![];
    let mut dates = vec![];
    for item in doc.select("a.ep-item")? {
        let href = item.attr("href").ok_or(BAD)?;
        let args = params(&href, reader_route(kind))?;
        if parameter(args, "toon")? != id {
            return Err(DENIED.into());
        }
        let num = parameter(args, "num")?;
        let title = field(&item, ".ep-title")?.ok_or(BAD)?;
        chapters.push(chapter(path, num, &title, None)?);
        dates.push(field(&item, ".ep-date")?.unwrap_or_default());
    }
    upload_dates(&mut chapters, &dates);
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: more(&doc)?,
        },
        publication: Publication::titled(&field(&doc, "h1.w-title")?.ok_or(BAD)?),
    })
}

pub fn images(path: &str, num: &str) -> ResultOf<Images> {
    let (kind, id) = split(path)?;
    let doc = load(&format!(
        "{}?toon={id}&num={}",
        reader_route(kind),
        decimal(num)?
    ))?;
    let mut urls = vec![];
    for img in doc.select("#vimg-area img[data-src]")? {
        urls.push(image(SITE, &img.attr("data-src").ok_or(BAD)?)?);
    }
    if urls.is_empty() {
        return Err(UNSUPPORTED.into());
    }
    Ok(Images::Direct(urls))
}
