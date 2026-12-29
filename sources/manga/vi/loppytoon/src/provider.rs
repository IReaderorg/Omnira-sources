use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sắp xếp theo",
    options: &[("Mới nhất", "newest"), ("Xem nhiều nhất", "views")],
};
const EXCLUDE_ADULT: Select<'static> = Select {
    id: "exclude_adult",
    label: "Loại trừ 19+",
    options: &[("Tất cả", ""), ("Có", "1")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        EXCLUDE_ADULT.definition(),
        FilterDef::Text {
            id: "genres".into(),
            label: "Thể loại (ID)".into(),
        },
    ]
}

fn novel(path: &str) -> bool {
    path.trim_end_matches('/')
        .split('-')
        .any(|part| part.eq_ignore_ascii_case("novel"))
}

pub fn validate(path: &str) -> ResultOf<()> {
    if novel(path) {
        return Err(UNSUPPORTED.into());
    }
    work_path(path, "truyen/")
}

fn normalize(src: &str) -> String {
    if let Some((_, nested)) = src
        .strip_prefix("https://")
        .and_then(|s| s.split_once("https://"))
    {
        return format!("https://{nested}");
    }
    src.to_owned()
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
    let mut books = vec![];
    if !q.is_empty() {
        let response = xhr_json(&format!("{SITE}/api/search-story?keyword={}", encode(q)))?;
        for item in array(&response)? {
            let path = format!("truyen/{}", required(&item["slug"])?);
            if novel(&path) {
                continue;
            }
            validate(&path)?;
            let src = item["cover"].as_str().map(|s| {
                if s.starts_with("http") {
                    normalize(s)
                } else {
                    normalize(&format!("{SITE}/storage/{s}"))
                }
            });
            books.push(book(&path, required(&item["title"])?, src.as_deref())?);
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let url = match mode {
        "popular" => format!("{SITE}/the-loai?type=1&sort=views&page={n}"),
        "latest" => format!("{SITE}/the-loai?page={n}"),
        _ => {
            let sort = SORT.selected(filters)?.unwrap_or("newest");
            let mut url = format!("{SITE}/the-loai?type=1&sort={sort}&page={n}");
            if EXCLUDE_ADULT.selected(filters)? == Some("1") {
                url.push_str("&exclude_adult=1");
            }
            let terms = filter_text(filters, "genres");
            if !terms.is_empty() {
                let filters = document(&format!("{SITE}/the-loai?type=1"))?;
                let mut ids = vec![];
                let chips = filters.select(".filter-table .frow .fchips .gchip[data-id]")?;
                for term in terms.split(',').map(str::trim) {
                    let chip = chips
                        .iter()
                        .find(|a| {
                            (a.text() == term || a.attr("data-id").as_deref() == Some(term))
                                && !a.text().eq_ignore_ascii_case("Light Novel")
                        })
                        .ok_or(UNSUPPORTED)?;
                    ids.push(chip.attr("data-id").ok_or(BAD)?);
                }
                url.push_str(&format!("&genres={}", encode(&ids.join(","))));
            }
            url
        }
    };
    let doc = document(&url)?;
    for card in doc.select("div.story-result-item, div.comic-item")? {
        let Some(link) = card.select_first("a[href]")? else {
            continue;
        };
        let path = href(&link)?;
        if novel(&path) {
            continue;
        }
        validate(&path)?;
        let Some(title) =
            field(&card, "a.story-result-title, h3.comic-title")?.or(attr(&card, "img", "alt")?)
        else {
            continue;
        };
        let src = attr(&card, "img", "src")?.as_deref().map(normalize);
        books.push(book(&path, &title, src.as_deref())?);
    }
    let has_next_page = doc
        .select_first("a[rel=next], a[aria-label*='Next']")?
        .is_some()
        || doc.select("a")?.iter().any(|a| a.text().contains("Next »"));
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut author = None;
    let mut status = None;
    for row in doc.select(".info-row, *:has(> span.meta-label)")? {
        let label = field(&row, ".info-label, span.meta-label")?.unwrap_or_default();
        let value = field(&row, ".info-value, span.meta-label + *")?;
        if label.contains("Tác giả") {
            author = value;
        } else if label.contains("Tình trạng") {
            status = value;
        }
    }
    let mut genres = vec![];
    for a in doc.select("a[href*='/the-loai/'], .manga-tags a.tag")? {
        let tag = a.text().trim_start_matches('#').trim().to_owned();
        if !tag.is_empty() && !genres.contains(&tag) {
            genres.push(tag);
        }
    }
    let src = attr(
        &doc,
        ".info-cover img.main-img, .info-cover img:not(.blur-bg), img.cover-image",
        "src",
    )?;
    Ok(BookDetails {
        key,
        title: field(&doc, "div.info-title h2, h1.manga-title")?
            .or(field(&doc, "div.info-title")?)
            .ok_or(BAD)?,
        author,
        status,
        genres,
        description: field(&doc, "div.description, #desc, div.manga-description")?,
        cover_url: cover(src.as_deref().map(normalize).as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let slug = path
        .trim_end_matches('/')
        .strip_prefix("truyen/")
        .ok_or(DENIED)?;
    let mut doc = document(&format!("{SITE}/{path}"))?;
    let mut more = doc
        .select_first("button.load-more-btn, .load-more")?
        .is_some();
    let mut offset = 0;
    let mut chapters = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for page in 1..=n {
        let start = offset;
        for row in doc.select("li.chapter-item, li.episode-item, a.chapter-item")? {
            let a = if row.attr("href").is_some() {
                row
            } else if let Some(el) = row.select_first("div.episode-title a, a[href]")? {
                el
            } else {
                continue;
            };
            let id = href(&a)?;
            offset += 1;
            if seen.insert(id.clone()) && page == n {
                let name = field(&a, "h3")?.unwrap_or_else(|| a.text());
                chapters.push(chapter(path, &id, &name, None)?);
            }
        }
        more &= offset > start;
        if !more || page == n {
            break;
        }
        let response = xhr_json(&format!(
            "{SITE}/load-more-chapters?slug={}&offset={offset}&sortByPosition=desc",
            encode(slug)
        ))?;
        more = response["has_more"] == true;
        doc = Node::parse(response["html"].as_str().ok_or(BAD)?)?;
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: more,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, "img.manga-image", &["src", "data-src"], false)
}
