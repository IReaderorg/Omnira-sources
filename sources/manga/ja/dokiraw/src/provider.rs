use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Genre",
    options: &[
        ("Genre", "Genre"),
        ("All", ""),
        ("フルカラー", "フルカラー"),
        ("Ecchi", "Ecchi"),
        ("エロい", "エロい"),
        ("コメディ", "コメディ"),
        ("ロマンス", "ロマンス"),
        ("アクション", "アクション"),
        ("スポーツ", "スポーツ"),
        ("ファンタジー", "ファンタジー"),
        ("SF", "SF"),
        ("異世界", "異世界"),
        ("心理的", "心理的"),
        ("青年", "青年"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![GENRE.definition()]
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
    let url = match mode {
        "popular" => format!("{SITE}/hot?page={n}"),
        "latest" => format!("{SITE}/search/manga?status=-1&sort=15&page={n}"),
        _ => {
            let mut params = String::new();
            if !q.is_empty() {
                params.push_str(&format!("keyword={}&", encode(q)));
            }
            if let Some(g) = GENRE.selected(filters)?.filter(|g| !g.is_empty()) {
                params.push_str(&format!("genre={}&", encode(g)));
            }
            format!("{SITE}/search/manga?{params}page={n}")
        }
    };
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select("div[class*=manga-item_item]")? {
        let Some(link) = card.select_first("a")? else {
            continue;
        };
        let path = href(&link)?;
        validate(&path)?;
        let title = field(&card, "h3")?.ok_or(BAD)?;
        let thumbnail = attr(&card, "img", "data-original")?;
        books.push(book(&path, &title, thumbnail.as_deref())?);
    }
    let has_next_page = books.len() == if mode == "popular" { 36 } else { 20 };
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut genres = vec![];
    let mut lines = vec![];
    for row in doc.select("tr")? {
        if row.text().contains("ジャンル") {
            genres.extend(row.select("a[href*=genre]")?.iter().map(Node::text));
        } else if row.text().contains("代替名") {
            lines.extend(field(&row, "td:last-child")?);
        }
    }
    lines.extend(doc.select("div.work-break p")?.last().map(Node::text));
    Ok(BookDetails {
        key,
        title: field(&doc, "div[class*=manga-detail_boxInfo] h1")?.ok_or(BAD)?,
        author: None,
        status: field(&doc, "div[class*=manga-detail_boxInfo] > div")?,
        genres,
        cover_url: cover(attr(&doc, "img[src*=cover]", "src")?.as_deref()),
        description: (!lines.is_empty()).then(|| lines.join("\n\n")),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    crate::cards::index(path, n, "a:has(div[class*=manga-detail_chapter])", |a| {
        field(a, "span")?.ok_or_else(|| BAD.into())
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, "div.page-chapter img", &["data-cdn"], false)
}
