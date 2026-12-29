//! Apache-2.0. Keiyoushi src/es/mangamx at 79b9d048914d.
use crate::{SITE, reader::*, shared::*};
use base64::{Engine, engine::general_purpose::STANDARD};

inputs!(
    public,
    page,
    select,
    terms,
    at,
    route,
    shown,
    times,
    params,
    option_fields,
    parameter,
);

pub fn filters() -> Vec<FilterDef> {
    option_fields(&[
        ("estado", "Estado"),
        ("tipo", "Tipo"),
        ("genero", "Género"),
        ("filtro", "Ordenar"),
        ("orden", "Dirección"),
    ])
}
pub fn validate(path: &str) -> ResultOf<()> {
    if local_path(&format!("{SITE}/{path}"))? != path {
        return Err(DENIED.into());
    }
    Ok(())
}
pub fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    let mut url = match mode {
        "popular" => format!(
            "{SITE}/directorio?genero=false&estado=false&filtro=visitas&tipo=false&adulto=0&orden=desc&p={n}"
        ),
        "latest" => format!("{SITE}/recientes?p={n}"),
        _ if q.is_empty() => format!("{SITE}/directorio?adulto=0&p={n}"),
        _ => params(&format!("{SITE}/buscar?q={{query}}&p={{page}}"), n, q),
    };
    if mode == "search" && q.is_empty() {
        for key in ["estado", "tipo", "genero", "filtro", "orden"] {
            let v = filter_text(f, key);
            if !v.is_empty() {
                parameter(&mut url, key, v);
            }
        }
    }
    let doc = page(&url)?;
    let (selector, link, title, cover) = match mode {
        "latest" => (
            "div._1bJU3",
            "a[data-test=latest-update-name]@href",
            "a[data-test=latest-update-name]",
            "img@data-src",
        ),
        "search" if !q.is_empty() => ("#article-div > div", "a@href", "a", "img@src"),
        _ => (
            "#article-div a",
            "@href",
            "div:nth-child(2)",
            "img@data-src",
        ),
    };
    let mut books = vec![];
    for item in doc.select(selector)? {
        let Some(raw) = select(&item, link)? else {
            continue;
        };
        let name = select(&item, title)?
            .or_else(|| {
                item.select("a")
                    .ok()?
                    .into_iter()
                    .map(|n| n.text())
                    .find(|v| !v.trim().is_empty())
            })
            .ok_or(BAD)?;
        books.push(book(
            &route(&url, &raw)?,
            &name,
            select(&item, cover)?.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select_first("ul.pagination a[rel=next]")?.is_some(),
    })
}
pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = page(&key)?;
    let synopsis = field(&doc, "div#sinopsis")?;
    let author = synopsis
        .as_deref()
        .and_then(|s| s.split_once("Autor:")?.1.split_once("Fecha:"))
        .map(|p| p.0.trim().to_owned());
    let status = terms(&doc, "strong + span")?
        .into_iter()
        .find(|s| matches!(s.as_str(), "En desarrollo" | "Finalizado"));
    Ok(BookDetails {
        key,
        title: need(&doc, "h1")?,
        description: synopsis,
        author,
        genres: terms(&doc, "div#categ a")?,
        status,
        cover_url: cover(select(&doc, "img[src*=cover]@src")?.as_deref()),
    })
}
pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if n != 1 {
        return Err("source.removed".into());
    }
    let url = format!("{SITE}/{path}");
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in page(&url)?.select("div#c_list a")? {
        if !shown(&row)? {
            continue;
        }
        let number = select(&row, "span@data-num")?.and_then(|s| s.parse().ok());
        chapters.push(chapter(
            path,
            &route(&url, &need(&row, "@href")?)?,
            &row.text(),
            number,
        )?);
        dates.push(select(&row, "span@datetime")?.unwrap_or_default());
    }
    times(&mut chapters, &dates, None)?;
    chapters.reverse();
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}
pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let url = format!("{SITE}/{id}");
    for script in page(&url)?.select("script")? {
        let code = script.text();
        if !code.contains("unicap") {
            continue;
        }
        let encoded = code.split('\'').nth(1).ok_or(BAD)?;
        if !encoded.is_ascii() || encoded.len() > 512 * 1024 {
            return Err(BAD.into());
        }
        let bytes = STANDARD
            .decode(&encoded[..encoded.len() / 4 * 4])
            .map_err(|_| BAD)?;
        let text = std::str::from_utf8(&bytes).map_err(|_| BAD)?;
        let (prefix, raw) = text.split_once("||").ok_or(BAD)?;
        let start = raw.find('[').ok_or(BAD)?;
        let files = serde_json::Deserializer::from_str(&raw[start..])
            .into_iter::<Vec<String>>()
            .next()
            .ok_or(BAD)?
            .map_err(|_| BAD)?;
        return direct(
            files
                .into_iter()
                .map(|name| at(&url, &format!("{prefix}{name}")))
                .collect::<ResultOf<Vec<_>>>()?,
        );
    }
    Err(BAD.into())
}
