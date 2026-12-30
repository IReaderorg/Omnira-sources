use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const KIND: Select<'static> = Select {
    id: "kind",
    label: "Tür",
    options: &[
        ("Tümü", ""),
        ("Manga", "mangalar"),
        ("Webtoon", "browse-webtoons"),
    ],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Türler",
    options: &[
        ("Tümü", ""),
        ("+18", "22"),
        ("Aksiyon", "1"),
        ("Aliens", "32"),
        ("Askeri", "29"),
        ("Bilim Kurgu", "7"),
        ("Büyü", "26"),
        ("Demons", "35"),
        ("Drama", "4"),
        ("Ecchi", "28"),
        ("FanMade", "37"),
        ("Fantastik", "5"),
        ("Fantezi", "34"),
        ("Gizem", "9"),
        ("Harem", "24"),
        ("Isekai", "19"),
        ("Josei", "18"),
        ("Komedi", "3"),
        ("Korku", "8"),
        ("Macera", "2"),
        ("Martial Arts", "36"),
        ("Monster", "31"),
        ("Okul Hayatı", "21"),
        ("One Shot", "25"),
        ("Psikolojik", "10"),
        ("Romantik", "6"),
        ("Seinen", "15"),
        ("Shoujo", "17"),
        ("Shounen", "16"),
        ("Slice of Life", "11"),
        ("Spor", "12"),
        ("Suç", "27"),
        ("Supernatural", "13"),
        ("Tarihi", "20"),
        ("Thriller", "14"),
        ("Vampir", "30"),
        ("War", "23"),
        ("Western", "33"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Durum",
    options: &[
        ("Tümü", ""),
        ("Devam Ediyor", "ongoing"),
        ("Tamamlandı", "completed"),
        ("Ara Verildi", "hiatus"),
    ],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sırala",
    options: &[
        ("En Yeni", "latest"),
        ("En Popüler", "popular"),
        ("En Yüksek Puan", "rating"),
        ("Son Güncellenen", "updated"),
        ("A-Z", "title"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        KIND.definition(),
        GENRE.definition(),
        STATUS.definition(),
        SORT.definition(),
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(
        path,
        if path.starts_with("webtoon/") {
            "webtoon/"
        } else {
            "manga/"
        },
    )
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with(&format!("{SITE}/")) {
        let path = local_path(q)?;
        let (prefix, rest) = path.split_once('/').ok_or(DENIED)?;
        let slug = rest.split('/').next().ok_or(DENIED)?;
        let path = match prefix {
            "manga" | "webtoon" => format!("{prefix}/{slug}"),
            "oku-webtoon" => format!("webtoon/{slug}"),
            "oku" => {
                let series = if rest.contains('/') {
                    slug
                } else {
                    slug.rsplit_once("-bolum-").map_or(slug, |p| p.0)
                };
                format!("manga/{series}")
            }
            _ => return Err(UNSUPPORTED.into()),
        };
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let selected = KIND.selected(filters)?.unwrap_or("");
    let sort = if mode == "latest" {
        "updated"
    } else {
        SORT.selected(filters)?.unwrap_or("popular")
    };
    let mut params = String::new();
    if !q.is_empty() {
        params.push_str(&format!("search={}&", encode(q)));
    }
    for opt in [GENRE, STATUS] {
        if let Some(value) = opt.selected(filters)?.filter(|s| !s.is_empty()) {
            params.push_str(&format!("{}={}&", opt.id, encode(value)));
        }
    }
    let mut books = vec![];
    let mut has_next_page = false;
    let mut seen = std::collections::BTreeSet::new();
    for catalog in ["mangalar", "browse-webtoons"] {
        if !selected.is_empty() && catalog != selected {
            continue;
        }
        let doc = document(&format!("{SITE}/{catalog}?{params}sort={sort}&page={n}"))?;
        for card in doc.select("article.bw-card, article.result-card")? {
            let link = card.select_first("h3 a")?.ok_or(BAD)?;
            let path = href(&link)?;
            validate(&path)?;
            if seen.insert(path.clone()) {
                let art = card.select_first("img")?.and_then(|img| {
                    ["src", "data-src"]
                        .into_iter()
                        .find_map(|key| cover(img.attr(key).as_deref().map(str::trim)))
                });
                books.push(book(&path, &link.text(), art.as_deref())?);
            }
        }
        has_next_page |= doc
            .select_first(".bw-pagination .fa-chevron-right, .pagination .fa-chevron-right")?
            .is_some();
    }
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut people = vec![];
    for selector in [
        ".manga-meta-item:has(i.fa-pen)",
        ".manga-meta-item:has(i.fa-palette)",
    ] {
        if let Some(value) = field(&doc, selector)? {
            people.push(value);
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "h1.manga-title-minimal")?.ok_or(BAD)?,
        author: (!people.is_empty()).then(|| people.join(", ")),
        status: field(&doc, ".manga-meta-item:has(i.fa-info-circle)")?,
        genres: doc
            .select(".manga-genres-minimal a")?
            .iter()
            .map(|a| a.text())
            .collect(),
        description: field(&doc, ".manga-description-minimal")?,
        cover_url: cover(attr(&doc, ".manga-cover-minimal img", "src")?.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        let mut dates = vec![];
        // The site shows the first chapter first. Reverse complete rows so
        // keys, titles and dates stay together. Panel order is unchanged.
        for link in doc
            .select("#chaptersList a.chapter-item-minimal")?
            .into_iter()
            .rev()
        {
            let title = field(&link, "h4")?.ok_or(BAD)?;
            chapters.push(chapter(path, &href(&link)?, &title, None)?);
            dates.push(
                field(&link, ".chapter-meta-minimal span:has(.fa-calendar)")?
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
    linked_images(id, ".pages-container .reader-page img", &["src"], false)
}
