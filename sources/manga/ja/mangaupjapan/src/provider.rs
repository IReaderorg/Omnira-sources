use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const CATEGORY: Select<'static> = Select {
    id: "category",
    label: "Category",
    options: &[
        ("月曜日", "mon"),
        ("火曜日", "tue"),
        ("水曜日", "wed"),
        ("木曜日", "thu"),
        ("金曜日", "fri"),
        ("土曜日", "sat"),
        ("日曜日", "sun"),
        ("完", "end"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![CATEGORY.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    decimal(path.strip_prefix("titles/").ok_or(DENIED)?).map(|_| ())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if n == 1 {
        let url = match mode {
            "popular" => format!("{SITE}/rankings/1"),
            "latest" => format!("{SITE}/series"),
            _ if !q.is_empty() => format!("{SITE}/titles?word={}", encode(q)),
            _ => format!(
                "{SITE}/series/{}",
                CATEGORY.selected(filters)?.unwrap_or("mon")
            ),
        };
        for link in document(&url)?.select("div.grid > a")? {
            let path = href(&link)?;
            validate(&path)?;
            books.push(book(
                &path,
                &field(&link, "div.line-clamp-2")?.ok_or(BAD)?,
                attr(&link, "img", "src")?.as_deref(),
            )?);
        }
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let authors = doc
        .select("div.flex.flex-col.gap-2xsmall > div")?
        .iter()
        .map(Node::text)
        .collect::<Vec<_>>()
        .join(", ");
    let mut status = None;
    for div in doc.select("div")? {
        let text = div.text();
        if text.contains("完結") {
            status = Some("完結".into());
            break;
        }
        if text.contains("更新") {
            status = Some("更新".into());
        }
    }
    let mut description = None;
    for row in doc.select("div:has(> h2)")? {
        if field(&row, "h2")?.is_some_and(|s| s.contains("あらすじ")) {
            description = field(&row, "h2 + div")?;
            break;
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "h2")?.ok_or(BAD)?,
        description,
        status,
        author: (!authors.is_empty()).then_some(authors),
        cover_url: cover(attr(&doc, "section > img", "src")?.as_deref()),
        genres: doc
            .select("a[href*='/genres/']")?
            .iter()
            .map(Node::text)
            .collect(),
    })
}

fn rows(path: &str, key: &str) -> ResultOf<Value> {
    let body = component_data(&format!("{SITE}/{path}"))?;
    let marker = format!("\"{key}\"");
    let property = body.find(&marker).ok_or(BAD)? + marker.len();
    let value = body[property..]
        .trim_start()
        .strip_prefix(':')
        .ok_or(BAD)?
        .trim_start();
    if !value.starts_with('[') {
        return Err(BAD.into());
    }
    let mut stream = serde_json::Deserializer::from_str(value).into_iter::<Value>();
    stream.next().ok_or(BAD)?.map_err(|_| BAD.into())
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        for row in array(&rows(path, "chapters")?)?.iter().rev() {
            if row["publishingStatus"].as_u64() != Some(3) {
                continue;
            }
            let id = row["id"].as_u64().ok_or(BAD)?;
            let name = required(&row["name"])?;
            let title = row["subName"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map_or_else(|| name.to_owned(), |sub| format!("{sub} - {name}"));
            chapters.push(chapter(path, &id.to_string(), &title, None)?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let data = rows(&format!("{path}/chapters/{}", decimal(id)?), "pages")?;
    let mut urls = vec![];
    for page in array(&data)? {
        if let Some(url) = page["content"]["value"]["imageUrl"]
            .as_str()
            .filter(|s| !s.is_empty())
        {
            urls.push(image(SITE, url)?);
        }
    }
    Ok(Images::Direct(urls))
}
