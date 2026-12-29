//! Apache-2.0, Keiyoushi src/es/heavenmanga at 79b9d048914d.
use crate::{SITE, reader::*, shared::*};

inputs!(
    public,
    page,
    clean,
    select,
    terms,
    at,
    times,
    option_fields,
    parameter,
    string,
    scalar,
);

pub fn filters() -> Vec<FilterDef> {
    option_fields(&[("genero", "Género"), ("alpha", "Letra")])
}
pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}
pub fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    let genre = filter_text(f, "genero");
    let alpha = filter_text(f, "alpha");
    let mut url = match mode {
        "popular" => format!("{SITE}/top?orderby=views"),
        "latest" => SITE.to_string(),
        _ if !q.is_empty() => {
            if q.chars().count() < 3 {
                return Err(BAD.into());
            }
            let mut url = format!("{SITE}/buscar");
            parameter(&mut url, "query", q);
            url
        }
        _ if !genre.is_empty() => format!("{SITE}/genero/{}.html", clean(genre)?),
        _ if !alpha.is_empty() => format!("{SITE}/letra/manga.html?alpha={}", clean(alpha)?),
        _ => SITE.to_string(),
    };
    if n > 1 || mode == "popular" {
        parameter(&mut url, "pages", &n.to_string());
    }
    let doc = page(&url)?;
    let mut books = vec![];
    let mut seen = std::collections::BTreeSet::new();
    let (cards, link, title, cover) = match mode {
        "latest" => (
            "div.col-lg-8 > div#loop-content div.list-group-item",
            "a@href",
            "a .captitle",
            "",
        ),
        "search" if !q.is_empty() => (
            "div.c-tabs-item__content",
            "h4 a@href",
            "h4 a",
            "img@data-src",
        ),
        _ => (
            "div.page-item-detail",
            "a@href",
            "div.manga-name",
            "img@src",
        ),
    };
    for row in doc.select(cards)? {
        if mode == "latest" && terms(&row, "div")?.iter().any(|s| s.contains("Novela")) {
            continue;
        }
        let mut path = local_path(&need(&row, link)?)?;
        let art = if mode == "latest" {
            path = path.rsplit_once('/').ok_or(BAD)?.0.to_string();
            Some(format!(
                "{SITE}/{}/cover/cover_250x350.jpg",
                path.replacen("manga/", "uploads/manga/", 1)
            ))
        } else {
            select(&row, cover)?
        };
        validate(&path)?;
        if !seen.insert(path.clone()) {
            continue;
        }
        let label = select(&row, title)?.or(field(&row, "a")?).ok_or(BAD)?;
        books.push(book(&path, &label, art.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select_first("ul.pagination a[rel=next]")?.is_some(),
    })
}
pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = page(&key)?;
    // Upstream reuses the title of the selected card. Look it up by its exact
    // canonical path when ABI 1 provides only the persistent key.
    let query = path
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .ok_or(BAD)?
        .replace('-', " ");
    let title = catalog("search", &query, 1, &[])?
        .books
        .into_iter()
        .find(|v| v.key.trim_end_matches('/') == key.trim_end_matches('/'))
        .ok_or(BAD)?
        .title;
    Ok(BookDetails {
        key,
        title,
        genres: terms(&doc, "div.tab-summary div.genres-content a")?,
        cover_url: cover(
            select(&doc, "div.tab-summary div.summary_image img@data-src")?.as_deref(),
        ),
        description: Some(terms(&doc, "div.description-summary p")?.join("\n")),
        status: None,
        author: None,
    })
}
pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if n != 1 {
        return Err("source.removed".into());
    }
    let mut url = format!("{SITE}/{path}");
    for (key, value) in [
        ("columns[0][data]", "number"),
        ("columns[0][orderable]", "true"),
        ("columns[1][data]", "created_at"),
        ("columns[1][searchable]", "true"),
        ("order[0][column]", "1"),
        ("order[0][dir]", "desc"),
        ("start", "0"),
        ("length", "10000"),
    ] {
        parameter(&mut url, key, value);
    }
    let data = xhr_json(&url)?;
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in array(&data["data"])? {
        let slug = required(&row["slug"])?;
        let number = slug
            .split(|c: char| !c.is_ascii_digit() && c != '.')
            .next()
            .and_then(|s| s.parse().ok());
        chapters.push(chapter(
            path,
            decimal(&scalar(&row["id"])?)?,
            &format!("Capítulo: {slug}"),
            number,
        )?);
        dates.push(string(&row["created_at"]).unwrap_or_default());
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
pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let url = format!("{SITE}/manga/ver/{}", decimal(id)?);
    for script in page(&url)?.select("script")? {
        let text = script.text();
        let Some((_, tail)) = text.split_once("pUrl") else {
            continue;
        };
        let Some(json) = tail.trim_start().strip_prefix('=') else {
            continue;
        };
        let raw = json
            .split(';')
            .next()
            .ok_or(BAD)?
            .replace(",}", "}")
            .replace(",]", "]");
        let data: Value = serde_json::from_str(&raw).map_err(|_| BAD)?;
        return direct(
            array(&data)?
                .iter()
                .map(|row| at(&url, required(&row["imgURL"])?))
                .collect::<ResultOf<Vec<_>>>()?,
        );
    }
    Err(BAD.into())
}
