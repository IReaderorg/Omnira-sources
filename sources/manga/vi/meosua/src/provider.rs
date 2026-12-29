use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;

pub fn filters() -> Vec<FilterDef> {
    vec![FilterDef::Text {
        id: "genre".into(),
        label: "Thể loại".into(),
    }]
}

fn src(img: &Node) -> Option<String> {
    ["data-src", "data-lazy-src", "src"]
        .iter()
        .find_map(|key| img.attr(key).filter(|s| !s.is_empty()))
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "truyen/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/truyen/")) {
        let path = format!(
            "truyen/{}",
            raw.split(['/', '?', '#']).next().ok_or(DENIED)?
        );
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/")) {
        let id = local_path(&format!("/{raw}"))?;
        let doc = document(&format!("{SITE}/{id}"))?;
        if doc.select_first("#view-chapter")?.is_none() {
            return Err(BAD.into());
        }
        let path = href(&doc.select_first("a[href*='/truyen/']")?.ok_or(BAD)?)?;
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let genre = filter_text(filters, "genre");
    let url = if !q.is_empty() {
        format!("{SITE}/?s={}", encode(q))
    } else if mode == "popular" {
        format!("{SITE}/xem-nhieu-nhat/?trang={n}")
    } else if !genre.is_empty() {
        let genres = document(&format!("{SITE}/the-loai/"))?;
        let a = genres
            .select("a.uk-button[href*='/the-loai/']:not(.uk-disabled)")?
            .into_iter()
            .find(|a| a.text() == genre)
            .ok_or(UNSUPPORTED)?;
        let path = href(&a)?;
        work_path(&path, "the-loai/")?;
        format!("{SITE}/{path}?trang={n}")
    } else {
        format!("{SITE}/truyen-moi-cap-nhat/?trang={n}")
    };
    let doc = document(&url)?;
    let mut books = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for card in doc.select("article.uk-panel.uk-margin-small-bottom")? {
        let Some(a) = card.select_first("h3 a[href*='/truyen/']")? else {
            continue;
        };
        let path = href(&a)?;
        validate(&path)?;
        if !seen.insert(path.clone()) {
            continue;
        }
        let poster = card.select_first("img")?.as_ref().and_then(src);
        books.push(book(&path, &a.text(), poster.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: q.is_empty()
            && doc
                .select_first(".uk-pagination [uk-pagination-next]")?
                .is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut description = field(&doc, ".tab-story .hide-long-text p")?;
    if description.is_none() {
        for row in doc.select(".tab-story *:has(> h3 + p), .tab-story")? {
            if field(&row, "h3")?.is_some_and(|s| s.contains("Tóm tắt")) {
                description = field(&row, "h3 + p")?;
                break;
            }
        }
    }
    Ok(BookDetails {
        key, title: field(&doc, "h2#category-title, section#single-block h2, #single-block h2.uk-margin-remove-top, h2.uk-margin-remove-top")?.ok_or(BAD)?,
        cover_url: cover(attr(&doc, ".single-thumb img", "src")?.as_deref()),
        author: None, status: field(&doc, ".tab-story *:has(> [uk-icon='icon: file-edit'])")?, description,
        genres: doc.select(".tab-story a[href*='/the-loai/']")?.iter().map(|a| a.text()).collect(),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let suffix = if n > 1 {
        format!("?trang={n}")
    } else {
        String::new()
    };
    let doc = document(&format!("{SITE}/{path}{suffix}"))?;
    let mut chapters = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for row in
        doc.select("#chapter-list-tab .chapter-item, .tab-story .chapter-list .chapter-item")?
    {
        if row
            .select_first("[uk-icon='icon: lock'], .uk-text-danger[uk-icon]")?
            .is_some()
        {
            continue;
        }
        let Some(a) = row.select_first("a.uk-link-toggle")? else {
            continue;
        };
        let id = href(&a)?;
        if seen.insert(id.clone()) {
            chapters.push(chapter(path, &id, &field(&a, "h4")?.ok_or(BAD)?, None)?);
        }
    }
    let has_next_page = doc
        .select("#chapter-list-tab .uk-pagination a[href*='?trang=']")?
        .iter()
        .any(|a| {
            a.attr("href").is_some_and(|s| {
                s.split_once("?trang=")
                    .and_then(|(_, p)| p.split(['&', '#']).next()?.parse::<u32>().ok())
                    .is_some_and(|p| p > n)
            })
        });
    Ok(ChapterPage {
        chapters,
        has_next_page,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{id}"))?;
    if doc
        .select_first(
            "#view-chapter .lock-card, #view-chapter #unlock-chapter, #view-chapter #xu-lock",
        )?
        .is_some()
    {
        return Err(DENIED.into());
    }
    let mut imgs = doc.select("#view-chapter .chapter-content img")?;
    if imgs.is_empty() {
        imgs = doc.select(".chapter-content img, .view-comic img")?;
    }
    let urls = imgs
        .iter()
        .filter_map(src)
        .map(|s| image(SITE, &s))
        .collect::<ResultOf<Vec<_>>>()?;
    Ok(Images::Direct(urls))
}
