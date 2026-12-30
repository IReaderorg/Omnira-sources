use crate::{SITE, reader::*};
use omnira_source_sdk::templates::catalog::Select;

const EVENTS: Select<'static> = Select {
    id: "events",
    label: "События (только)",
    options: &[("Нет", ""), ("в комиксах", "events")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        EVENTS.definition(),
        FilterDef::Text {
            id: "publisher".into(),
            label: "Издательство".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    if !path.starts_with("comics/") || local_path(&format!("/{path}"))? != path {
        return Err(DENIED.into());
    }
    Ok(())
}

fn title(card: &Node) -> ResultOf<Option<String>> {
    Ok(field(card, ".comic-title-ru, .event-title")?.or(field(card, ".comic-title-en")?))
}

fn relative(document: &str, raw: &str) -> ResultOf<String> {
    let base = document.rsplit_once('/').map_or("", |(base, _)| base);
    image(&format!("{SITE}/{base}"), raw.trim())
}

fn picture(node: &Node, selector: &str, document: &str) -> ResultOf<Option<String>> {
    let Some(img) = node.select_first(selector)? else {
        return Ok(None);
    };
    let Some(src) = ["data-src", "data-lazy-src", "src"]
        .into_iter()
        .filter_map(|attr| img.attr(attr))
        .find(|s| !s.trim().is_empty() && !s.trim_start().starts_with("data:"))
    else {
        return Ok(None);
    };
    Ok(Some(relative(document, &src)?))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if n > 1 && (!q.is_empty() || EVENTS.selected(filters)? == Some("events")) {
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/comics/series/")) {
        let path = format!(
            "comics/series/{}",
            raw.split(['/', '?', '#']).next().ok_or(BAD)?
        );
        work_path(&path, "comics/series/")?;
        return Ok(one_book(details(&path)?));
    }
    if !q.is_empty() {
        let query = q.to_lowercase();
        let tokens: Vec<_> = query
            .split(|c: char| !c.is_alphanumeric())
            .filter(|v| !v.is_empty())
            .collect();
        if tokens.is_empty() {
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
        let doc = document(&format!("{SITE}/map"))?;
        let mut seen = std::collections::BTreeSet::new();
        for a in doc.select("a[href^='/comics/series/']")? {
            let path = href(&a)?;
            let name = a.text();
            // Both titles share a slug. Match every token before deduplicating.
            let title = name.to_lowercase();
            let slug = path.to_lowercase();
            if name.is_empty()
                || !tokens
                    .iter()
                    .all(|token| title.contains(token) || slug.contains(token))
            {
                continue;
            }
            if seen.insert(path.clone()) {
                books.push(book(&path, &name, None)?);
            }
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let publisher = filter_text(filters, "publisher");
    let events = EVENTS.selected(filters)? == Some("events");
    let path = if events {
        "comics/events".to_owned()
    } else if !publisher.is_empty() {
        let doc = document(&format!("{SITE}/comics/publishers"))?;
        let a = doc
            .select(".publishers-card > a:first-child")?
            .into_iter()
            .find(|a| a.text() == publisher)
            .ok_or(UNSUPPORTED)?;
        let path = href(&a)?;
        work_path(&path, "comics/publishers/")?;
        format!("{}/page/{n}", path.trim_end_matches('/'))
    } else if mode == "latest" {
        format!("comics/online/page/{n}")
    } else {
        format!("comics/series/page/{n}")
    };
    let listing_path = path;
    let doc = document(&format!("{SITE}/{listing_path}"))?;
    let selector = if events {
        ".events-grid .event-card, .list_events"
    } else {
        ".comics-grid .comic-card"
    };
    for card in doc.select(selector)? {
        let Some(link) = card
            .select_first(".comic-title-link")?
            .or(card.select_first("a")?)
        else {
            continue;
        };
        let path = href(&link)?;
        validate(&path)?;
        let name = title(&card)?.unwrap_or_else(|| link.text());
        let poster = picture(&card, "img", &listing_path).ok().flatten();
        books.push(book(&path, &name, poster.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: !events
            && doc
                .select_first("select.mobilePageSelector option[selected] ~ option")?
                .is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let issue = doc.select_first(".issue-info-grid")?.is_some();
    let (labels, values, poster) = if issue {
        (
            ".issue-info-grid .issue-info-label",
            ".issue-info-grid .issue-info-value",
            ".issue-cover img",
        )
    } else {
        (
            ".series-info-grid .label",
            ".series-info-grid .value",
            ".cover-series img, .cover-series-mobile img",
        )
    };
    let title = if issue {
        field(&doc, ".issue-info h1")?
    } else {
        field(&doc, ".series-main h1")?.or(field(&doc, ".series-main h2")?)
    };
    let author = doc
        .select(labels)?
        .iter()
        .zip(doc.select(values)?)
        .find(|(label, _)| label.text().trim_end_matches(':') == "Издательство")
        .map(|(_, el)| el.text());
    Ok(BookDetails {
        key,
        title: title.ok_or(BAD)?,
        author,
        status: None,
        genres: vec![],
        description: field(&doc, ".series-description")?,
        cover_url: cover(picture(&doc, poster, path).ok().flatten().as_deref()),
    })
}

fn options(doc: &Node, document: &str) -> ResultOf<Vec<String>> {
    doc.select("select.mobilePageSelector option")?
        .iter()
        .filter_map(|el| el.attr("value").filter(|s| !s.trim().is_empty()))
        .map(|s| local_path(&relative(document, &s)?))
        .collect()
}

fn issue(path: &str, id: &str, label: &str) -> ResultOf<ChapterItem> {
    let number = label
        .split_once('№')
        .and_then(|(_, rest)| rest.split_whitespace().next()?.parse().ok());
    chapter(path, id, label, number)
}

fn issues(doc: &Node, path: &str, chapters: &mut Vec<ChapterItem>) -> ResultOf<()> {
    for card in doc.select(".comics-grid .comic-card")? {
        let link = card
            .select(".buttons-grid a")?
            .into_iter()
            .find(|el| el.text().contains("Читать"))
            .or(card.select_first(".comic-title-link")?)
            .ok_or(BAD)?;
        if chapters.len() >= 4096 {
            return Err(LIMIT.into());
        }
        chapters.push(issue(path, &href(&link)?, &title(&card)?.ok_or(BAD)?)?);
    }
    Ok(())
}

pub fn chapters(path: &str, _: u32) -> ResultOf<Index> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let mut chapters = vec![];
    let mut publication = Publication::default();
    if doc.select_first(".issue-info-grid")?.is_some() {
        publication.title = field(&doc, ".issue-info h1")?;
        let label = publication.title.as_deref().unwrap_or("Глава");
        let id = doc
            .select_first(".btn-read-online-issues")?
            .as_ref()
            .map(href)
            .transpose()?
            .unwrap_or_else(|| path.into());
        chapters.push(issue(path, &id, label)?);
    } else {
        publication.title = field(&doc, ".series-main h1")?.or(field(&doc, ".series-main h2")?);
        issues(&doc, path, &mut chapters)?;
        let pages = options(&doc, path)?;
        if pages.len() > 8 {
            return Err(LIMIT.into());
        }
        for key in pages.iter().skip(1) {
            issues(&document(&format!("{SITE}/{key}"))?, path, &mut chapters)?;
        }
        chapters.reverse();
    }
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}

fn reader_pages(doc: &Node, path: &str) -> ResultOf<Vec<String>> {
    let pages = options(doc, path)?;
    if !pages.is_empty() {
        return Ok(pages);
    }
    for el in doc.select("script")? {
        let html = el.outer_html();
        let Some((_, tail)) = html.split_once("new Paginator(") else {
            continue;
        };
        let args = tail
            .split_once(')')
            .ok_or(BAD)?
            .0
            .splitn(5, ',')
            .map(str::trim)
            .collect::<Vec<_>>();
        let [_, count, _, _, base] = args.as_slice() else {
            return Err(BAD.into());
        };
        let count = count.parse::<usize>().map_err(|_| BAD)?;
        if !(1..=1024).contains(&count) {
            return Err(LIMIT.into());
        }
        let root = base.trim_matches(['\'', '"']);
        return (1..=count)
            .map(|page| local_path(&format!("{root}{page}")))
            .collect();
    }
    Ok(vec![])
}

fn page_image(doc: &Node, path: &str) -> ResultOf<String> {
    picture(doc, ".image_online, #b_image, #image", path)?.ok_or_else(|| BAD.into())
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let current = id.to_owned();
    let doc = document(&format!("{SITE}/{id}"))?;
    let pages = reader_pages(&doc, id)?;
    if pages.is_empty() {
        return Ok(Images::Direct(vec![page_image(&doc, &current)?]));
    }
    if pages.len() > 1024 {
        return Err(LIMIT.into());
    }
    let mut seen = std::collections::BTreeSet::new();
    if pages.iter().any(|key| !seen.insert(key)) {
        return Err(BAD.into());
    }
    Ok(Images::Paged(
        pages.len(),
        Box::new(move |n| {
            let selected = pages.get(n.checked_sub(1).ok_or(BAD)?).ok_or(BAD)?;
            if selected == &current {
                return page_image(&doc, &current);
            }
            page_image(&document(&format!("{SITE}/{selected}"))?, selected)
        }),
    ))
}
