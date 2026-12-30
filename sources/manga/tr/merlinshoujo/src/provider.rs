use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const NK_SORT: Select<'static> = Select {
    id: "nk_sort",
    label: "Sıralama",
    options: &[
        ("Son Güncellenen", "updated"),
        ("Yeni Eklenen", "newest"),
        ("İlk Eklenen", "oldest"),
        ("Ad: A-Z", "az"),
        ("Ad: Z-A", "za"),
        ("En Yüksek Puan", "score"),
        ("En Çok Okunan", "popular"),
    ],
};
const NK_PORTAL: Select<'static> = Select {
    id: "nk_portal",
    label: "Portal",
    options: &[("Tümü", "all"), ("Shounen", "495"), ("Shoujo", "496")],
};
const NK_STATUS: Select<'static> = Select {
    id: "nk_status",
    label: "Durum",
    options: &[
        ("Tümü", ""),
        ("Devam ediyor", "Ongoing"),
        ("Ara verildi", "Hiatus"),
        ("Bırakıldı", "Dropped"),
        ("Askıya alındı", "Suspended"),
        ("Yazar arası", "Author Hiatus"),
        ("Yakında başlayacak", "Coming Soon"),
        ("Sezon finali", "Season End"),
        ("Final", "Completed"),
    ],
};
const NK_FORMAT: Select<'static> = Select {
    id: "nk_format",
    label: "Format",
    options: &[
        ("Tümü", ""),
        ("Manga", "Manga"),
        ("Manhwa", "Manhwa"),
        ("Manhua", "Manhua"),
        ("Comic", "Comic"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        NK_SORT.definition(),
        NK_PORTAL.definition(),
        NK_STATUS.definition(),
        NK_FORMAT.definition(),
        FilterDef::Text {
            id: "genres".into(),
            label: "Türler".into(),
        },
    ]
}

fn poster(doc: &Node, selector: &str) -> ResultOf<Option<String>> {
    let Some(img) = doc.select_first(selector)? else {
        return Ok(None);
    };
    // Full-sized originals may be unavailable. Prefer the largest eligible
    // cached copy, then fall back to this same card's direct image.
    if let Some(srcset) = img
        .attr("srcset")
        .filter(|s| !s.trim_start().starts_with("data:"))
        && let Some(url) = srcset
            .rsplit(',')
            .find_map(|candidate| cover(candidate.split_whitespace().next()))
    {
        return Ok(Some(url));
    }
    Ok(cover(img.attr("src").as_deref()))
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with(&format!("{SITE}/")) {
        let mut path = local_path(q)?;
        if !path.starts_with("manga/") {
            let doc = document(&format!("{SITE}/{path}"))?;
            path = href(&doc.select_first("a.nk-reader-series")?.ok_or(BAD)?)?;
        }
        validate(&path)?;
        return Ok(one_book(details(&format!(
            "{}/",
            path.trim_end_matches('/')
        ))?));
    }
    let suffix = if n > 1 {
        format!("page/{n}/")
    } else {
        String::new()
    };
    let portal = NK_PORTAL.selected(filters)?.unwrap_or("all");
    let mut url = format!("{SITE}/manga/{suffix}?nk_portal={portal}");
    if !q.is_empty() {
        url.push_str(&format!("&nk_q={}", encode(q.trim())));
    }
    let sort = if mode == "popular" {
        "popular"
    } else {
        NK_SORT.selected(filters)?.unwrap_or("updated")
    };
    url.push_str(&format!("&nk_sort={sort}"));
    for opt in [NK_STATUS, NK_FORMAT] {
        if let Some(value) = opt.selected(filters)?.filter(|s| !s.is_empty()) {
            url.push_str(&format!("&{}={}", opt.id, encode(value)));
        }
    }
    let genres = filter_text(filters, "genres");
    if !genres.is_empty() {
        let doc = document(&format!("{SITE}/manga/"))?;
        let labels = doc.select("label:has(input[name^=nk_genres])")?;
        for (i, term) in genres.split(',').map(str::trim).enumerate() {
            let el = labels
                .iter()
                .find(|a| a.text().trim() == term)
                .ok_or(UNSUPPORTED)?;
            let id = attr(el, "input", "value")?.ok_or(BAD)?;
            url.push_str(&format!("&nk_genres%5B{i}%5D={}", encode(&id)));
        }
    }
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select(".nk-catalog-card")? {
        if field(&card, ".nk-catalog-format")?.as_deref() == Some("Novel") {
            continue;
        }
        let path = href(&card.select_first("a")?.ok_or(BAD)?)?;
        validate(&path)?;
        books.push(book(
            &path,
            &field(&card, "h3, strong")?.ok_or(BAD)?,
            poster(&card, "img")?.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select_first("a[aria-label='Sonraki sayfa']")?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut people = vec![];
    let mut status = None;
    let mut genres = vec![];
    for row in doc.select(".nk-series-facts, .nk-series-facts *:has(> span + b)")? {
        let children = row.select(":scope > *")?;
        for pair in children.windows(2) {
            let label = pair[0].text();
            let value = pair[1].text();
            if label.contains("Format") {
                if value == "Novel" {
                    return Err(UNSUPPORTED.into());
                }
                genres.push(value);
            } else if label.contains("Yazar") || label.contains("Çizer") {
                people.push(value);
            } else if label.contains("Durum") {
                status = Some(value);
            }
        }
    }
    for a in doc.select(".nk-genres a")? {
        if !genres.contains(&a.text()) {
            genres.push(a.text());
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "h1")?.ok_or(BAD)?,
        status,
        genres,
        author: (!people.is_empty()).then(|| people.join(", ")),
        description: field(&doc, ".nk-series-desc")?,
        cover_url: poster(&doc, "img.nk-series-poster")?,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        let mut dates = vec![];
        for link in doc.select("a[data-sr-chapter]")? {
            let title = field(&link, "strong")?.ok_or(BAD)?;
            chapters.push(chapter(path, &href(&link)?, &title, None)?);
            dates.push(
                field(&link, "time")?
                    .as_deref()
                    .and_then(day_first)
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

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, "[data-image-reader] img", &["src"], false)
}
