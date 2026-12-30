use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const ORDER: Select<'static> = Select {
    id: "order",
    label: "Sıralama",
    options: &[
        ("Popüler", "popular"),
        ("En Yeniler", "latest"),
        ("Puan", "rating"),
        ("A-Z", "title"),
        ("Z-A", "title-desc"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        ORDER.definition(),
        FilterDef::Text {
            id: "status".into(),
            label: "Durum".into(),
        },
        FilterDef::Text {
            id: "type".into(),
            label: "Tip".into(),
        },
        FilterDef::Text {
            id: "genre".into(),
            label: "Türler".into(),
        },
    ]
}

const STATUS: &[(&str, &str)] = &[
    ("Devam Ediyor", "Ongoing"),
    ("Tamamlandı", "Completed"),
    ("Ara Verildi", "Hiatus"),
    ("Bırakıldı", "Dropped"),
];
const TYPE: &[(&str, &str)] = &[
    ("Manga", "Manga"),
    ("Manhwa", "Manhwa"),
    ("Manhua", "Manhua"),
];
const GENRE: &[(&str, &str)] = &[
    ("Adaptasyon", "adaptasyon"),
    ("Aksiyon", "aksiyon"),
    ("Aşçılık", "ascilik"),
    ("Bilim Kurgu", "bilim-kurgu"),
    ("Doğaüstü", "dogaustu"),
    ("Dövüş Sanatları", "dovus-sanatlari"),
    ("Dram", "dram"),
    ("Drama", "drama"),
    ("Fantastik", "fantastik"),
    ("Gerilim", "gerilim"),
    ("Gizem", "gizem"),
    ("Hayatta Kalma", "hayatta-kalma"),
    ("Isekai", "isekai"),
    ("Josei", "josei"),
    ("Kesitler", "kesitler"),
    ("Kıyamet", "kiyamet"),
    ("Komedi", "komedi"),
    ("Korku", "korku"),
    ("Macera", "macera"),
    ("Manga", "manga"),
    ("Manhua", "manhua"),
    ("Manhwa", "manhwa"),
    ("Mecha", "mecha"),
    ("Medikal", "medikal"),
    ("Okul", "okul"),
    ("Okul Hayatı", "okul-hayati"),
    ("Oyun", "oyun"),
    ("Psikolojik", "psikolojik"),
    ("Reenkarnasyon", "reenkarnasyon"),
    ("Reenkarne", "reenkarne"),
    ("Romantik", "romantik"),
    ("Romantizm", "romantizm"),
    ("Seinen", "seinen"),
    ("Shoujo", "shoujo"),
    ("Shounen", "shounen"),
    ("Sistem", "sistem"),
    ("Slice of Life", "slice-of-life"),
    ("Spor", "spor"),
    ("Tarihi", "tarihi"),
    ("Trajedi", "trajedi"),
    ("Webtoon", "webtoon"),
    ("Yapay Zeka Çeviri", "yapay-zeka-ceviri"),
];

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manhwa/")
}

fn poster(node: &Node, selector: &str) -> ResultOf<Option<String>> {
    let Some(img) = node.select_first(selector)? else {
        return Ok(None);
    };
    Ok(["data-src", "src"]
        .into_iter()
        .find_map(|attr| cover(img.attr(attr).as_deref().map(str::trim))))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with(&format!("{SITE}/")) {
        let path = local_path(q)?;
        let raw = path.trim_end_matches('/');
        let slug = raw
            .strip_prefix("manhwa/")
            .or_else(|| raw.rsplit_once("-chapter-").map(|p| p.0))
            .ok_or(DENIED)?;
        let path = format!("manhwa/{slug}/");
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let page = if n > 1 {
        format!("page/{n}/")
    } else {
        String::new()
    };
    let order = if mode == "latest" || !q.is_empty() {
        "latest"
    } else {
        ORDER.selected(filters)?.unwrap_or("popular")
    };
    let mut url = format!("{SITE}/manhwa/{page}?order={order}");
    if !q.is_empty() {
        url.push_str(&format!("&s={}", encode(q.trim())));
    } else {
        for (key, options) in [("status", STATUS), ("type", TYPE), ("genre", GENRE)] {
            for term in filter_text(filters, key)
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                let (_, value) = options
                    .iter()
                    .find(|(label, v)| *label == term || *v == term)
                    .ok_or(UNSUPPORTED)?;
                url.push_str(&format!("&{key}%5B%5D={}", encode(value)));
            }
        }
    }
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select("article.manga-item")? {
        let a = card.select_first(".manga-title a")?.ok_or(BAD)?;
        let path = format!("{}/", href(&a)?.trim_end_matches('/'));
        validate(&path)?;
        books.push(book(
            &path,
            &a.text(),
            poster(&card, ".manga-thumb img")?.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select_first("a.next.page-numbers")?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut people = vec![];
    let mut status = None;
    for row in doc.select(".info-item")? {
        let label = field(&row, ".info-label")?.unwrap_or_default();
        let Some(value) = field(&row, ".info-value")?.filter(|s| s != "-") else {
            continue;
        };
        if label.contains("Yazar") || label.contains("Sanatçı") {
            people.push(value);
        } else if label.contains("Durum") {
            status = Some(value);
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "h1.manga-title-main")?.ok_or(BAD)?,
        status,
        author: (!people.is_empty()).then(|| people.join(", ")),
        genres: doc
            .select(".manga-genres a")?
            .iter()
            .map(|a| a.text())
            .collect(),
        description: field(&doc, ".synopsis-content")?,
        cover_url: poster(&doc, ".manga-cover-img")?,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if n != 1 {
        return Ok(ChapterPage {
            chapters: vec![],
            has_next_page: false,
        });
    }
    let slug = path
        .trim_end_matches('/')
        .strip_prefix("manhwa/")
        .ok_or(DENIED)?;
    let mut dates = vec![];
    let doc = document(&format!("{SITE}/{path}"))?;
    let mut seen = std::collections::BTreeSet::new();
    let mut chapters = vec![];
    for a in doc.select("a.chapter-box")? {
        let link = href(&a)?;
        let id = link.trim_end_matches('/');
        work_path(id, "")?;
        // Some pages include recommendations from other series in the same grid.
        if !matches!(id.rsplit_once("-chapter-"), Some((parent, number)) if parent == slug && !number.is_empty())
        {
            continue;
        }
        if seen.insert(id.to_string()) {
            dates.push(attr(&a, ".chapter-date", "data-time-iso")?.unwrap_or_default());
            let number = a.attr("data-chapter").and_then(|s| s.parse().ok());
            chapters.push(chapter(
                path,
                id,
                &field(&a, ".chapter-num")?.ok_or(BAD)?,
                number,
            )?);
        }
    }
    upload_dates(&mut chapters, &dates);
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(&format!("{id}/"), "#readerImages img", &["data-src"], false)
}
