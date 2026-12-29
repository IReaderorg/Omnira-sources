//! Apache-2.0. Keiyoushi src/es/{celestialmoon,shonensemanal}, src/fr/lanortrad.
//! Public JSON data only, with no script execution or external sound playback.
use crate::{MODULE, SITE, reader::*, shared::*};

inputs!(
    public,
    page,
    public_link,
    query_arg,
    fold_latin,
    latin_slug,
    clean,
    select,
    at,
    shown,
    times,
    gallery,
    option_fields,
    string,
    scalar,
    list,
);

use std::collections::{BTreeMap, BTreeSet};

pub fn validate(path: &str) -> ResultOf<()> {
    clean(path).map(|_| ())
}
pub fn filters() -> Vec<FilterDef> {
    match MODULE {
        "celestialmoon" => {
            option_fields(&[("genre", "Género"), ("status", "Estado"), ("sort", "Orden")])
        }
        "shonensemanal" => option_fields(&[("genre", "Género")]),
        _ => vec![],
    }
}
fn literal(text: &str, marker: &str) -> ResultOf<Value> {
    let (_, raw) = text.split_once(marker).ok_or(BAD)?;
    serde_json::Deserializer::from_str(raw)
        .into_iter::<Value>()
        .next()
        .ok_or(BAD)?
        .map_err(|_| BAD.into())
}
fn series() -> ResultOf<Value> {
    let script = fetch(&format!("{SITE}/js/data/series.js"), false)?;
    let data = script.split_once("window.SERIES =").ok_or(BAD)?.1;
    let mut quoted = String::new();
    let mut string = false;
    let mut escape = false;
    let mut key = false;
    for line in data.lines().filter(|s| !s.trim_start().starts_with("//")) {
        for c in line.chars() {
            if !string
                && (c.is_alphanumeric() || c == '_')
                && (key || quoted.trim_end().ends_with(['{', ',']))
            {
                if !key {
                    quoted.push('"');
                    key = true;
                }
            } else if key {
                quoted.push('"');
                key = false;
            }
            if c == '"' && !escape {
                string = !string;
            }
            escape = c == '\\' && !escape;
            quoted.push(c);
        }
        quoted.push('\n');
    }
    serde_json::from_str(quoted.trim().trim_end_matches(';')).map_err(|_| BAD.into())
}
fn state() -> ResultOf<Value> {
    let mut data = xhr_json(&format!("{SITE}/api/index.php?action=public"))?;
    Ok(data["state"].take())
}
fn manga(doc: &Node) -> ResultOf<Value> {
    for script in doc.select("script")? {
        let source = script.text();
        if let Some((_, tail)) = source.split_once("mangaDataJson")
            && let Ok(Value::String(text)) = literal(tail, "=")
        {
            return serde_json::from_str(&text).map_err(|_| BAD.into());
        }
    }
    Err(BAD.into())
}
fn load() -> ResultOf<Value> {
    match MODULE {
        "shonensemanal" => manga(&page(SITE)?),
        "lanortrad" => series(),
        _ => Ok(state()?["books"].take()),
    }
}
fn work<'a>(data: &'a Value, path: &str) -> ResultOf<&'a Value> {
    let key = if MODULE == "shonensemanal" {
        "slug"
    } else {
        "id"
    };
    array(data)?
        .iter()
        .find(|row| {
            row[key] == path && (MODULE != "celestialmoon" || row["visibility"] == "Publicada")
        })
        .ok_or_else(|| DENIED.into())
}
fn info(row: &Value) -> ResultOf<BookDetails> {
    let (id, name, art, desc) = if MODULE == "shonensemanal" {
        ("slug", "name", "card_image", "description")
    } else {
        (
            "id",
            "title",
            "cover",
            if MODULE == "lanortrad" {
                "description"
            } else {
                "synopsis"
            },
        )
    };
    let mut genres = list(&row["genres"], "");
    if MODULE == "shonensemanal" {
        genres.extend(string(&row["genre_name"]));
        genres.extend(list(&row["tags"], ""));
    }
    if row["adult"] == true {
        if !crate::MATURE {
            return Err(DENIED.into());
        }
        genres.push("+18".into());
    }
    let author = ["author", "artist"]
        .into_iter()
        .filter_map(|k| string(&row[k]))
        .collect::<Vec<_>>()
        .join(", ");
    let raw = string(&row[art]).and_then(|s| image(SITE, &s).ok());
    Ok(BookDetails {
        key: format!("{SITE}/{}", clean(required(&row[id])?)?),
        title: scalar(&row[name])?,
        cover_url: cover(raw.as_deref()),
        author: (!author.is_empty()).then_some(author),
        genres,
        status: string(&row["status"]),
        description: string(&row[desc]),
    })
}
pub fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    if n != 1 {
        return Err("source.removed".into());
    }
    if MODULE == "shonensemanal" && mode == "search" && q.starts_with("https://") {
        let tail = public_link(q, &[])?.strip_prefix("manga/").ok_or(DENIED)?;
        let slug = clean(tail.split(['/', '?']).next().ok_or(BAD)?)?;
        return Ok(one_book(details(slug)?));
    }
    if mode == "search"
        && q.starts_with("https://")
        && matches!(MODULE, "celestialmoon" | "lanortrad")
    {
        let aliases: &[&str] = if MODULE == "celestialmoon" {
            &[
                "palegoldenrod-mallard-636284.hostingersite.com",
                "mediumaquamarine-cheetah-476183.hostingersite.com",
            ]
        } else {
            &[]
        };
        let tail = public_link(q, aliases)?;
        let parts = tail
            .split('?')
            .next()
            .ok_or(BAD)?
            .trim_end_matches('/')
            .split('/')
            .collect::<Vec<_>>();
        let rows = load()?;
        let id = match (MODULE, parts.as_slice()) {
            ("celestialmoon", ["obra" | "leer", id, ..]) => clean(id)?,
            ("lanortrad", ["manga", slug, ..]) => array(&rows)?
                .iter()
                .filter_map(|v| v["id"].as_str())
                .find(|id| latin_slug(id) == *slug)
                .ok_or("source.removed")?,
            ("lanortrad", ["manga.html"]) => query_arg(tail, "id").ok_or(BAD)?,
            ("lanortrad", ["reader.html"]) => query_arg(tail, "manga").ok_or(BAD)?,
            _ => return Err(DENIED.into()),
        };
        return Ok(one_book(info(work(&rows, id)?)?));
    }
    let mut order = BTreeMap::new();
    let mut newest = BTreeMap::new();
    let data = if MODULE == "shonensemanal" && mode == "latest" {
        let doc = page(SITE)?;
        for (i, card) in doc
            .select("#latestCarousel .carousel-item[data-manga-slug]")?
            .iter()
            .enumerate()
        {
            order.insert(need(card, "@data-manga-slug")?, i);
        }
        manga(&doc)?
    } else if MODULE == "celestialmoon" {
        let mut data = state()?;
        for part in array(&data["chapters"])? {
            if part["status"] != "Publicado" {
                continue;
            }
            let last = newest
                .entry(scalar(&part["book"])?)
                .or_insert_with(String::new);
            if let Some(stamp) = string(&part["date"])
                && stamp.as_str() > last.as_str()
            {
                *last = stamp;
            }
        }
        for row in array(&data["books"])? {
            let last = newest
                .entry(scalar(&row["id"])?)
                .or_insert_with(String::new);
            for part in row["importedChapters"].as_array().into_iter().flatten() {
                if part["status"] == "Publicado"
                    && let Some(date) = string(&part["date"])
                    && date.as_str() > last.as_str()
                {
                    *last = date;
                }
            }
        }
        data["books"].take()
    } else {
        load()?
    };
    let mut rows = array(&data)?.iter().collect::<Vec<_>>();
    if MODULE == "shonensemanal" && mode == "latest" {
        rows.retain(|r| r["slug"].as_str().is_some_and(|s| order.contains_key(s)));
        rows.sort_by_key(|r| r["slug"].as_str().and_then(|s| order.get(s)).copied());
    } else if MODULE == "lanortrad" && mode == "latest" {
        rows.sort_by_key(|v| std::cmp::Reverse(string(&v["lastUpdate"])));
    } else if MODULE == "celestialmoon" {
        rows.retain(|r| r["visibility"] == "Publicada");
        match if mode == "latest" {
            "1"
        } else {
            filter_text(f, "sort")
        } {
            "1" => rows.sort_by_key(|v| {
                std::cmp::Reverse(v["id"].as_str().and_then(|s| newest.get(s)).cloned())
            }),
            "2" => rows.sort_by_key(|v| string(&v["title"])),
            "3" => rows.sort_by_key(|v| std::cmp::Reverse(v["periodViews"]["day"].as_u64())),
            "4" => rows.sort_by_key(|v| std::cmp::Reverse(v["views"].as_u64())),
            _ => rows.sort_by_key(|v| std::cmp::Reverse(v["periodViews"]["week"].as_u64())),
        }
    }
    let needle = q.trim().to_lowercase();
    let genre = filter_text(f, "genre");
    let status = filter_text(f, "status");
    let mut books = vec![];
    for row in rows {
        let e = info(row)?;
        if !genre.is_empty() && !e.genres.iter().any(|s| s == genre) {
            continue;
        }
        if !status.is_empty() && e.status.as_deref() != Some(status) {
            continue;
        }
        if !e.title.to_lowercase().contains(&needle)
            && !(MODULE == "celestialmoon"
                && e.genres.iter().any(|s| s.to_lowercase().contains(&needle)))
        {
            continue;
        }
        books.push(book(
            &local_path(&e.key)?,
            &e.title,
            e.cover_url.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}
pub fn details(path: &str) -> ResultOf<BookDetails> {
    info(work(&load()?, path)?)
}
fn chapter_data() -> ResultOf<String> {
    fetch(&format!("{SITE}/js/data/chapters.js"), false)
}
pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if n != 1 {
        return Err("source.removed".into());
    }
    let mut chapters = vec![];
    let mut dates = vec![];
    let mut seen = BTreeSet::new();
    let mut single = false;
    match MODULE {
        "lanortrad" => {
            let data = series()?;
            single = work(&data, path)?["type"]
                .as_str()
                .is_some_and(|s| s.eq_ignore_ascii_case("oneshot"));
            let groups = literal(&chapter_data()?, "return expand(")?;
            for entry in array(&groups[path]["c"])? {
                let num = scalar(&entry[0])?;
                if !seen.insert(num.clone()) {
                    continue;
                }
                let title = if single {
                    "Oneshot".into()
                } else {
                    format!("Chapitre {num}")
                };
                chapters.push(chapter(path, clean(&num)?, &title, num.parse().ok())?);
                dates.push(string(&entry[2]["d"]).unwrap_or_default());
            }
        }
        "shonensemanal" => {
            for card in page(&format!("{SITE}/manga/{path}"))?.select("a.manga-chapter-card")? {
                if !shown(&card)? {
                    continue;
                }
                let id = local_path(&need(&card, "@href")?)?;
                let label = format!(
                    "{} {}",
                    need(&card, "@data-chapter")?,
                    card.attr("data-title").unwrap_or_default()
                );
                chapters.push(chapter(
                    path,
                    &id,
                    &label,
                    need(&card, "@data-sort-order")?.parse().ok(),
                )?);
            }
        }
        _ => {
            let data = state()?;
            let row = work(&data["books"], path)?;
            for part in row["importedChapters"]
                .as_array()
                .into_iter()
                .flatten()
                .chain(
                    array(&data["chapters"])?
                        .iter()
                        .filter(|part| part["book"] == path),
                )
            {
                if part["status"] != "Publicado" {
                    continue;
                }
                let number = scalar(&part["number"])?;
                let num = number.strip_suffix(".0").unwrap_or(&number);
                if !seen.insert(num.to_owned()) {
                    continue;
                }
                let mut title = string(&part["label"]).unwrap_or_else(|| format!("Capítulo {num}"));
                if let Some(v) = string(&part["title"]) {
                    title.push_str(&format!(" - {v}"));
                }
                chapters.push(chapter(path, clean(num)?, &title, num.parse().ok())?);
                dates.push(string(&part["date"]).unwrap_or_default());
            }
        }
    }
    times(&mut chapters, &dates, None)?;
    chapters.sort_by(|a, b| {
        a.number
            .unwrap_or_default()
            .total_cmp(&b.number.unwrap_or_default())
    });
    if single && let Some(last) = chapters.pop() {
        chapters = vec![last];
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}
pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    match MODULE {
        "shonensemanal" => {
            let url = format!("{SITE}/{id}");
            gallery(&page(&url)?, &url, "img.page-img", "data-src")
        }
        "lanortrad" => {
            let data = chapter_data()?;
            let index = literal(&data, "return expand(")?;
            let map = literal(data.split_once("window.CHAPTER_PAGES").ok_or(BAD)?.1, "=")?;
            let file = required(&map[path])?.trim_start_matches('/');
            let url = format!("{SITE}/{}", local_path(&format!("{SITE}/{file}"))?);
            let manifest = literal(&fetch(&url, false)?, "=")?;
            let entry = array(&index[path]["c"])?
                .iter()
                .find(|v| string(&v[0]).as_deref() == Some(id))
                .ok_or(BAD)?;
            let prefix = string(&entry[2]["p"])
                .or_else(|| string(&index[path]["p"]))
                .unwrap_or_default();
            let folder = string(&entry[2]["f"]).unwrap_or_else(|| format!("{prefix}{id}"));
            let mut links = vec![];
            for name in array(&manifest[id]["f"])? {
                let link =
                    format!("{SITE}/Manga/{path}/{folder}/{}", required(name)?).replace(' ', "%20");
                local_path(&link)?;
                links.push(link);
            }
            direct(links)
        }
        _ => {
            let data = xhr_json(&format!(
                "{SITE}/api/index.php?action=chapter&book={path}&number={}",
                clean(id)?
            ))?;
            direct(
                array(&data["chapter"]["pages"])?
                    .iter()
                    .map(|v| image(SITE, required(&v["src"])?))
                    .collect::<ResultOf<Vec<_>>>()?,
            )
        }
    }
}
