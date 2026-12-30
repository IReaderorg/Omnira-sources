use crate::{SITE, reader::*, shared::*};
use omnira_source_sdk::host::http;

inputs!(public, shown, at);

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "serie/")
}

fn reader_series(path: &str) -> ResultOf<&str> {
    let (slug, chapter) = path
        .strip_prefix("read/")
        .and_then(|rest| rest.split_once('/'))
        .ok_or(DENIED)?;
    if slug.is_empty() || chapter.trim_end_matches('/').is_empty() {
        return Err(DENIED.into());
    }
    Ok(slug)
}

fn artwork(base: &str, node: &Node, selector: &str) -> ResultOf<Option<String>> {
    let Some(img) = node.select_first(selector)? else {
        return Ok(None);
    };
    for field in ["data-src", "src"] {
        if let Some(raw) = img.attr(field)
            && let Ok(url) = at(base, raw.trim())
            && let Some(art) = cover(Some(&url))
        {
            return Ok(Some(art));
        }
    }
    Ok(None)
}

pub fn catalog(mode: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if n == 1 {
        let latest = mode == "latest";
        let (route, cards, label, thumb) = if latest {
            (
                "ultimi",
                "a.latest-row",
                "span.latest-title",
                "img.latest-thumb",
            )
        } else {
            ("series", "a.series-card", "span.series-title", "img")
        };
        let url = format!("{SITE}/{route}");
        let doc = public(document(&url)?)?;
        let query = q.to_lowercase();
        let mut seen = std::collections::BTreeSet::new();
        for a in doc.select(cards)? {
            let title = field(&a, label)?.ok_or(BAD)?;
            let mut path = href(&a)?;
            if latest {
                path = format!("serie/{}", reader_series(&path)?);
            }
            validate(&path)?;
            if title.to_lowercase().contains(&query) && seen.insert(path.clone()) {
                books.push(book(&path, &title, artwork(&url, &a, thumb)?.as_deref())?);
            }
        }
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let header = doc.select_first("div.series-header")?.ok_or(BAD)?;
    let mut author = None;
    let mut genres = vec![];
    let mut status = None;
    for p in header.select("p")? {
        let text = p.text();
        let Some((label, value)) = text.split_once(':') else {
            continue;
        };
        match label.trim() {
            "Autore" => author = Some(value.trim().into()),
            "Genere" => {
                genres = value
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .collect()
            }
            "Stato" => status = Some(value.trim().into()),
            _ => {}
        }
    }
    let cover_url = match artwork(&key, &header, "img")? {
        Some(url) => Some(url),
        None => artwork(&key, &doc, "img")?,
    };
    Ok(BookDetails {
        key,
        title: field(&header, "h1")?.ok_or(BAD)?,
        author,
        genres,
        status,
        description: field(&header, "p.series-plot")?,
        cover_url,
    })
}

// ZeurelScan uses d/M/yyyy even for single-digit days and months.
fn date(label: &str) -> Option<String> {
    let mut fields = label.split_whitespace().next()?.split('/');
    let (d, m, y) = (fields.next()?, fields.next()?, fields.next()?);
    if fields.next().is_some() || d.is_empty() || m.is_empty() {
        return None;
    }
    day_first(&format!("{d:0>2}.{m:0>2}.{y}"))
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        let slug = path
            .strip_prefix("serie/")
            .ok_or(DENIED)?
            .trim_end_matches('/');
        let mut dates = vec![];
        let mut last = 0.0_f32;
        for row in doc.select("div.chapter")? {
            let Some(a) = row.select_first("a")? else {
                continue;
            };
            if !shown(&row)? || !shown(&a)? {
                continue;
            }
            let id = href(&a)?;
            if reader_series(&id)? != slug {
                return Err(DENIED.into());
            }
            let text = a.text();
            let name = text.split_once('#').map_or(text.as_str(), |(_, rest)| rest);
            let (label, subtitle) = name.split_once('–').unwrap_or((name, ""));
            let label = label.trim();
            last = if let Some((base, _)) = label.split_once('_') {
                base.parse::<f32>().map_err(|_| BAD)? + 0.1
            } else {
                label.parse().unwrap_or(last + 0.1)
            };
            let title = if subtitle.trim().is_empty() {
                format!("Capitolo {label}")
            } else {
                format!("{label} - {}", subtitle.trim())
            };
            chapters.push(chapter(path, &id, &title, Some(last))?);
            dates.push(
                field(&row, "span.chapter-date")?
                    .as_deref()
                    .and_then(date)
                    .unwrap_or_default(),
            );
        }
        upload_dates(&mut chapters, &dates);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    if local_path(&format!("/{id}"))? != id
        || path.trim_end_matches('/').strip_prefix("serie/") != Some(reader_series(id)?)
    {
        return Err(DENIED.into());
    }
    // A listed reader can serve its normal public markup with HTTP 400.
    // Accept that status only here and only for the unchanged chapter URL.
    let url = format!("{SITE}/{id}");
    let mut req = HostHttpRequest::get(&url);
    req.allow_redirects = false;
    req.use_cookies = false;
    let res = http::request(&req)?;
    if res.final_url != url {
        return Err(DENIED.into());
    }
    match res.status {
        200 | 400 if res.body.len() <= 2 * 1024 * 1024 => {}
        200 | 400 => return Err(LIMIT.into()),
        401 | 403 => return Err(DENIED.into()),
        404 => return Err("source.removed".into()),
        429 => return Err("source.rate_limited".into()),
        _ => return Err("source.unavailable".into()),
    }
    let doc = public(Node::parse(&res.body)?)?;
    let mut urls = Vec::new();
    for img in doc.select("div.reader img")? {
        let raw = img.attr("src").ok_or(BAD)?;
        urls.push(at(&url, raw.trim())?);
    }
    direct(urls)
}
