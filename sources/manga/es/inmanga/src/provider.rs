//! Apache-2.0, Keiyoushi src/es/inmanga, 79b9d048914d.
use crate::{SITE, reader::*, shared::*};

inputs!(
    public,
    page,
    public_link,
    clean,
    select,
    times,
    parameter,
    string
);

pub fn filters() -> Vec<FilterDef> {
    vec![]
}
fn work(path: &str) -> ResultOf<&str> {
    let (slug, id) = path
        .strip_prefix("ver/manga/")
        .ok_or(BAD)?
        .split_once('/')
        .ok_or(BAD)?;
    clean(slug)?;
    clean(id)
}
pub fn validate(path: &str) -> ResultOf<()> {
    work(path).map(|_| ())
}
pub fn catalog(mode: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    if mode == "search" && q.starts_with("https://") {
        if n != 1 {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        let path = public_link(q, &[])?
            .split('?')
            .next()
            .ok_or(DENIED)?
            .trim_end_matches('/');
        let parts = path.split('/').collect::<Vec<_>>();
        let key = match parts.as_slice() {
            ["ver", "manga", _, _] => path.to_owned(),
            ["ver", "manga", slug, _, _] => {
                let doc = page(&format!("{SITE}/{path}"))?;
                let id = doc
                    .select("script")?
                    .into_iter()
                    .find_map(|script| {
                        let text = script.outer_html();
                        let id = text.split_once("var mid = '")?.1.split_once('\'')?.0;
                        clean(id).ok().map(str::to_owned)
                    })
                    .ok_or(BAD)?;
                format!("ver/manga/{slug}/{id}")
            }
            _ => return Err(DENIED.into()),
        };
        validate(&key)?;
        return Ok(one_book(details(&key)?));
    }
    let mut body = String::new();
    for (key, value) in [
        ("filter[generes][]", "-1"),
        ("filter[queryString]", q),
        ("filter[take]", "10"),
        ("filter[sortby]", if mode == "latest" { "3" } else { "1" }),
        ("filter[broadcastStatus]", "0"),
        ("filter[onlyFavorites]", "false"),
        ("d", ""),
    ] {
        parameter(&mut body, key, value);
    }
    parameter(
        &mut body,
        "filter[skip]",
        &(n - 1).saturating_mul(10).to_string(),
    );
    let doc = public(form_document(
        &format!("{SITE}/manga/getMangasConsultResult"),
        body.trim_start_matches('?'),
    )?)?;
    let mut books = vec![];
    for entry in doc.select("body > a")? {
        let path = local_path(&need(&entry, "@href")?)?;
        validate(&path)?;
        books.push(book(
            &path,
            &need(&entry, "h4.m0")?,
            select(&entry, "img@data-src")?.as_deref(),
        )?);
    }
    Ok(BookPage {
        has_next_page: books.len() == 10,
        books,
    })
}
pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = page(&key)?;
    let mut status = None;
    for row in doc.select("div.col-md-3 div.panel.widget a.list-group-item")? {
        if row.text().to_lowercase().contains("estado") {
            status = field(&row, "span")?;
            break;
        }
    }
    Ok(BookDetails {
        key,
        title: need(&doc, "div.col-md-9 h1")?,
        description: field(&doc, "div.col-md-9 div.panel-body")?,
        author: None,
        genres: vec![],
        status,
        cover_url: cover(select(&doc, "div.col-md-3 div.panel.widget img@src")?.as_deref()),
    })
}
pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if n > 1 {
        return Err("source.removed".into());
    }
    let data = xhr_json(&format!(
        "{SITE}/chapter/getall?mangaIdentification={}",
        work(path)?
    ))?;
    let result: Value = serde_json::from_str(required(&data["data"])?).map_err(|_| BAD)?;
    if result["success"] != true {
        return Err(DENIED.into());
    }
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in array(&result["result"])? {
        let id = clean(required(&row["Identification"])?)?;
        let number = string(&row["Number"]);
        let label = string(&row["FriendlyChapterNumber"])
            .or_else(|| number.clone())
            .ok_or(BAD)?;
        chapters.push(chapter(
            path,
            id,
            &format!("Chapter {label}"),
            number.and_then(|s| s.parse().ok()),
        )?);
        dates.push(string(&row["RegistrationDate"]).unwrap_or_default());
    }
    times(&mut chapters, &dates, None)?;
    chapters.sort_by(|a, b| {
        a.number
            .unwrap_or_default()
            .total_cmp(&b.number.unwrap_or_default())
    });
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}
pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let doc = page(&format!(
        "{SITE}/chapter/chapterIndexControls?identification={}",
        clean(id)?
    ))?;
    let manga = need(&doc, "input#MangaIdentification@value")?;
    if manga != work(path)? || need(&doc, "input#ChapterIdentification@value")? != id {
        return Err(DENIED.into());
    }
    let mut pages = vec![];
    for img in doc.select("img.ImageContainer")? {
        let index = need(&img, "@id")?;
        pages.push(format!(
            "https://cdn1.intomanga.com/i/m/{manga}/c/{id}/o/{}.jpg",
            clean(&index)?
        ));
    }
    direct(pages)
}
