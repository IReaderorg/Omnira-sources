use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Urutkan",
    options: &[
        ("Relevansi", "relevance"),
        ("Update terbaru", "modified"),
        ("Terbaru", "date"),
        ("Judul", "title"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        FilterDef::Text {
            id: "genre".into(),
            label: "Genre".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "series/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/series/")) {
        let path = format!("series/{}/", raw.split(['/', '?']).next().ok_or(BAD)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut books = vec![];
    if mode == "popular" {
        let doc = document(&format!("{SITE}/komik-populer/"))?;
        for a in doc.select(".grid a.card")? {
            let path = href(&a)?;
            validate(&path)?;
            books.push(book(
                &path,
                &field(&a, ".card-title")?.ok_or(BAD)?,
                attr(&a, "img", "src")?.as_deref(),
            )?);
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let mut url =
        format!("{SITE}/wp-json/wp/v2/komik_series?per_page=20&page={n}&_embed=wp%3Afeaturedmedia");
    if !q.is_empty() {
        url.push_str(&format!("&search={}", encode(q)));
    }
    let mut sort = SORT.selected(filters)?.unwrap_or("relevance");
    if mode == "latest" || (q.is_empty() && sort == "relevance") {
        sort = "modified";
    }
    let order = if sort == "title" { "asc" } else { "desc" };
    url.push_str(&format!("&orderby={sort}&order={order}"));
    let genre = filter_text(filters, "genre");
    if !genre.is_empty() {
        let data = xhr_json(&format!(
            "{SITE}/wp-json/wp/v2/genre?per_page=100&orderby=count&order=desc"
        ))?;
        let row = array(&data)?
            .iter()
            .find(|v| v["name"] == genre)
            .ok_or(UNSUPPORTED)?;
        url.push_str(&format!("&genre={}", row["id"].as_u64().ok_or(BAD)?));
    }
    let (rows, pages) = wordpress_posts(&url)?;
    for row in array(&rows)? {
        let path = local_path(required(&row["link"])?)?;
        validate(&path)?;
        let src = row["_embedded"]["wp:featuredmedia"][0]["source_url"].as_str();
        let title = Node::parse(required(&row["title"]["rendered"])?)?.text();
        books.push(book(&path, &title, src)?);
    }
    Ok(BookPage {
        books,
        has_next_page: n < pages,
    })
}

fn value(info: &Node, name: &str) -> ResultOf<Option<String>> {
    let Some(p) = info.select_first(".sinopsis p")? else {
        return Ok(None);
    };
    let raw = p.outer_html();
    for chunk in raw.split("<strong").skip(1) {
        let Some((strong, rest)) = chunk.split_once("</strong>") else {
            continue;
        };
        if strong
            .split_once('>')
            .is_some_and(|(_, label)| label.starts_with(name))
        {
            let text = Node::parse(rest)?.text();
            let text = text.trim_start_matches(':').trim();
            return Ok((!text.is_empty()).then(|| text.to_owned()));
        }
    }
    Ok(None)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let info = doc.select_first(".series-info")?.ok_or(BAD)?;
    Ok(BookDetails {
        key,
        title: field(&info, "h1")?.ok_or(BAD)?,
        author: value(&info, "Author")?,
        description: value(&info, "Sinopsis")?,
        status: value(&info, "Status")?,
        genres: info
            .select("a.genre-link")?
            .iter()
            .map(Node::text)
            .collect(),
        cover_url: cover(attr(&doc, ".series-thumb img.thumb", "src")?.as_deref()),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let mut chapters = vec![];
    for script in doc.select("script")? {
        let raw = script.outer_html();
        let Some((_, tail)) = raw.split_once("chapterData") else {
            continue;
        };
        let Some(text) = tail.trim_start().strip_prefix('=') else {
            continue;
        };
        let data = serde_json::Deserializer::from_str(text)
            .into_iter::<Value>()
            .next()
            .ok_or(BAD)?
            .map_err(|_| BAD)?;
        for row in array(&data)?.iter().rev() {
            let title = required(&row["title"])?;
            let num = title
                .split(|c: char| !c.is_ascii_digit() && c != '.')
                .find_map(|s| s.parse().ok());
            chapters.push(chapter(
                path,
                &local_path(required(&row["url"])?)?,
                title,
                num,
            )?);
        }
        break;
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, ".viewer-komik img[data-wm]", &["src"], false)
}
