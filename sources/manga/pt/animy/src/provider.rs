//! Animy.kt and Dto.kt. Follow the public slug lookup to the existing numeric key.
use crate::{SITE, navigation::*, reader::*, shared::*};
inputs!(menu, string, list, parameter, clean);

const TYPES: Menu = Menu {
    id: "type",
    label: "Tipo",
    items: &[
        ("Todos", ""),
        ("Mangá", "manga"),
        ("Manhwa", "manhwa"),
        ("Manhua", "manhua"),
        ("Webtoon", "webtoon"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    // Keep saved status and genre values. The host does not supply a fetched genre menu.
    vec![
        TYPES.definition(),
        FilterDef::Text {
            id: "status".into(),
            label: "Status".into(),
        },
        FilterDef::Text {
            id: "genre".into(),
            label: "Gênero".into(),
        },
    ]
}
pub fn validate(path: &str) -> ResultOf<()> {
    decimal(path).map(|_| ())
}

fn api(suffix: &str) -> ResultOf<Value> {
    let row = xhr_json(&format!("{SITE}/api/v1/mangas{suffix}"))?;
    if !readable(&row) {
        return Err(DENIED.into());
    }
    Ok(row)
}
fn item(row: &Value) -> ResultOf<BookItem> {
    let path = row["id"].as_u64().ok_or(BAD)?.to_string();
    validate(&path)?;
    book(&path, required(&row["t"])?, row["cover"].as_str())
}
pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.contains("://") {
        if n != 1 {
            return Err("source.removed".into());
        }
        let path = local(q)?;
        let slug = clean(
            path.trim_end_matches('/')
                .strip_prefix("manga/")
                .ok_or(DENIED)?,
        )?;
        let row = api(&format!("/slug/{slug}"))?;
        return Ok(BookPage {
            books: vec![item(&row)?],
            has_next_page: false,
        });
    }
    let offset = (n - 1) * 24;
    let mut url = format!("?offset={offset}&limit=24");
    match mode {
        "popular" => url.push_str("&sort=popular"),
        "latest" => url.push_str("&sort=released&released=1"),
        _ => {
            parameter(&mut url, "search", q);
            let status = match filter_text(filters, "status") {
                "Todos" | "" => "",
                "Em andamento" => "ongoing",
                "Completo" => "completed",
                "Em hiato" => "hiatus",
                "Cancelado" => "cancelled",
                s => s,
            };
            for (k, v) in [
                ("type", TYPES.selected(filters)?),
                ("status", status),
                ("genre", filter_text(filters, "genre")),
            ] {
                if !v.is_empty() {
                    parameter(&mut url, k, v)
                }
            }
        }
    }
    let data = api(&url)?;
    let rows = array(&data["items"])?;
    let books = rows
        .iter()
        .filter(|r| readable(r))
        .map(item)
        .collect::<ResultOf<Vec<_>>>()?;
    let total = data["total"].as_u64().ok_or(BAD)?;
    Ok(BookPage {
        books,
        has_next_page: !rows.is_empty() && u64::from(offset) + (rows.len() as u64) < total,
    })
}

fn series(path: &str) -> ResultOf<Value> {
    validate(path)?;
    let data = api(&format!("/{path}"))?;
    if data["id"].as_u64().ok_or(BAD)?.to_string() != path {
        return Err(DENIED.into());
    }
    Ok(data)
}
pub fn details(path: &str) -> ResultOf<BookDetails> {
    let data = series(path)?;
    let info = item(&data)?;
    let mut genres = list(&data["g"], "");
    if let Some(kind) = string(&data["type"])
        && kind != "manga"
        && !genres.contains(&kind)
    {
        genres.push(kind)
    }
    let status = match data["status"].as_str() {
        Some("ongoing") => Some("Ongoing".into()),
        Some("completed") => Some("Completed".into()),
        Some("hiatus") => Some("Hiatus".into()),
        Some("cancelled") => Some("Cancelled".into()),
        _ => string(&data["status"]),
    };
    Ok(BookDetails {
        key: info.key,
        title: info.title,
        cover_url: info.cover_url,
        author: string(&data["au"]),
        description: string(&data["desc"]),
        genres,
        status,
    })
}
pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if n != 1 {
        return Err("source.removed".into());
    }
    let data = series(path)?;
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in array(&data["chapters"])? {
        if !readable(row) {
            continue;
        }
        let number = row["number"].as_f64().ok_or(BAD)?;
        let id = number.to_string();
        clean(&id)?;
        chapters.push(chapter(
            path,
            &id,
            &format!("Capítulo {id}"),
            Some(number as f32),
        )?);
        dates.push(string(&row["date"]).unwrap_or_default());
    }
    upload_dates(&mut chapters, &dates);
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
    let data = api(&format!("/{path}/chapters/{}", clean(id)?))?;
    let mut pages = array(&data["pages"])?.iter().collect::<Vec<_>>();
    pages.sort_by_key(|row| row["number"].as_u64());
    let mut urls = vec![];
    for (i, row) in pages.into_iter().enumerate() {
        if !readable(row) {
            return Err(DENIED.into());
        }
        if row["number"].as_u64() != Some(1 + i as u64) {
            return Err(BAD.into());
        }
        urls.push(image(SITE, required(&row["imageUrl"])?)?)
    }
    direct(urls)
}
