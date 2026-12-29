use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const TIPE: Select<'static> = Select {
    id: "tipe",
    label: "Tipe Komik",
    options: &[
        ("Semua", ""),
        ("Manga", "manga"),
        ("Manhwa", "manhwa"),
        ("Manhua", "manhua"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("Semua", ""),
        ("Ongoing (Berjalan)", "ongoing"),
        ("Completed (Tamat)", "end"),
    ],
};
const ORDERBY: Select<'static> = Select {
    id: "orderby",
    label: "Order",
    options: &[
        ("Default", ""),
        ("Chapter Terbaru", "modified"),
        ("Komik Terbaru", "date"),
        ("Acak", "rand"),
    ],
};
const HURUF: Select<'static> = Select {
    id: "huruf",
    label: "Huruf Awalan",
    options: &[
        ("Semua", ""),
        ("#", "%23"),
        ("A", "A"),
        ("B", "B"),
        ("C", "C"),
        ("D", "D"),
        ("E", "E"),
        ("F", "F"),
        ("G", "G"),
        ("H", "H"),
        ("I", "I"),
        ("J", "J"),
        ("K", "K"),
        ("L", "L"),
        ("M", "M"),
        ("N", "N"),
        ("O", "O"),
        ("P", "P"),
        ("Q", "Q"),
        ("R", "R"),
        ("S", "S"),
        ("T", "T"),
        ("U", "U"),
        ("V", "V"),
        ("W", "W"),
        ("X", "X"),
        ("Y", "Y"),
        ("Z", "Z"),
    ],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Genre",
    options: &[
        ("Semua", ""),
        ("Action", "action"),
        ("Adventure", "adventure"),
        ("Boys' Love", "boys'-love"),
        ("Comedy", "comedy"),
        ("Crime", "crime"),
        ("Drama", "drama"),
        ("Ecchi", "ecchi"),
        ("Fantasy", "fantasy"),
        ("Girls' Love", "girls'-love"),
        ("Harem", "harem"),
        ("Historical", "historical"),
        ("Horror", "horror"),
        ("Isekai", "isekai"),
        ("Josei", "josei"),
        ("Magical Girls", "magical-girls"),
        ("Martial Arts", "martial-arts"),
        ("Mecha", "mecha"),
        ("Medical", "medical"),
        ("Music", "music"),
        ("Mystery", "mystery"),
        ("Philosophical", "philosophical"),
        ("Psychological", "psychological"),
        ("Romance", "romance"),
        ("School Life", "school-life"),
        ("Sci-Fi", "sci-fi"),
        ("Seinen", "seinen"),
        ("Shoujo", "shoujo"),
        ("Shoujo Ai", "shoujo-ai"),
        ("Shounen", "shounen"),
        ("Shounen Ai", "shounen-ai"),
        ("Slice of Life", "slice-of-life"),
        ("Sports", "sports"),
        ("Superhero", "superhero"),
        ("Supernatural", "supernatural"),
        ("Thriller", "thriller"),
        ("Tragedy", "tragedy"),
        ("Wuxia", "wuxia"),
        ("Yuri", "yuri"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        TIPE.definition(),
        STATUS.definition(),
        ORDERBY.definition(),
        HURUF.definition(),
        GENRE.definition(),
    ]
}

const API: &str = "https://api.ryukomik.com";
const SOURCES: [&str; 5] = ["project", "komiku", "kiryuu", "komikid", "josei"];

pub fn validate(path: &str) -> ResultOf<()> {
    let (src, slug) = path
        .strip_prefix("komik/")
        .and_then(|s| s.split_once('/'))
        .ok_or(DENIED)?;
    if !SOURCES.contains(&src) || slug.is_empty() {
        return Err(DENIED.into());
    }
    work_path(path, &format!("komik/{src}/"))
}

fn list(v: &Value, source: &str, books: &mut Vec<BookItem>) -> ResultOf<()> {
    for row in array(&v["data"])? {
        let Some(title) = row["title"].as_str().filter(|s| !s.is_empty()) else {
            continue;
        };
        let Some(slug) = ["slug", "detail_link", "link"].iter().find_map(|k| {
            row[*k]
                .as_str()?
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .filter(|s| !s.is_empty())
        }) else {
            continue;
        };
        let src = row["source"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(source);
        let path = format!("komik/{src}/{slug}");
        if validate(&path).is_err() {
            continue;
        }
        let thumb = row["image"].as_str().or(row["cover_url"].as_str());
        let item = book(&path, title, thumb)?;
        if !books.iter().any(|b| b.key == item.key) {
            books.push(item);
        }
    }
    Ok(())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with(&format!("{SITE}/komik/")) {
        let path = local_path(q)?;
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut books = vec![];
    if !q.is_empty() {
        let mut success = false;
        let mut error = None;
        for source in SOURCES {
            let base = if source == "project" {
                format!("{SITE}/api")
            } else {
                API.to_owned()
            };
            let url = format!("{base}/{source}/search?q={}", encode(q));
            match xhr_json(&url).and_then(|v| list(&v, source, &mut books)) {
                Ok(()) => success = true,
                Err(e) => error = Some(e),
            }
        }
        if !success && let Some(e) = error {
            return Err(e);
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let genre = GENRE.selected(filters)?.unwrap_or("");
    if mode == "latest" || !genre.is_empty() {
        let url = if mode == "latest" {
            format!("{SITE}/")
        } else {
            format!("{SITE}/genre/{}", encode(genre))
        };
        let doc = document(&url)?;
        let mut seen = std::collections::BTreeSet::new();
        for card in doc.select("a.rk-cover-card[href^='/komik/']")? {
            let path = href(&card)?;
            if validate(&path).is_err() || !seen.insert(path.clone()) {
                continue;
            }
            let Some(title) = attr(&card, "img", "alt")?.or(field(&card, "p")?) else {
                continue;
            };
            books.push(book(&path, &title, attr(&card, "img", "src")?.as_deref())?);
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let mut url = format!("{API}/komiku/list?page={n}");
    for option in [TIPE, ORDERBY, HURUF, STATUS] {
        if let Some(v) = option.selected(filters)?.filter(|s| !s.is_empty()) {
            url.push_str(&format!("&{}={}", option.id, encode(v)));
        }
    }
    let result = xhr_json(&url)?;
    list(&result, "komiku", &mut books)?;
    let meta = &result["meta"];
    let has_next_page =
        meta["currentPage"].as_u64().unwrap_or(1) < meta["totalPages"].as_u64().unwrap_or(1);
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut genres: Vec<_> = field(&doc, "span.rk-chip")?.into_iter().collect();
    for a in doc.select("a[href*='/genre/']")? {
        let label = a.text();
        if !label.is_empty() && !genres.contains(&label) {
            genres.push(label);
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "h1")?.ok_or(BAD)?,
        genres,
        author: field(&doc, "div.rk-shell span.text-white\\/60.truncate")?.filter(|s| s != "-"),
        cover_url: cover(
            attr(
                &doc,
                "div.rk-shell img[alt=Poster], div.rk-shell div.flex-shrink-0 img",
                "src",
            )?
            .as_deref(),
        ),
        status: field(&doc, "div.rk-shell div.flex.gap-3 span:last-child")?,
        description: field(&doc, "p.text-sm.leading-relaxed.text-white\\/70")?,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    crate::cards::index(path, n, "a[href*='/chapter/']", |a| {
        Ok(field(a, "span.text-\\[13px\\], span.font-medium")?
            .or(field(a, "div > div > span")?)
            .unwrap_or_else(|| a.text()))
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let text = fetch(&format!("{SITE}/{id}"), false)?;
    for marker in [r#""images""#, r#"\"images\""#] {
        for (i, m) in text.match_indices(marker) {
            let tail = &text[i + m.len()..];
            let Some(raw) = tail
                .trim_start()
                .strip_prefix(':')
                .map(str::trim_start)
                .filter(|s| s.starts_with('['))
            else {
                continue;
            };
            let Some((body, _)) = raw.split_once(']') else {
                continue;
            };
            let mut json = format!("{body}]");
            if marker.starts_with('\\') {
                json = json.replace("\\\"", "\"").replace("\\\\", "\\");
            }
            if let Ok(pages) = serde_json::from_str::<Vec<String>>(&json) {
                let urls = pages
                    .iter()
                    .map(|s| image(SITE, s))
                    .collect::<ResultOf<Vec<_>>>()?;
                return Ok(Images::Direct(urls));
            }
        }
    }
    Err(BAD.into())
}
