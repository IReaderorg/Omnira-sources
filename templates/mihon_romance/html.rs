//! Static HTML readers. Each extension supplies its own routes and layout.
//! Apache-2.0, adapted from the Keiyoushi sources credited at the guest root.
use crate::{reader::*, shared::*, MODULE, SITE, CONFIG};
use std::collections::BTreeSet;

pub struct Layout {
    pub routes: [&'static str; 3],
    pub cards: [&'static str; 4],
    pub next: &'static str,
    pub prefix: &'static str,
    pub info: [&'static str; 6],
    pub chapters: [&'static str; 4],
    pub images: [&'static str; 2],
    pub filters: &'static [(&'static str, &'static str)],
    pub ascending: bool,
}

pub fn filters() -> Vec<FilterDef> { option_fields(CONFIG.filters) }

pub fn validate(path: &str) -> ResultOf<()> {
    if path.contains("/episode/") || !path.starts_with(CONFIG.prefix) || path == CONFIG.prefix ||
        local_path(&format!("{SITE}/{path}"))? != path { return Err(DENIED.into()); }
    Ok(())
}

fn form(url: &mut String, f: &[FilterValue]) -> ResultOf<()> {
    for input in f.iter().filter(|v| !v.value.trim().is_empty()) {
        if MODULE == "montetai" && input.id == "options" {
            let doc = page(&format!("{SITE}/obras/"))?;
            let selects = doc.select("form.mtv-filters select")?;
            for pair in input.value.split(',') {
                let (field, value) = pair.trim().split_once('=').ok_or(BAD)?;
                let node = selects.iter().find(|s| s.attr("name").as_deref() == Some(field)).ok_or(BAD)?;
                let opt = node.select("option")?.into_iter().find(|v|
                    v.text().trim() == value || v.attr("value").as_deref() == Some(value)).ok_or(BAD)?;
                parameter(url, field, &opt.attr("value").ok_or(BAD)?);
            }
        } else if input.id.ends_with("[]") {
            for token in input.value.split(',') { parameter(url, &input.id, token.trim()); }
        } else { parameter(url, &input.id, input.value.trim()); }
    }
    Ok(())
}

pub fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    let tpl = CONFIG.routes[match mode { "popular" => 0, "latest" => 1, _ => 2 }];
    if tpl.is_empty() { return Err(UNSUPPORTED.into()); }
    if n != 1 && !tpl.contains("{page") && !matches!(MODULE, "dassouscan" | "montetai") {
        return Ok(BookPage { books: vec![], has_next_page: false });
    }
    let mut url = format!("{SITE}{}", params(tpl, n, q));
    if mode == "search" {
        if MODULE == "montetai" && !q.is_empty() { parameter(&mut url, "s", q); }
        if MODULE == "spnmanga" && filter_text(f, "sort").is_empty() { parameter(&mut url, "sort", "popular"); }
        form(&mut url, f)?;
    }
    if MODULE == "montetai" { parameter(&mut url, "mt_page", &n.to_string()); }
    if MODULE == "dassouscan" && n > 1 { parameter(&mut url, "page", &n.to_string()); }
    let doc = page(&url)?;
    let [mut rows, mut link, title, mut cover_rule] = CONFIG.cards;
    if MODULE == "furyosquad" && mode == "latest" {
        rows = "table.table-striped tr";
        link = "span.fs-comic-title a@href";
        cover_rule = "img.fs-chap-img@src";
    }
    let mut nodes = doc.select(rows)?;
    if MODULE == "chaostrad" && mode == "latest" {
        nodes.sort_by_key(|v| std::cmp::Reverse(v.attr("data-date").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0)));
    }
    let mut seen = BTreeSet::new();
    let mut books = Vec::new();
    for node in nodes {
        if !shown(&node)? { continue; }
        let Some(href) = select(&node, link)? else { continue; };
        let Some(title) = select(&node, title)? else { continue; };
        if mode == "search" && !tpl.contains("{query}") && MODULE != "montetai" &&
            !title.to_lowercase().contains(&q.to_lowercase()) { continue; }
        let path = route(&url, &href)?;
        if !path.starts_with(CONFIG.prefix) || !seen.insert(path.clone()) { continue; }
        validate(&path)?;
        let art = select(&node, cover_rule)?.and_then(|v| at(&url, &v).ok());
        books.push(book(&path, &title, art.as_deref())?);
    }
    let has_next_page = match MODULE {
        "mangatik" => doc.select("a.btn[href^='?page=']")?.iter().any(|a| a.text().contains("التالي")),
        "dassouscan" => doc.select("a.dsc-cat__pager-btn[href]")?.iter().any(|a| a.text().contains("Suivant")),
        _ if CONFIG.next.is_empty() => false,
        _ => doc.select_first(&CONFIG.next.replace("{next}", &(n+1).to_string()))?.is_some(),
    };
    Ok(BookPage { books, has_next_page })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let url = format!("{SITE}/{path}");
    let doc = page(&url)?;
    let [title, poster, description, author, status, genre] = CONFIG.info;
    if MODULE == "mangatik" {
        let data: Value = serde_json::from_str(&need(&doc, "script[type='application/ld+json']")?).map_err(|_| BAD)?;
        let status = terms(&doc, "span.badge")?.into_iter().find_map(|v| match v.as_str() {
            "مستمر" => Some("Ongoing".into()), "مكتمل" => Some("Completed".into()),
            "متوقف" => Some("Hiatus".into()), _ => None,
        });
        return Ok(BookDetails {
            key: url, title: scalar(&data["name"])?,
            author: string(&data["author"]["name"]).filter(|v| !matches!(v.to_lowercase().as_str(),"unknown"|"updating")),
            description: string(&data["description"]), status, genres: list(&data["genre"], ""),
            cover_url: cover(data["image"]["url"].as_str()),
        });
    }
    let art = select(&doc, poster)?.and_then(|s| at(&url, &s).ok());
    let state = select(&doc, status)?;
    let status = match state.as_deref() {
        Some("Em andamento") => Some("Ongoing".into()),
        Some("Concluída") => Some("Completed".into()),
        Some("Cancelada") => Some("Cancelled".into()),
        Some("Em pausa" | "Hiato") => Some("Hiatus".into()),
        _ => state,
    };
    Ok(BookDetails { key: url, title: need(&doc, title)?, author: select(&doc, author)?,
        cover_url: cover(art.as_deref()), description: select(&doc, description)?,
        genres: terms(&doc, genre)?, status })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let [row, link, name, date] = CONFIG.chapters;
    let mut url = format!("{SITE}/{path}");
    if n > 1 {
        if MODULE != "montetai" { return Err("source.removed".into()); }
        parameter(&mut url, "mt_chapter_page", &n.to_string());
    }
    let (doc, reference) = document_header(&url, "date")?;
    let doc = public(doc)?;
    let mut chapters = Vec::new();
    let mut dates = Vec::new();
    let mut seen = BTreeSet::new();
    if row.is_empty() {
        let title = need(&doc, CONFIG.info[0])?;
        chapters.push(chapter(path, path, &title, None)?);
    } else {
        for node in doc.select(row)? {
            if !shown(&node)? { continue; }
            if MODULE == "dassouscan" && node.select_first("a[href*='/inscription/'], .dsc-ch-hl__access--premium, a.is-locked")?.is_some() {
                continue;
            }
            let Some(href) = select(&node, link)? else { continue; };
            if href.starts_with('#') || href.starts_with("javascript:") { continue; }
            let mut id = route(&url, &href)?;
            if MODULE == "montetai" { id = id.replacen("obra/", "manga/", 1); }
            if !seen.insert(id.clone()) { continue; }
            let mut title = select(&node, name)?;
            let mut time = select(&node, date)?;
            let mut number = None;
            match MODULE {
                "mangatik" => {
                    let spans = terms(&node, "span")?;
                    let raw = node.attr("data-chapter").ok_or(BAD)?;
                    title = Some(spans.iter().find(|v| v.starts_with("الفصل")).cloned().unwrap_or_else(|| format!("الفصل {raw}")));
                    time = spans.last().cloned();
                    number = raw.parse().ok();
                }
                "chaostrad" => {
                    let value = id.trim_end_matches('/').rsplit('/').next().ok_or(BAD)?;
                    number = value.parse().ok();
                    if title.is_none() { title = Some(format!("#{value}")); }
                }
                "pointzerotoons" => number = node.attr("data-number").and_then(|v| v.parse().ok()),
                "dassouscan" if title.is_none() => title = select(&node,"a.dsc-manga-chapter-block__title-link")?,
                _ => {}
            }
            chapters.push(chapter(path, &id, &title.ok_or(BAD)?, number)?);
            dates.push(time.unwrap_or_default());
        }
    }
    if MODULE == "chaostrad" && chapters.is_empty() && doc.select_first("div.page-container[data-src]")?.is_some() {
        let value = path.trim_end_matches('/').rsplit('/').next().ok_or(BAD)?;
        chapters.push(chapter(path, path, &format!("#{value}"), value.parse().ok())?);
    }
    if chapters.is_empty() { return Err("source.unavailable".into()); }
    times(&mut chapters, &dates, reference.as_deref())?;
    if !CONFIG.ascending { chapters.reverse(); }
    let has_next_page = MODULE == "montetai" && field(&doc, "#mtv-chapters .mtv-pagination span")?
        .and_then(|v| v.split_whitespace().last()?.parse::<u32>().ok()).is_some_and(|pages| pages > n);
    Ok(ChapterPage { chapters, has_next_page })
}

pub fn images(_path: &str, id: &str) -> ResultOf<Images> {
    let id = if MODULE == "montetai" { id.replacen("manga/", "obra/", 1) } else { id.to_string() };
    let url = format!("{SITE}/{id}");
    let doc = page(&url)?;
    gallery(&doc, &url, CONFIG.images[0], CONFIG.images[1])
}
