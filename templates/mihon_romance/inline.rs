//! Apache-2.0, Keiyoushi src/es/{ranoa,lmtoonline,lectormonline} and src/pt/akaitomangas.
//! Only materialized data in anonymous responses is consumed here.
use crate::{MODULE, SITE, reader::*, shared::*};

inputs!(
    public,
    page,
    public_link,
    query_arg,
    detail_line,
    clean,
    select,
    times,
    option_fields,
    parameter,
    string,
    scalar,
    list,
);
include!("next_frames.rs");

use std::collections::BTreeSet;

pub fn filters() -> Vec<FilterDef> {
    match MODULE {
        "akaitomangas" => option_fields(&[
            ("section", "Seção"),
            ("status", "Estado"),
            ("genders", "Gêneros"),
            ("author", "Autor"),
            ("artist", "Artista"),
        ]),
        "lmtoonline" => option_fields(&[
            ("sort", "Ordenar"),
            ("genre", "Género"),
            ("scan", "Scan"),
            ("reverse", "Invertir"),
        ]),
        "lectormonline" => option_fields(&[
            ("sort", "Ordenar"),
            ("genres", "Géneros"),
            ("isDesc", "Descendente"),
        ]),
        _ => vec![],
    }
}
pub fn validate(path: &str) -> ResultOf<()> {
    match MODULE {
        "akaitomangas" => {
            let (id, link) = path.split_once('/').ok_or(BAD)?;
            if id.len() != 36 {
                return Err(DENIED.into());
            }
            clean(id)?;
            clean(link)?;
        }
        "lectormonline" => work_path(path, "comics/")?,
        _ => {
            clean(path)?;
        }
    }
    Ok(())
}
fn resolve(table: &[Value], i: usize, depth: usize, budget: &mut usize) -> ResultOf<Value> {
    if depth > 32 || *budget < 32 {
        return Err(LIMIT.into());
    }
    *budget -= 32;
    let item = table.get(i).ok_or(BAD)?;
    let mut decode = |v: &Value| -> ResultOf<Value> {
        let index = v.as_i64().ok_or(BAD)?;
        if index < 0 {
            Ok(Value::Null)
        } else {
            resolve(table, index as usize, depth + 1, budget)
        }
    };
    match item {
        Value::Array(items) if items.first().and_then(Value::as_str) == Some("Date") => {
            let stamp = required(&item[1])?;
            if stamp.len() > 64 {
                return Err(BAD.into());
            }
            Ok(Value::String(stamp.into()))
        }
        Value::Array(items) => Ok(Value::Array(
            items.iter().map(decode).collect::<ResultOf<Vec<_>>>()?,
        )),
        Value::Object(fields) => {
            let mut out = serde_json::Map::new();
            for (key, raw) in fields {
                if key.len() > 128 {
                    return Err(LIMIT.into());
                }
                out.insert(key.clone(), decode(raw)?);
            }
            Ok(Value::Object(out))
        }
        Value::String(text) => {
            *budget = budget.checked_sub(text.len()).ok_or(LIMIT)?;
            Ok(item.clone())
        }
        _ => Ok(item.clone()),
    }
}
fn devalue(url: &str) -> ResultOf<Value> {
    let data = xhr_json(url)?;
    if !data["location"].is_null() {
        return Err(DENIED.into());
    }
    let node = array(&data["nodes"])?
        .iter()
        .rev()
        .find(|n| matches!(n["type"].as_str(), Some("data" | "error")))
        .ok_or(BAD)?;
    if node["type"] != "data" {
        return Err(DENIED.into());
    }
    let mut budget = 3 * 1024 * 1024;
    resolve(array(&node["data"])?, 0, 0, &mut budget)
}
fn image_path(raw: &str) -> ResultOf<String> {
    let url = image(SITE, raw)?;
    if MODULE != "lectormonline" {
        return Ok(url);
    }
    let domain = origin(&url)?;
    let path = url.strip_prefix(domain).ok_or(BAD)?;
    if domain == "https://api.lectorfenix.com" && path.starts_with("/covers/") {
        return Ok(format!("{SITE}{path}"));
    }
    if domain == "https://media.imagesolymp.xyz" {
        return Ok(format!("https://img.imolbl1.site{path}"));
    }
    let host = domain.strip_prefix("https://").ok_or(DENIED)?;
    if host.ends_with(".1ikvisim.site") || host.ends_with(".ikigaimangas.cloud") {
        let mut delivery = format!("{SITE}/api/img/ikigai.webp");
        let src = if host.ends_with(".ikigaimangas.cloud") {
            let third = path.starts_with("/series/")
                || path.starts_with("/posts/")
                || matches!(host.split('.').next(), Some("image3" | "img" | "media"));
            format!(
                "https://img{}.1ikvisim.site{path}",
                if third { 3 } else { 2 }
            )
        } else {
            url.clone()
        };
        parameter(&mut delivery, "url", &src);
        return Ok(delivery);
    }
    Ok(url)
}
fn choices(url: &mut String, f: &[FilterValue], keys: &[&str]) {
    for &key in keys {
        let v = filter_text(f, key);
        if !v.is_empty() {
            parameter(url, key, v);
        }
    }
}
pub fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if mode == "search" && q.starts_with("https://") && MODULE != "akaitomangas" {
        if n != 1 {
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
        let tail = public_link(
            q,
            if MODULE == "ranoa" {
                &["ranoa.lat"]
            } else {
                &[]
            },
        )?;
        let parts: Vec<_> = tail
            .split('?')
            .next()
            .ok_or(BAD)?
            .trim_end_matches('/')
            .split('/')
            .collect();
        let key = match (MODULE, parts.as_slice()) {
            ("lectormonline", ["comics", slug, ..]) => format!("comics/{}", clean(slug)?),
            ("lmtoonline", ["manga", slug, ..]) => clean(slug)?.to_owned(),
            ("ranoa", ["manga", ..]) => {
                if let Some(key) = query_arg(tail, "obra") {
                    key.to_owned()
                } else if let Some(slug) = parts.get(1).filter(|v| !matches!(**v, "tomo" | "leer"))
                {
                    clean(slug)?.to_owned()
                } else {
                    let catalog = payload(&page(&format!("{SITE}/manga"))?, &["/obras"])?;
                    let works = array(&catalog["obras"])?;
                    if works.len() != 1 {
                        return Err(BAD.into());
                    }
                    clean(required(&works[0]["key"])?)?.to_owned()
                }
            }
            _ => return Err(DENIED.into()),
        };
        validate(&key)?;
        return Ok(one_book(details(&key)?));
    }
    let mut more = false;
    let search = mode == "search";
    let latest = mode == "latest";
    let query = q.to_lowercase();
    let mut add = |path: &str, title: &str, art: Option<&str>| -> ResultOf<()> {
        validate(path)?;
        if (MODULE == "akaitomangas" || MODULE == "ranoa" || !filter_text(f, "scan").is_empty())
            && !title.to_lowercase().contains(&query)
        {
            return Ok(());
        }
        let image = art.map(image_path).transpose()?;
        books.push(book(path, title, image.as_deref())?);
        Ok(())
    };
    match MODULE {
        "ranoa" => {
            let catalog = payload(&page(&format!("{SITE}/manga"))?, &["/obras"])?;
            for row in array(&catalog["obras"])? {
                add(
                    required(&row["key"])?,
                    required(&row["titulo"])?,
                    row["imagen"].as_str(),
                )?;
            }
        }
        "akaitomangas" if !latest && !search => {
            let catalog = payload(&page(&format!("{SITE}/rank"))?, &["/initialProjects"])?;
            for row in array(&catalog["initialProjects"])? {
                let key = format!(
                    "{}/{}",
                    required(&row["id"])?,
                    required(&row["link"])?.trim_start_matches('/')
                );
                add(&key, required(&row["title"])?, row["cover_image"].as_str())?;
            }
        }
        "akaitomangas" => {
            let mut url = SITE.to_owned();
            if !latest {
                url.push_str(if filter_text(f, "section") == "hentai" {
                    "/hentai"
                } else {
                    "/projetos"
                });
                choices(&mut url, f, &["status", "genders", "author", "artist"]);
                parameter(&mut url, "page", &n.to_string());
            }
            let doc = page(&url)?;
            for section in doc.select(if latest { "section" } else { "body" })? {
                if latest && field(&section, "h2")?.as_deref() != Some("Últimas Atualizações") {
                    continue;
                }
                for card in section.select(if latest {
                    "a:has(h3)"
                } else {
                    "li > a:has(h3)"
                })? {
                    add(
                        local_path(&need(&card, "@href")?)?.trim_end_matches('/'),
                        &need(&card, "h3")?,
                        select(&card, "img@src")?.as_deref(),
                    )?;
                }
            }
            more = !latest
                && doc
                    .select_first(&format!("a[href$='page={}']", n + 1))?
                    .is_some();
        }
        "lectormonline" => {
            let sort = match filter_text(f, "sort") {
                "views" => "views",
                "recent_chapter" => "recent_chapter",
                "created_at" => "created_at",
                _ if latest => "recent_chapter",
                _ => "views",
            };
            let mut url = format!(
                "{SITE}/comics/__data.json?x-sveltekit-invalidated=01&page={n}&limit=30&sort={sort}"
            );
            if !q.is_empty() {
                parameter(&mut url, "q", q);
            }
            choices(&mut url, f, &["genres", "isDesc"]);
            let data = devalue(&url)?;
            let result = &data["results"];
            more = result["totalPages"]
                .as_u64()
                .is_some_and(|x| x > u64::from(n));
            for item in array(&result["comics"])? {
                add(
                    &local_path(required(&item["urlPath"])?)?,
                    required(&item["name"])?,
                    item["coverImage"].as_str(),
                )?;
            }
        }
        _ if n == 1 && !search => {
            let doc = page(&format!(
                "{SITE}/{}",
                if latest {
                    "actualizaciones"
                } else {
                    "destacados"
                }
            ))?;
            for card in doc.select("main a[href^='/manga/']")? {
                let path = local_path(&need(&card, "@href")?)?;
                let slug = path
                    .strip_prefix("manga/")
                    .ok_or(BAD)?
                    .trim_end_matches('/');
                add(
                    slug,
                    &need(&card, "h3")?,
                    select(&card, "img@src")?.as_deref(),
                )?;
            }
            more = true;
        }
        _ => {
            let scan = filter_text(f, "scan");
            let mut url = format!("{SITE}/series");
            let data = if !scan.is_empty() {
                payload(
                    &page(&format!("{SITE}/scan/{}", clean(scan)?))?,
                    &["/projects"],
                )?
            } else {
                let page_number = if search { n } else { n - 1 };
                if search {
                    if !q.is_empty() {
                        parameter(&mut url, "q", q);
                    }
                    choices(&mut url, f, &["sort", "reverse"]);
                    for genre in filter_text(f, "genre").split(',').filter(|v| !v.is_empty()) {
                        parameter(&mut url, "genre", genre);
                    }
                } else {
                    parameter(&mut url, "sort", if latest { "recent" } else { "rating" });
                }
                if page_number > 1 {
                    parameter(&mut url, "page", &page_number.to_string());
                }
                let root = payload(&page(&url)?, &["/mangas", "/total", "/pageSize"])?;
                more = root["total"].as_u64().ok_or(BAD)?
                    > u64::from(page_number).saturating_mul(root["pageSize"].as_u64().ok_or(BAD)?);
                root
            };
            for row in array(
                &data[if scan.is_empty() {
                    "mangas"
                } else {
                    "projects"
                }],
            )? {
                add(
                    required(&row["slug"])?,
                    required(&row["title"])?,
                    row["coverImage"].as_str(),
                )?;
            }
        }
    }
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}

fn document_data(path: &str) -> ResultOf<Value> {
    match MODULE {
        "ranoa" => {
            let doc = page(&format!("{SITE}/manga?obra={path}"))?;
            let data = payload(&doc, &["/obras"])?;
            let mut work = array(&data["obras"])?
                .iter()
                .find(|v| v["key"] == path)
                .ok_or(BAD)?
                .clone();
            work["description"] =
                Value::String(select(&doc, "meta[name=description]@content")?.unwrap_or_default());
            Ok(work)
        }
        "lectormonline" => devalue(&format!(
            "{SITE}/{path}/__data.json?x-sveltekit-invalidated=01"
        )),
        "akaitomangas" => payload(&page(&format!("{SITE}/{path}"))?, &["/project", "/groups"]),
        _ => payload(
            &page(&format!("{SITE}/manga/{path}"))?,
            &["/manga", "/chapters"],
        ),
    }
}
fn pick<'a>(row: &'a Value, key: &str) -> Option<&'a Value> {
    if let Some(v) = row.get(key) {
        return Some(v);
    }
    match row {
        Value::Array(a) => a.iter().find_map(|x| pick(x, key)),
        Value::Object(m) => m.values().find_map(|x| pick(x, key)),
        _ => None,
    }
}
pub fn details(path: &str) -> ResultOf<BookDetails> {
    let data = document_data(path)?;
    let (row, name, poster, text) = match MODULE {
        "akaitomangas" => (&data["project"], "title", "cover_image", "synopsis"),
        "ranoa" => (&data, "titulo", "imagen", "description"),
        "lectormonline" => (&data["comic"], "title", "coverImage", "description"),
        _ => (&data["manga"], "title", "coverImage", "description"),
    };
    let mut authors = list(&row["authors"], "name");
    authors.extend(list(&row["artists"], "name"));
    authors.extend(string(&row["author"]));
    authors.extend(string(&row["artist"]));
    let mut genres = match MODULE {
        "akaitomangas" => list(&row["genders"], "name"),
        "lectormonline" => list(&row["genres"], "name"),
        _ => list(&row["genres"], ""),
    };
    genres.extend(string(&row["type"]));
    genres.extend(string(&row["demographic"]));
    if row["isAdult"] == true {
        if !crate::MATURE {
            return Err(DENIED.into());
        }
        genres.push("+18".into());
    }
    let status =
        string(&row["status"]).or_else(|| pick(row, "data-publication-status").and_then(string));
    let art = string(&row[poster]).and_then(|raw| image_path(&raw).ok());
    let mut description = string(&row[text]);
    if MODULE == "lectormonline" {
        detail_line(
            &mut description,
            "Otros títulos",
            row["titleAlternative"].as_str().unwrap_or_default(),
        );
    }
    if MODULE == "lmtoonline" {
        detail_line(
            &mut description,
            "Otros títulos",
            &list(&row["alternativeTitles"], "").join(", "),
        );
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: scalar(&row[name])?,
        genres,
        status,
        description,
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        cover_url: cover(art.as_deref()),
    })
}
fn volumes<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
    if v.get("data-book-number").is_some() {
        out.push(v);
        return;
    }
    match v {
        Value::Object(fields) => {
            for child in fields.values() {
                volumes(child, out);
            }
        }
        Value::Array(items) => {
            for child in items {
                volumes(child, out);
            }
        }
        _ => {}
    }
}
pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if n > 1 {
        return Err("source.removed".into());
    }
    let data = document_data(path)?;
    let mut chapters = vec![];
    let mut dates = vec![];
    let mut seen = BTreeSet::new();
    let mut push = |id: &str, number: &str, title: Option<String>, date: &Value| -> ResultOf<()> {
        if !seen.insert(id.to_string()) {
            return Ok(());
        }
        let mut label = format!("Capítulo {number}");
        if let Some(t) = title {
            label.push_str(&format!(" - {t}"));
        }
        chapters.push(chapter(path, id, &label, number.parse().ok())?);
        dates.push(string(date).unwrap_or_default());
        Ok(())
    };
    match MODULE {
        "akaitomangas" => {
            for group in array(&data["groups"])? {
                for entry in array(&group["chapters"])? {
                    if matches!(entry["accessType"].as_str(), Some("VIP_ONLY" | "COINS")) {
                        continue;
                    }
                    let id = scalar(&entry["title"])?;
                    push(clean(&id)?, &id, None, &entry["created_at"])?;
                }
            }
        }
        "ranoa" => {
            let mut list = vec![];
            volumes(&data["contenido"], &mut list);
            for card in list {
                let route = required(pick(card, "href").ok_or(BAD)?)?.replace("/tomo/", "/leer/");
                for entry in array(pick(card, "chapters").ok_or(BAD)?)? {
                    let number = scalar(&entry["number"])?;
                    let num = number.strip_suffix(".0").unwrap_or(&number);
                    let id = local_path(&format!("{}/{num}", route.trim_end_matches('/')))?;
                    if !id.contains("leer/") {
                        return Err(DENIED.into());
                    }
                    push(&id, num, string(&entry["title"]), &entry["publishedAt"])?;
                }
            }
        }
        "lectormonline" => {
            for group in array(&data["comic"]["comicScans"])? {
                for entry in array(&group["chapters"])? {
                    let num = scalar(&entry["chapterNumber"])?;
                    let id = scalar(&entry["id"])?;
                    push(
                        decimal(&id)?,
                        &num,
                        string(&group["scanGroup"]["name"]),
                        &entry["releaseDate"],
                    )?;
                }
            }
        }
        _ => {
            for row in array(&data["chapters"])? {
                let slug = clean(required(&row["slug"])?)?;
                for (i, version) in array(&row["versions"])?.iter().enumerate() {
                    let id = if i == 0 {
                        slug.to_owned()
                    } else {
                        format!("{slug}?scan={}", clean(required(&version["id"])?)?)
                    };
                    let mut groups = list(&version["contributorGroupNames"], "");
                    if !version["contributorGroupNames"].is_array() {
                        groups = list(&row["groupNames"], "");
                    }
                    let mut title = string(&row["title"]).unwrap_or_default();
                    if !groups.is_empty() {
                        title.push_str(&format!(" ({})", groups.join(", ")));
                    }
                    push(
                        &id,
                        &scalar(&row["number"])?,
                        (!title.is_empty()).then_some(title),
                        &version["publishedAt"],
                    )?;
                }
            }
        }
    }
    times(&mut chapters, &dates, None)?;
    chapters.sort_by(|a, b| {
        a.number
            .unwrap_or_default()
            .total_cmp(&b.number.unwrap_or_default())
    });
    if chapters.is_empty() {
        return Err(DENIED.into());
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}
pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let (data, field) = match MODULE {
        "lectormonline" => {
            let data = devalue(&format!(
                "{SITE}/{path}/chapters/{}/__data.json?x-sveltekit-invalidated=01",
                decimal(id)?
            ))?;
            return direct(
                array(&data["chapter"]["url_pages"])?
                    .iter()
                    .map(|v| image_path(required(v)?))
                    .collect::<ResultOf<Vec<_>>>()?,
            );
        }
        "akaitomangas" => (
            payload(
                &page(&format!("{SITE}/{path}/capitulo/{}", clean(id)?))?,
                &["/pages/0/photo", "/pages/0/pageNumber"],
            )?,
            "photo",
        ),
        "ranoa" => (
            payload(
                &page(&format!("{SITE}/{id}"))?,
                &["/chapterId", "/pages/0/imageUrl"],
            )?,
            "imageUrl",
        ),
        _ => (
            payload(&page(&format!("{SITE}/manga/{path}/{id}"))?, &["/pages/0"])?,
            "",
        ),
    };
    let mut entries = array(&data["pages"])?.iter().collect::<Vec<_>>();
    if MODULE == "akaitomangas" {
        entries.sort_by_key(|v| v["pageNumber"].as_u64());
    }
    direct(
        entries
            .into_iter()
            .map(|v| image_path(required(if field.is_empty() { v } else { &v[field] })?))
            .collect::<ResultOf<Vec<_>>>()?,
    )
}
