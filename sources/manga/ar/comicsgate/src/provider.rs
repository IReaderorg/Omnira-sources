//! Apache-2.0, Keiyoushi src/ar/comicsgate, 79b9d048914d.
use crate::{SITE, reader::*, shared::*};

inputs!(
    public,
    page,
    public_link,
    select,
    times,
    parameter,
    string,
    scalar
);

const FIELDS: &str = "link,title,content,date_gmt";
pub fn filters() -> Vec<FilterDef> {
    vec![]
}
pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "home/")
}
fn posts() -> String {
    format!("{SITE}/home/wp-json/wp/v2/posts?categories=21")
}
fn issue(path: &str) -> ResultOf<Value> {
    let slug = path.trim_end_matches('/').rsplit('/').next().ok_or(BAD)?;
    let data = xhr_json(&format!("{}&slug={slug}&_fields={FIELDS}", posts()))?;
    array(&data)?
        .iter()
        .find(|row| {
            row["link"]
                .as_str()
                .and_then(|s| local_path(s).ok())
                .is_some_and(|p| p.trim_end_matches('/') == path.trim_end_matches('/'))
        })
        .cloned()
        .ok_or_else(|| BAD.into())
}
fn reader(body: &Node) -> ResultOf<String> {
    let src = need(body, "iframe[src*='/bonus/comics/']@src")?;
    let path = local_path(&src)?;
    if !path.contains("bonus/comics/") {
        return Err(DENIED.into());
    }
    Ok(format!("{}/", path.rsplit_once('/').ok_or(BAD)?.0))
}
fn info(row: &Value) -> ResultOf<BookDetails> {
    let doc = public(Node::parse(required(&row["content"]["rendered"])?)?)?;
    let art = reader(&doc).ok().map(|id| format!("{SITE}/{id}l/1.jpg"));
    let lines = doc
        .select("body > :not(.hupso-share-buttons)")?
        .into_iter()
        .filter_map(
            |e| match e.select_first("iframe, img, script, a[href*='/phpbbx/']") {
                Ok(None) => Some(e.text()),
                _ => None,
            },
        )
        .collect::<Vec<_>>()
        .join("\n\n");
    Ok(BookDetails {
        key: scalar(&row["link"])?,
        title: Node::parse(required(&row["title"]["rendered"])?)?.text(),
        author: None,
        genres: vec![],
        cover_url: cover(art.as_deref()),
        status: None,
        description: (!lines.is_empty()).then_some(lines),
    })
}
pub fn catalog(_mode: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with("https://") {
        if n != 1 {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        let path = public_link(q, &[])?.split('?').next().ok_or(BAD)?;
        validate(path)?;
        return Ok(one_book(details(path)?));
    }
    let mut url = format!("{}&per_page=20&page={n}", posts());
    if !q.is_empty() {
        parameter(&mut url, "search", q);
    }
    let (data, total) = wordpress_posts(&format!("{url}&_fields={FIELDS}"))?;
    let mut books = vec![];
    for row in array(&data)? {
        let entry = info(row)?;
        books.push(book(
            &local_path(&entry.key)?,
            &entry.title,
            entry.cover_url.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: n < total,
    })
}
pub fn details(path: &str) -> ResultOf<BookDetails> {
    info(&issue(path)?)
}
pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if n != 1 {
        return Err("source.removed".into());
    }
    let row = issue(path)?;
    let body = public(Node::parse(required(&row["content"]["rendered"])?)?)?;
    let id = reader(&body)?;
    let mut chapters = vec![chapter(path, &id, "Chapter", None)?];
    times(&mut chapters, &[scalar(&row["date_gmt"])?], None)?;
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}
pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let count = need(&page(&format!("{SITE}/{id}setting.xml"))?, "pagecount")?
        .parse::<usize>()
        .map_err(|_| BAD)?;
    if count > 1024 {
        return Err(LIMIT.into());
    }
    direct(
        (1..=count)
            .map(|i| format!("{SITE}/{id}m/{i}.jpg"))
            .collect(),
    )
}
