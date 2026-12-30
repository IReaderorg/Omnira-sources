use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sıralama",
    options: &[
        ("En Çok Okunan", "popular"),
        ("En Yeni", "latest"),
        ("Biten Seriler", "completed"),
        ("Eskiden Yeniye", "oldest"),
    ],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Türler",
    options: &[
        ("Tümü", ""),
        ("+18", "+18"),
        ("Aksiyon", "Aksiyon"),
        ("Cinsellik", "Cinsellik"),
        ("Drama", "Drama"),
        ("Kavga", "Kavga"),
        ("Manhwa", "Manhwa"),
        ("Romantik", "Romantik"),
        ("Smut", "Smut"),
        ("Tarih", "Tarih"),
        ("Yaoi", "Yaoi"),
        ("Yetişkin", "Yetişkin"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![SORT.definition(), GENRE.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/manga/")) {
        let slug = raw.split(['/', '?', '#']).next().ok_or(BAD)?;
        let path = format!("manga/{slug}");
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let genre = GENRE.selected(filters)?.unwrap_or("");
    let url = if !q.is_empty() {
        format!("{SITE}/search.php?q={}&page={n}", encode(q))
    } else if !genre.is_empty() {
        format!("{SITE}/genre.php?name={}&page={n}", encode(genre))
    } else if mode == "latest" {
        format!("{SITE}/latest.php?page={n}")
    } else {
        format!(
            "{SITE}/latest.php?page={n}&sort={}",
            SORT.selected(filters)?.unwrap_or("popular")
        )
    };
    let doc = document(&url)?;
    let mut books = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for card in doc.select(".recent-grid .recent-card")? {
        let Some(link) = card.select_first(".recent-card-body a:has(.recent-card-title)")? else {
            continue;
        };
        let Some(title) = field(&link, ".recent-card-title")? else {
            continue;
        };
        let Ok(path) = href(&link) else { continue };
        if validate(&path).is_err() || !seen.insert(path.clone()) {
            continue;
        }
        let thumbnail = card.select_first("img.recent-card-img")?.and_then(|img| {
            ["data-src", "src"]
                .into_iter()
                .find_map(|key| cover(img.attr(key).as_deref().map(str::trim)))
        });
        books.push(book(&path, &title, thumbnail.as_deref())?);
    }
    let has_next_page = doc
        .select("a.page-link")?
        .iter()
        .any(|a| a.text().contains("İleri"));
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut people = vec![];
    for row in doc.select("*:has(> div + *)")? {
        let values = row.select(":scope > *")?;
        for pair in values.windows(2) {
            if matches!(
                pair[0].text().trim().trim_end_matches(':'),
                "Yazar" | "Çizer"
            ) {
                people.push(pair[1].text());
            }
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "div.info-col h1")?.ok_or(BAD)?,
        author: (!people.is_empty()).then(|| people.join(", ")),
        status: field(&doc, ".status-badge")?,
        description: field(&doc, "div.info-col .manga-summary-box")?,
        genres: doc
            .select("a[href*='genre.php'] span")?
            .iter()
            .map(|a| a.text())
            .collect(),
        cover_url: cover(attr(&doc, "img.manga-cover-big", "src")?.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        let mut dates = vec![];
        for link in doc.select("#chapterList a.chapter-grid-item-new")? {
            let spans = link.select("div > span")?;
            let title = spans.first().ok_or(BAD)?.text();
            chapters.push(chapter(path, &href(&link)?, &title, None)?);
            dates.push(
                spans
                    .get(1..)
                    .and_then(|rest| rest.last())
                    .map(|s| s.text())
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
    linked_images(
        id,
        "img:is([alt*='Manga Sayfası'], [alt*='Resmi']):is([data-src], [data-lazy-src], [src])",
        &["data-src", "data-lazy-src", "src"],
        true,
    )
}
