//! Public Blogger feed and post adapters, Apache-2.0. See credited module list.
use crate::{ART, MODULE, NAME, SITE, reader::*, shared::*};

inputs!(
    public,
    page,
    public_link,
    fold_latin,
    select,
    at,
    route,
    times,
    gallery,
    string,
    scalar,
);

use omnira_source_sdk::simple::encode_query_component;

pub fn filters() -> Vec<FilterDef> {
    Vec::new()
}

fn fixed() -> Option<(&'static str, &'static str)> {
    match MODULE {
        "oduto" => Some(("مانجا بوروتو", "BORUTO: Two Blue Vortex")),
        "sinergiasincontrol" => Some(("feeds/posts/default", NAME)),
        _ => None,
    }
}
pub fn validate(path: &str) -> ResultOf<()> {
    if let Some((key, _)) = fixed() {
        return if path == key {
            Ok(())
        } else {
            Err(DENIED.into())
        };
    }
    if !dated(path) || local_path(&format!("/{path}"))? != path {
        return Err(DENIED.into());
    }
    Ok(())
}

fn dated(path: &str) -> bool {
    let parts: Vec<_> = path.split('/').collect();
    parts.len() == 3
        && parts[0].len() == 4
        && parts[1].len() == 2
        && decimal(parts[0]).is_ok()
        && decimal(parts[1]).is_ok()
        && parts[2].ends_with(".html")
}

fn feed(n: u32, size: u32) -> ResultOf<Value> {
    let index = (n - 1) * size + 1;
    let url = if MODULE == "oduto" {
        format!(
            "{SITE}/feeds/posts/summary/-/{}?alt=json&max-results=500",
            encode_query_component("مانجا بوروتو")
        )
    } else if MODULE == "bendezomnihero" {
        format!("{SITE}/feeds/posts/default?alt=json&max-results={size}&start-index={index}")
    } else {
        format!("{SITE}/feeds/posts/default?alt=json&start-index={index}&max-results={size}")
    };
    let mut data = json(&url)?;
    Ok(data["feed"].take())
}

fn post_path(row: &Value) -> ResultOf<String> {
    let link = array(&row["link"])?
        .iter()
        .find(|v| v["rel"] == "alternate")
        .ok_or(BAD)?;
    route(SITE, required(&link["href"])?)
}

fn card(row: &Value) -> ResultOf<Option<BookDetails>> {
    let Some(body) = string(&row["content"]["$t"]) else {
        return Ok(None);
    };
    let doc = public(Node::parse(&body)?)?;
    let images = doc.select("img[src^='https://blogger.googleusercontent.com/']")?;
    if images.len() < 20 {
        return Ok(None);
    }
    let path = post_path(row)?;
    validate(&path)?;
    let raw = need(&images[0], "@src")?;
    Ok(Some(BookDetails {
        key: format!("{SITE}/{path}"),
        title: scalar(&row["title"]["$t"])?,
        status: Some("Completed".into()),
        cover_url: cover(Some(&raw)),
        description: None,
        author: None,
        genres: vec![],
    }))
}

fn post_page(path: &str) -> ResultOf<Node> {
    let url = format!("{SITE}/{path}?m=1");
    let doc = page(&url)?;
    // A content warning requires the user to stop here. Never retry through
    // the alternate feed or submit a consent cookie on the user's behalf.
    let html = doc.outer_html().to_ascii_lowercase();
    let text = fold_latin(&doc.text());
    if doc
        .select_first("form[action*='blogger.com/blogin.g'], form[action*='content_warning']")?
        .is_some()
        || [
            "content_warning",
            "content-warning",
            "contentwarning",
            "sensitive-content",
            "adult_content",
            "adult-content",
            "blogin.g",
        ]
        .iter()
        .any(|&v| html.contains(v))
        || [
            "sensitive content",
            "content warning",
            "adult content",
            "advertencia de contenido",
            "aviso de contenido",
            "contenido sensible",
            "contenido para adultos",
            "confirmar tu edad",
            "verifica tu edad",
            "age verification",
        ]
        .iter()
        .any(|&v| text.contains(v))
        || doc.select_first(".post-body")?.is_none()
    {
        return Err(DENIED.into());
    }
    Ok(doc)
}

fn original(raw: String) -> ResultOf<String> {
    let site = origin(&raw)?;
    if !(site.ends_with(".googleusercontent.com") || site.ends_with(".bp.blogspot.com"))
        || raw.contains('?')
    {
        return Ok(raw);
    }
    let is_size = |part: &str| {
        matches!(part.as_bytes().first(), Some(b's' | b'w'))
            || (MODULE == "novelaschafas" && part.starts_with('h'))
    };
    let mut url = raw;
    if let Some((directory, name)) = url.rsplit_once('/')
        && let Some((root, size)) = directory.rsplit_once('/')
        && is_size(size)
        && size.as_bytes().get(1).is_some_and(u8::is_ascii_digit)
    {
        url = format!("{root}/s0/{name}");
    }
    if MODULE == "sinergiasincontrol"
        && let Some((prefix, size)) = url.rsplit_once('=')
        && is_size(size)
        && size.as_bytes().get(1).is_some_and(u8::is_ascii_digit)
        && !size.contains('/')
    {
        url = format!("{prefix}=s0");
    }
    Ok(url)
}

fn novelas_info(path: &str, doc: &Node) -> ResultOf<BookDetails> {
    let body = doc.select_first(".post-body")?.ok_or(BAD)?;
    let mut synopsis = body.text();
    let status = match fold_latin(&synopsis)
        .split('#')
        .skip(1)
        .map(str::trim)
        .find(|s| {
            s.starts_with("finalizado")
                || s.starts_with("en emision")
                || s.starts_with("en traduccion")
        }) {
        Some(v) if v.starts_with("finalizado") => Some("Completed".into()),
        Some(_) => Some("Ongoing".into()),
        None => None,
    };
    for link in body.select("a[href]")? {
        if !href(&link).is_ok_and(|p| dated(&p)) {
            continue;
        }
        let text = link.text();
        if !text.trim().is_empty()
            && let Some(at) = synopsis.find(text.trim())
        {
            synopsis.truncate(at);
        }
        break;
    }
    let synopsis = synopsis.trim().trim_end_matches(['*', ':']).trim();
    let synopsis = if fold_latin(synopsis).ends_with("capitulos") {
        let mut chars = synopsis.chars();
        for _ in 0..9 {
            chars.next_back();
        }
        chars.as_str().trim_end_matches([' ', '*', '\n'])
    } else {
        synopsis
    };
    let art = select(&body, "img@src")?.map(original).transpose()?;
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: need(doc, ".post-title")?,
        cover_url: cover(art.as_deref()),
        author: None,
        status,
        description: (!synopsis.is_empty()).then(|| synopsis.to_owned()),
        genres: vec![],
    })
}

fn novelas_catalog(q: &str, n: u32) -> ResultOf<BookPage> {
    let mut books = vec![];
    if n != 1 {
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let linked = if q.starts_with("https://") {
        let target = public_link(q, &[])?.split('?').next().ok_or(DENIED)?;
        if target == "p/mangas.html" {
            None
        } else {
            validate(target)?;
            Some(target)
        }
    } else {
        None
    };
    let query = if q.starts_with("https://") {
        String::new()
    } else {
        fold_latin(q)
    };
    let doc = post_page("p/mangas.html")?;
    let mut seen = std::collections::BTreeSet::new();
    let mut paths = vec![];
    for row in doc.select(".post-body a.tarjeta-novel")? {
        let path = href(&row)?;
        validate(&path)?;
        if !seen.insert(path.clone()) {
            continue;
        }
        if let Some(target) = linked {
            if path == target {
                return Ok(one_book(details(&path)?));
            }
            paths.push(path);
            continue;
        }
        let title = need(&row, ".titulo-novel")?;
        if !fold_latin(&title).contains(&query) {
            continue;
        }
        let art = select(&row, "img@src")?.map(original).transpose()?;
        books.push(book(&path, &title, art.as_deref())?);
    }
    if let Some(target) = linked {
        for (i, path) in paths.iter().enumerate() {
            if i >= 6 {
                return Err(LIMIT.into());
            }
            let doc = post_page(path)?;
            if doc
                .select(".post-body a[href]")?
                .iter()
                .any(|a| href(a).is_ok_and(|p| p == target))
            {
                return Ok(one_book(novelas_info(path, &doc)?));
            }
        }
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

fn post_month(id: &str) -> String {
    let mut parts = id.split('/');
    let Some(year) = parts
        .next()
        .and_then(|v| v.parse::<u32>().ok())
        .filter(|v| (2007..=9999).contains(v))
    else {
        return String::new();
    };
    let Some(month) = parts
        .next()
        .and_then(|v| v.parse::<u32>().ok())
        .filter(|v| (1..=12).contains(v))
    else {
        return String::new();
    };
    // First day at midnight in the blog's Los Angeles time zone. Since
    // 2007 the transitions occur after midnight in March and November.
    let offset = if (4..=11).contains(&month) {
        "-07:00"
    } else {
        "-08:00"
    };
    format!("{year:04}-{month:02}-01T00:00:00{offset}")
}

pub fn catalog(_: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    if MODULE == "novelaschafas" {
        return novelas_catalog(q, n);
    }
    let mut books = vec![];
    let matches = |s: &str| s.to_lowercase().contains(&q.to_lowercase());
    let mut has_next_page = false;
    if let Some((key, title)) = fixed() {
        let linked = MODULE == "sinergiasincontrol"
            && (q == SITE
                || q == format!("{SITE}/")
                || (q.starts_with("https://") && public_link(q, &[]).is_ok()));
        if n == 1 && (MODULE == "oduto" || linked || matches(title)) {
            books.push(book(key, title, Some(ART))?);
        }
    } else if q.starts_with("https://") {
        if n == 1 {
            let path = public_link(q, &[])?.split('?').next().ok_or(DENIED)?;
            validate(path)?;
            return Ok(one_book(details(path)?));
        }
    } else {
        if n > 6 {
            return Err(LIMIT.into());
        }
        let rows = feed(n, 500)?;
        let entries = array(&rows["entry"])?;
        let mut seen = std::collections::BTreeSet::new();
        for row in entries {
            if let Some(item) = card(row)?
                && matches(&item.title)
                && seen.insert(item.key.clone())
            {
                books.push(book(
                    &post_path(row)?,
                    &item.title,
                    item.cover_url.as_deref(),
                )?);
            }
        }
        has_next_page = entries.len() == 500 && n < 6;
    }
    Ok(BookPage {
        books,
        has_next_page,
    })
}

fn one_shot(path: &str) -> ResultOf<(BookDetails, String)> {
    for n in 1..=6 {
        let data = feed(n, 500)?;
        let rows = array(&data["entry"])?;
        for row in rows {
            if post_path(row)? == path {
                return Ok((
                    card(row)?.ok_or(DENIED)?,
                    string(&row["published"]["$t"]).unwrap_or_default(),
                ));
            }
        }
        if rows.len() < 500 {
            return Err(BAD.into());
        }
    }
    Err(LIMIT.into())
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    if let Some((_, title)) = fixed() {
        let arabic = MODULE == "oduto";
        return Ok(BookDetails {
            key,title:title.into(),cover_url:cover(Some(ART)),
            status:arabic.then(||"Ongoing".into()),
            author:Some(if arabic {"Masashi Kishimoto"} else {"Ender Wiggins"}.into()),
            genres:if arabic { ["شونين","دراما","خيال","أكشن","نينجا"].map(String::from).to_vec() } else { vec![] },
            description:(!arabic).then(||"Tira cómica sobre informática, frikis y sus frikismos, geeks, política y actualidad.".into()),
        });
    }
    if MODULE == "bendezomnihero" {
        return Ok(one_shot(path)?.0);
    }
    novelas_info(path, &post_page(path)?)
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    let mut dates = vec![];
    if n != 1 {
        return Err("source.removed".into());
    }
    let mut seen = std::collections::BTreeSet::new();
    if MODULE == "bendezomnihero" {
        let (_, date) = one_shot(path)?;
        chapters.push(chapter(path, path, "Oneshot", Some(1.))?);
        dates.push(date);
    } else if MODULE == "novelaschafas" {
        let doc = post_page(path)?;
        for row in doc.select(".post-body a[href]")? {
            let Ok(id) = href(&row) else {
                continue;
            };
            let text = row.text();
            let text = text.trim();
            if !dated(&id) || text.is_empty() || !seen.insert(id.clone()) {
                continue;
            }
            let num = text.parse::<f32>().ok().filter(|v| v.is_finite());
            let title = if num.is_some() {
                format!("Capítulo {text}")
            } else {
                text.into()
            };
            chapters.push(chapter(path, &id, &title, num)?);
            dates.push(post_month(&id));
        }
    } else {
        for index in 1..=8 {
            let data = feed(index, 150)?;
            let rows = array(&data["entry"])?;
            let total =
                string(&data["openSearch$totalResults"]["$t"]).and_then(|s| s.parse::<u32>().ok());
            for row in rows {
                if MODULE == "sinergiasincontrol"
                    && !row["content"]["$t"]
                        .as_str()
                        .is_some_and(|v| v.contains("<img"))
                {
                    continue;
                }
                let id = post_path(row)?;
                if !seen.insert(id.clone()) {
                    continue;
                }
                let date = string(&row["published"]["$t"]).unwrap_or_default();
                let raw = string(&row["title"]["$t"]).unwrap_or_default();
                let mut title = if raw.trim().is_empty() {
                    date.split('T').next().unwrap_or_default().to_string()
                } else {
                    raw.trim().to_owned()
                };
                if MODULE == "oduto" {
                    title.push('\u{200f}');
                }
                chapters.push(chapter(path, &id, &title, None)?);
                dates.push(date);
            }
            if MODULE != "sinergiasincontrol" || total.ok_or(BAD)? <= index * 150 {
                break;
            }
            if rows.is_empty() {
                return Err(BAD.into());
            }
            if index == 8 {
                return Err(LIMIT.into());
            }
        }
    }
    times(&mut chapters, &dates, None)?;
    if matches!(MODULE, "oduto" | "sinergiasincontrol") {
        chapters.reverse();
    }
    if MODULE == "sinergiasincontrol" {
        for (i, part) in chapters.iter_mut().enumerate() {
            part.number = Some((i + 1) as f32);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let url = format!("{SITE}/{id}");
    let doc = if MODULE == "novelaschafas" {
        post_page(id)?
    } else {
        page(&url)?
    };
    if MODULE == "oduto" {
        return gallery(&doc, &url, "div#post-body img", "src");
    }
    let mut links = vec![];
    let mut excluded = std::collections::BTreeSet::new();
    if MODULE == "sinergiasincontrol" {
        for img in doc.select(".post-body [rel=license] > img")? {
            if let Some(raw) = img.attr("src") {
                excluded.insert(raw);
            }
        }
    } else if MODULE == "novelaschafas" {
        for a in doc.select(".post-body a[href]")? {
            let dst = a.attr("href").and_then(|v| at(&url, &v).ok());
            for img in a.select("img[src]")? {
                let raw = need(&img, "@src")?;
                let src = at(&url, &raw)?;
                if dst.as_deref().and_then(|s| origin(s).ok()) != Some(origin(&src)?) {
                    excluded.insert(raw);
                }
            }
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    for img in doc.select(".post-body img[src]")? {
        let raw = need(
            &img,
            if MODULE == "bendezomnihero" {
                "@data-src|src"
            } else {
                "@src"
            },
        )?;
        if excluded.contains(&raw) {
            continue;
        }
        let link = original(at(&url, &raw)?)?;
        if MODULE == "bendezomnihero" {
            let site = origin(&link)?;
            if site != "https://blogger.googleusercontent.com"
                && !site.ends_with(".bp.blogspot.com")
            {
                continue;
            }
            if !seen.insert(link.clone()) {
                continue;
            }
        }
        links.push(link);
    }
    direct(links)
}
