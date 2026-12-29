use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const TYPE: Select<'static> = Select {
    id: "type",
    label: "ค้นหาตาม",
    options: &[
        ("ทั้งหมด", ""),
        ("ชื่อเรื่อง", "title"),
        ("ผู้แต่ง", "author"),
        ("แท็ก", "tag"),
        ("เกี่ยวข้อง", ""),
        ("ใหม่สุด", "newest"),
        ("ยอดนิยม", "popular"),
        ("ยอดนิยม", "popular"),
        ("อัพเดทล่าสุด", "latest"),
        ("คะแนนสูงสุด", "rating"),
        ("A-Z", "a-z"),
        ("ทั้งหมด", ""),
        ("กำลังอัพเดท", "ongoing"),
        ("จบแล้ว", "completed"),
    ],
};
const SEARCHSORT: Select<'static> = Select {
    id: "searchsort",
    label: "เรียงผลการค้นหา",
    options: &[
        ("เกี่ยวข้อง", ""),
        ("ใหม่สุด", "newest"),
        ("ยอดนิยม", "popular"),
        ("ยอดนิยม", "popular"),
        ("อัพเดทล่าสุด", "latest"),
        ("คะแนนสูงสุด", "rating"),
        ("A-Z", "a-z"),
        ("ทั้งหมด", ""),
        ("กำลังอัพเดท", "ongoing"),
        ("จบแล้ว", "completed"),
    ],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "จัดเรียง",
    options: &[
        ("ยอดนิยม", "popular"),
        ("อัพเดทล่าสุด", "latest"),
        ("คะแนนสูงสุด", "rating"),
        ("A-Z", "a-z"),
        ("ทั้งหมด", ""),
        ("กำลังอัพเดท", "ongoing"),
        ("จบแล้ว", "completed"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "สถานะ",
    options: &[
        ("ทั้งหมด", ""),
        ("กำลังอัพเดท", "ongoing"),
        ("จบแล้ว", "completed"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        TYPE.definition(),
        SEARCHSORT.definition(),
        SORT.definition(),
        STATUS.definition(),
        FilterDef::Text {
            id: "genres".into(),
            label: "หมวดหมู่".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

fn browse(filters: &[FilterValue]) -> ResultOf<String> {
    let mut url = String::from("manga?");
    if let Some(status) = STATUS.selected(filters)?.filter(|s| !s.is_empty()) {
        url.push_str(&format!("status={status}&"));
    }
    let names = filter_text(filters, "genres");
    if !names.is_empty() {
        let doc = document(&format!("{SITE}/manga"))?;
        let options = doc.select(r#"input[wire\:model\.live="selectedGenres"]"#)?;
        for id in names.split(',').map(str::trim) {
            if id.is_empty()
                || !options
                    .iter()
                    .any(|v| v.attr("value").as_deref() == Some(id))
            {
                return Err(UNSUPPORTED.into());
            }
            url.push_str(&format!("genres%5B%5D={}&", encode(id)));
        }
    }
    url.push_str(&format!(
        "sort={}&",
        SORT.selected(filters)?.unwrap_or("popular")
    ));
    Ok(url)
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/manga/")) {
        let path = format!("manga/{}", raw.split(['/', '?']).next().ok_or(DENIED)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let route = match mode {
        "popular" => "manga?sort=popular&".to_owned(),
        "latest" => "latest?".to_owned(),
        _ if q.is_empty() => browse(filters)?,
        _ => {
            let mut route = format!("search?q={}&", encode(q));
            for (id, def) in [("type", TYPE), ("sort", SEARCHSORT)] {
                if let Some(value) = def.selected(filters)?.filter(|s| !s.is_empty()) {
                    route.push_str(&format!("{id}={value}&"));
                }
            }
            route
        }
    };
    let doc = document(&format!("{SITE}/{route}page={n}"))?;
    let mut books = vec![];
    for card in doc.select("article.manga-card")? {
        let path = href(&card.select_first("a[href]")?.ok_or(BAD)?)?;
        validate(&path)?;
        let img = card.select_first("img")?.ok_or(BAD)?;
        books.push(book(
            &path,
            &img.attr("alt").ok_or(BAD)?,
            img.attr("src").as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select_first("a[rel='next']")?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut author = None;
    for script in doc.select("script[type='application/ld+json']")? {
        let raw = script.outer_html();
        if !raw.contains("\"ComicSeries\"") {
            continue;
        }
        let body = raw
            .split_once('>')
            .ok_or(BAD)?
            .1
            .rsplit_once("</script>")
            .ok_or(BAD)?
            .0;
        let row: Value = serde_json::from_str(body).map_err(|_| BAD)?;
        author = row["author"]["name"]
            .as_str()
            .filter(|s| *s != "Unknown")
            .map(str::to_string);
        break;
    }
    let mut genres = doc.select("aside a[href*='/genre/']")?;
    genres.sort_by_key(|el| {
        !el.attr("href")
            .is_some_and(|s| matches!(s.rsplit('/').next(), Some("manga" | "manhua" | "manhwa")))
    });
    let mut status = None;
    for dl in doc.select("aside dl")? {
        if let Some(pos) = dl.select("dt")?.iter().position(|dt| dt.text() == "สถานะ") {
            status = dl.select("dt + dd")?.get(pos).map(Node::text);
            break;
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "article h1")?.ok_or(BAD)?,
        author,
        status,
        genres: genres.iter().map(Node::text).collect(),
        cover_url: cover(attr(&doc, "article figure img", "src")?.as_deref()),
        description: field(
            &doc,
            "article [x-data*='expanded'] > [class*='leading-relaxed']",
        )?,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let doc = document(&format!("{SITE}/{path}"))?;
    crate::index::reversed(path, n, &doc, "a[href*='page=']", "href", |path, doc| {
        let mut chapters = vec![];
        for link in doc.select("a.chapter-card-link[data-chapter-number]")? {
            let number = link
                .attr("data-chapter-number")
                .and_then(|s| s.parse().ok());
            chapters.push(chapter(
                path,
                &href(&link)?,
                &field(&link, "h4")?.ok_or(BAD)?,
                number,
            )?);
        }
        Ok(chapters)
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, ".reader-protected img[src]", &["src"], false)
}
