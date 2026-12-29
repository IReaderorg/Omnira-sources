use crate::{SITE, reader::*};

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "serie/")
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
        let doc = document(&format!("{SITE}/{route}"))?;
        let mut seen = std::collections::BTreeSet::new();
        for a in doc.select(cards)? {
            let title = field(&a, label)?.ok_or(BAD)?;
            let mut path = href(&a)?;
            if latest {
                let rest = path.strip_prefix("read/").ok_or(DENIED)?;
                path = format!("serie/{}", rest.split_once('/').ok_or(BAD)?.0);
            }
            validate(&path)?;
            if title.to_lowercase().contains(&q.to_lowercase()) && seen.insert(path.clone()) {
                books.push(book(&path, &title, attr(&a, thumb, "src")?.as_deref())?);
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
    Ok(BookDetails {
        key,
        title: field(&header, "h1")?.ok_or(BAD)?,
        author,
        genres,
        status,
        description: field(&header, "p.series-plot")?,
        cover_url: cover(attr(&doc, "img", "src")?.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        let mut last = 0.0_f32;
        for row in doc.select("div.chapter")? {
            let Some(a) = row.select_first("a")? else {
                continue;
            };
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
            chapters.push(chapter(path, &href(&a)?, &title, Some(last))?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, "div.reader img", &["src"], false)
}
