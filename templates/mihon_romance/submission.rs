//! Apache-2.0. Keiyoushi pt/hqnow, pt/taiyo and es/mangako at 79b9d048914d.
//! Only the read operations listed below may POST to the guest's declared API.
use crate::{MODULE, ORIGINS, SITE, reader::*, shared::*};

inputs!(
    public_link,
    link_text,
    detail_line,
    clean,
    complete_index,
    times,
    option_fields,
    string,
    scalar,
    list,
);

use serde_json::json as object;
use std::collections::BTreeSet;

const TAIYO: &str = "https://api.taiyo.moe";
fn send(url: &str, kind: &str, body: String) -> ResultOf<Value> {
    if !ORIGINS.contains(&origin(url)?) || body.len() > 8192 {
        return Err(DENIED.into());
    }
    let mut req = HostHttpRequest::post(url.to_string(), body);
    req.allow_redirects = false;
    req.use_cookies = false;
    req.headers.insert("Content-Type".into(), kind.into());
    req.headers
        .insert("Accept".into(), "application/json".into());
    let response = omnira_source_sdk::host::http::request(&req)?;
    if response.final_url != url {
        return Err(DENIED.into());
    }
    match response.status {
        200 if response.body.len() <= 2 * 1024 * 1024 => {
            serde_json::from_str(&response.body).map_err(|_| BAD.into())
        }
        200 => Err(LIMIT.into()),
        401 | 403 => Err(DENIED.into()),
        429 => Err("source.rate_limited".into()),
        _ => Err("source.unavailable".into()),
    }
}
fn graph(method: &str, vars: Value) -> ResultOf<Value> {
    let query = match method {
        "getHqsByFilters" => {
            "query getHqsByFilters($orderByViews:Boolean,$limit:Int,$loadCovers:Boolean){ getHqsByFilters(orderByViews:$orderByViews,limit:$limit,loadCovers:$loadCovers){id name hqCover} }"
        }
        "getHqsByName" => {
            "query getHqsByName($name:String!){getHqsByName(name:$name){id name hqCover}}"
        }
        "getRecentlyUpdatedHqs" => {
            "query getRecentlyUpdatedHqs{getRecentlyUpdatedHqs{id name hqCover}}"
        }
        "getHqsById" => {
            "query getHqsById($id:Int!){getHqsById(id:$id){id name hqCover publisherName synopsis status capitulos{id name number}}}"
        }
        "getChapterById" => {
            "query getChapterById($chapterId:Int!){getChapterById(chapterId:$chapterId){pictures{pictureUrl}}}"
        }
        _ => return Err(UNSUPPORTED.into()),
    };
    let body = object!({"operationName":method,"variables":vars,"query":query});
    let mut result = send(
        "https://admin.hq-now.com/graphql",
        "application/json",
        body.to_string(),
    )?;
    if !result["errors"].is_null() {
        return Err("source.unavailable".into());
    }
    Ok(result["data"][method].take())
}
fn form(endpoint: &str, fields: &[(&str, &str)]) -> ResultOf<Value> {
    let url = format!("https://api.mangako.xyz/api/v1/{endpoint}");
    let boundary = "OmniraMangaKoForm";
    let mut body = String::new();
    for (key, value) in fields {
        if value.contains(['\r', '\n']) || value.contains(boundary) {
            return Err(BAD.into());
        }
        body.push_str(&format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{key}\"\r\n\r\n{value}\r\n"
        ));
    }
    body.push_str(&format!("--{boundary}--\r\n"));
    send(
        &url,
        &format!("multipart/form-data; boundary={boundary}"),
        body,
    )
}
pub fn filters() -> Vec<FilterDef> {
    match MODULE {
        "taiyo" => option_fields(&[
            ("sort", "Ordenar"),
            ("contentRating", "Classificação"),
            ("status", "Estado"),
            ("type", "Tipo"),
            ("demography", "Demografia"),
        ]),
        "mangako" => option_fields(&[("sort", "Ordenar por")]),
        _ => vec![],
    }
}
pub fn validate(path: &str) -> ResultOf<()> {
    if MODULE == "taiyo" {
        clean(path)?;
    } else {
        decimal(path)?;
    }
    Ok(())
}
fn more(data: &Value, n: u32) -> bool {
    let meta = &data["meta"];
    let Some(total) = meta["total"].as_u64() else {
        return data["data"].as_array().is_some_and(|v| !v.is_empty());
    };
    u64::from(n) * meta["perPage"].as_u64().unwrap_or(20) < total
}
fn portuguese(row: &Value) -> bool {
    row["language"]
        .as_str()
        .unwrap_or("pt_br")
        .eq_ignore_ascii_case("pt_br")
        && row["isExternal"] != true
}
fn ko_parent(reader: &Value) -> ResultOf<&str> {
    if reader["lock"]["locked"] != false {
        return Err(DENIED.into());
    }
    let link = required(&reader["title"]["titleLink"])?;
    decimal(
        link.strip_prefix("/title/")
            .ok_or(BAD)?
            .split('/')
            .next()
            .ok_or(BAD)?,
    )
}

fn ko_link(input: &str, n: u32) -> ResultOf<BookPage> {
    let tail = public_link(input, &["www.mangako.xyz"])?;
    let parts: Vec<_> = tail
        .split('?')
        .next()
        .ok_or(BAD)?
        .trim_end_matches('/')
        .split('/')
        .collect();
    match parts.as_slice() {
        ["searcher", "type", "popular", ..] => catalog("popular", "", n, &[]),
        ["searcher", "type", "chapters", ..] => catalog("latest", "", n, &[]),
        ["searcher"] | ["searcher", "type", ..] => catalog("search", "", n, &[]),
        ["searcher", term, ..] => catalog("search", &link_text(term)?, n, &[]),
        _ if n != 1 => Ok(BookPage {
            books: vec![],
            has_next_page: false,
        }),
        ["title", id, ..] => Ok(one_book(details(decimal(id)?)?)),
        ["chapter", id, ..] => {
            let reader = form("chapter", &[("dataId", decimal(id)?)])?;
            Ok(one_book(details(ko_parent(&reader)?)?))
        }
        ["scan", id, ..] => {
            let data = form("scan/public", &[("scanId", decimal(id)?)])?;
            let mut books = vec![];
            for entry in array(&data["titles"])? {
                let key = scalar(&entry["titleDataId"])?;
                books.push(book(
                    decimal(&key)?,
                    required(&entry["title"])?,
                    entry["photo"].as_str(),
                )?);
            }
            Ok(BookPage {
                books,
                has_next_page: false,
            })
        }
        _ => Err(DENIED.into()),
    }
}

pub fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    if MODULE == "mangako" && mode == "search" && q.starts_with("https://") {
        return ko_link(q, n);
    }
    let latest = mode == "latest";
    let popular = mode == "popular";
    let (rows, more, id, title, cover) = match MODULE {
        "hqnow" => {
            if n > 1 {
                return Err("source.removed".into());
            }
            let data = if latest {
                graph("getRecentlyUpdatedHqs", object!({}))?
            } else if popular {
                graph(
                    "getHqsByFilters",
                    object!({"orderByViews":true,"loadCovers":true,"limit":300}),
                )?
            } else {
                graph("getHqsByName", object!({"name":q}))?
            };
            (data, false, "id", "name", "hqCover")
        }
        "mangako" => {
            let sort = filter_text(f, "sort");
            let option = if popular || sort == "popular" {
                "Nombre"
            } else if sort == "Más antiguos" {
                "Más antiguos"
            } else {
                "Más recientes"
            };
            let page = n.to_string();
            let mut fields = vec![
                ("inputSearch", q),
                ("numberPage", page.as_str()),
                ("optionSelected", option),
            ];
            if latest {
                fields.push(("type", "chapters"));
            } else if popular || sort == "popular" {
                fields.push(("type", "popular"));
            }
            let mut data = form(
                if fields.len() == 3 {
                    "searcher/search"
                } else {
                    "searcher/type/search"
                },
                &fields,
            )?;
            let more = array(&data["pages"])?
                .iter()
                .any(|v| v["number"].as_u64().is_some_and(|x| x > u64::from(n)));
            (
                data["datas"].take(),
                more,
                if latest { "titleDataId" } else { "dataId" },
                "title",
                "photo",
            )
        }
        _ if latest => {
            let mut data = xhr_json(&format!(
                "{TAIYO}/chapters/latest?page={n}&perPage=100&contentRating=NORMAL%2CSUGGESTIVE%2CNSFW&language=pt_br"
            ))?;
            let next = more(&data, n);
            (
                data["data"].take(),
                next,
                "mediaId",
                "mediaTitle",
                "mediaCoverUrl",
            )
        }
        _ => {
            let mut args = object!({"page":n,"perPage":24,"filter":{"contentRating":{"in":["NORMAL","SUGGESTIVE","NSFW"]}}});
            if !q.is_empty() {
                args["q"] = Value::String(q.into());
            }
            for key in ["type", "status", "demography", "contentRating"] {
                let values: Vec<_> = filter_text(f, key)
                    .split(',')
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
                    .collect();
                if !values.is_empty() {
                    args["filter"][key] = object!({"in":values});
                }
            }
            let order = if popular {
                "libraryCount"
            } else {
                filter_text(f, "sort")
            };
            if matches!(
                order,
                "libraryCount" | "updatedAt" | "createdAt" | "chapterCount" | "mainTitle"
            ) {
                let direction = if order == "mainTitle" { "asc" } else { "desc" };
                args["sort"] = object!([{"field":order,"order":direction}]);
            }
            let mut data = send(
                &format!("{TAIYO}/medias/search"),
                "application/json",
                args.to_string(),
            )?;
            let next = more(&data, n);
            (data["data"].take(), next, "id", "mainTitle", "coverUrl")
        }
    };
    let mut seen = BTreeSet::new();
    let mut books = vec![];
    for row in array(&rows)? {
        if MODULE == "taiyo" && latest && !portuguese(row) {
            continue;
        }
        let key = scalar(&row[id])?;
        validate(&key)?;
        if !seen.insert(key.clone()) {
            continue;
        }
        let name = if title == "mainTitle" {
            string(&row[title]["title"])
                .or_else(|| string(&row["titles"][0]))
                .ok_or(BAD)?
        } else {
            scalar(&row[title])?
        };
        books.push(book(&key, &name, row[cover].as_str())?);
    }
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}
fn hq(path: &str) -> ResultOf<Value> {
    let id = path.parse::<u32>().map_err(|_| BAD)?;
    let mut data = graph("getHqsById", object!({"id":id}))?;
    if data[0]["id"] != id {
        return Err(DENIED.into());
    }
    Ok(data[0].take())
}
fn main_field(data: &Value, flag: &str, key: &str) -> Option<String> {
    let rows = data.as_array()?;
    let row = rows
        .iter()
        .find(|row| row[flag] == true)
        .or_else(|| rows.first())?;
    string(&row[key])
}
pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    if MODULE == "hqnow" {
        let row = hq(path)?;
        return Ok(BookDetails {
            key,
            title: scalar(&row["name"])?,
            author: string(&row["publisherName"]),
            genres: vec![],
            status: string(&row["status"]),
            description: string(&row["synopsis"]),
            cover_url: cover(row["hqCover"].as_str()),
        });
    }
    if MODULE == "mangako" {
        let data = form("title", &[("dataId", path)])?;
        let row = &data["datas"]["infoTitle"];
        let text = |key: &str| string(&row[key]).filter(|v| v != "no_tiene");
        let mut description = text("description");
        detail_line(
            &mut description,
            "Otros títulos",
            &list(&row["names"], "name").join(", "),
        );
        detail_line(
            &mut description,
            "Scans",
            &list(&row["scans"], "scan").join(", "),
        );
        let mut genres = list(&row["genres"], "");
        genres.extend(text("type"));
        return Ok(BookDetails {
            key,
            title: scalar(&row["title"])?,
            author: text("author"),
            genres,
            status: text("status"),
            description,
            cover_url: cover(text("cover").as_deref()),
        });
    }
    let data = xhr_json(&format!("{TAIYO}/medias/{path}"))?;
    let row = &data["data"];
    let authors = array(&row["staffs"])?
        .iter()
        .filter(|v| matches!(v["role"].as_str(), Some("AUTHOR" | "ARTIST")))
        .filter_map(|v| string(&v["name"]))
        .collect::<Vec<_>>()
        .join(", ");
    let genres = array(&row["tags"])?
        .iter()
        .filter(|v| v["isSpoiler"] != true)
        .filter_map(|v| string(&v["key"]))
        .collect();
    Ok(BookDetails {
        key,
        title: main_field(&row["titles"], "isMainTitle", "title").ok_or(BAD)?,
        author: (!authors.is_empty()).then_some(authors),
        genres,
        status: string(&row["status"]),
        description: string(&row["synopsis"]["pt_br"]).or_else(|| string(&row["synopsis"]["en"])),
        cover_url: cover(main_field(&row["covers"], "isMainCover", "url").as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if MODULE == "mangako" {
        return complete_index(path, n, index_page);
    }
    index_page(path, n)
}
fn index_page(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let (entries, next) = match MODULE {
        "hqnow" => {
            if n != 1 {
                return Err("source.removed".into());
            }
            let data = hq(path)?;
            (array(&data["capitulos"])?.to_vec(), false)
        }
        "mangako" => {
            let data = if n == 1 {
                form("title", &[("dataId", path)])?
            } else {
                form(
                    "title/chapters",
                    &[
                        ("dataId", path),
                        ("page", &n.to_string()),
                        ("order", "DESC"),
                    ],
                )?
            };
            let rows = &data["chapters"]["chapters"];
            let mut entries = vec![];
            for volume in array(&rows["volume"])? {
                entries.extend_from_slice(array(&volume["chapters"])?);
            }
            (
                entries,
                rows["pagination"]["totalPages"]
                    .as_u64()
                    .is_some_and(|v| v > u64::from(n)),
            )
        }
        _ => {
            let data = xhr_json(&format!(
                "{TAIYO}/medias/{path}/chapters?page={n}&perPage=100&contentRating=NORMAL%2CSUGGESTIVE%2CNSFW%2CNSFL"
            ))?;
            (array(&data["data"])?.to_vec(), more(&data, n))
        }
    };
    let mut dates = vec![];
    let mut chapters = vec![];
    for row in entries {
        if row["locked"] == true || MODULE == "taiyo" && !portuguese(&row) {
            continue;
        }
        let (key, number, title, date) = match MODULE {
            "hqnow" => ("id", "number", "name", ""),
            "mangako" => ("dataId", "chapter", "title", "publication"),
            _ => ("id", "number", "title", "createdAt"),
        };
        let id = scalar(&row[key])?;
        let num = scalar(&row[number])?;
        let mut label = if MODULE == "hqnow" {
            format!("#{num}")
        } else {
            format!("Cap. {num}")
        };
        if let Some(vol) = string(&row["volume"]) {
            label = format!("Vol.{vol} {label}");
        }
        if let Some(name) = string(&row[title]).filter(|v| v != "no_tiene") {
            label.push_str(&format!(" - {name}"));
        }
        let groups = if MODULE == "mangako" {
            list(&row["scans"], "scan")
        } else {
            list(&row["groups"], "name")
        };
        if !groups.is_empty() {
            label.push_str(&format!(" ({})", groups.join(", ")));
        }
        chapters.push(chapter(path, clean(&id)?, &label, num.parse().ok())?);
        dates.push(string(&row[date]).unwrap_or_default());
    }
    times(&mut chapters, &dates, None)?;
    chapters.sort_by(|a, b| {
        a.number
            .unwrap_or_default()
            .total_cmp(&b.number.unwrap_or_default())
    });
    Ok(ChapterPage {
        chapters,
        has_next_page: next,
    })
}
pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    clean(id)?;
    let (rows, key) = match MODULE {
        "hqnow" => {
            let chapter = id.parse::<u32>().map_err(|_| BAD)?;
            (
                graph("getChapterById", object!({"chapterId":chapter}))?["pictures"].take(),
                "pictureUrl",
            )
        }
        "mangako" => {
            let mut data = form("chapter", &[("dataId", decimal(id)?)])?;
            if ko_parent(&data)? != path {
                return Err(DENIED.into());
            }
            (data["images"].take(), "")
        }
        _ => (
            xhr_json(&format!("{TAIYO}/chapters/{id}"))?["data"]["pages"].take(),
            "url",
        ),
    };
    direct(
        array(&rows)?
            .iter()
            .map(|row| {
                image(
                    SITE,
                    required(if key.is_empty() { row } else { &row[key] })?,
                )
            })
            .collect::<ResultOf<Vec<_>>>()?,
    )
}
