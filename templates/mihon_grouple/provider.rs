//! GroupLe.kt and Dto.kt, public catalog and anonymous chapters only.
//! Never persist session parameters, evaluate scripts or modify image hosts.
use crate::{PROFILE, SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component;

pub fn filters() -> Vec<FilterDef> {
    vec![FilterDef::Select {
        id: "sort".into(),
        label: "Сортировка".into(),
        options: vec!["Рейтинг".into(), "Обновления".into()],
    }]
}

pub fn validate(path: &str) -> ResultOf<()> {
    if path.len() > 180
        || path.is_empty()
        || !path
            .chars()
            .all(|c| c.is_alphanumeric() || "_-".contains(c))
        || (PROFILE == "allhentai" && path.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(DENIED.into());
    }
    Ok(())
}

pub fn catalog(mode: &str, q: &str, n: u32, params: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(path) = q.strip_prefix(&format!("{SITE}/")) {
        return Ok(one_book(details(path.trim_end_matches('/'))?));
    }
    let offset = (n - 1) * 50;
    let mut url = format!("{SITE}/api/catalog/search?offset={offset}");
    if !q.is_empty() {
        url.push_str(&format!("&q={}", encode_query_component(q)));
    }
    let sort = match (mode, filter_text(params, "sort")) {
        ("latest", _) | ("search", "Обновления") => Some("DATE_UPDATE"),
        ("popular", _) | ("search", "Рейтинг") => Some("RATING"),
        _ => None,
    };
    if let Some(v) = sort {
        url.push_str(&format!("&sortType={v}"));
    }
    let response = xhr_json(&url)?;
    let limit = response["limit"]
        .as_u64()
        .filter(|v| (1..=50).contains(v))
        .ok_or(BAD)?;
    if response["offset"].as_u64() != Some(offset.into()) {
        return Err(BAD.into());
    }
    let mut books = vec![];
    for row in array(&response["list"])? {
        let path = required(&row["elementId"]["linkName"])?;
        validate(path)?;
        books.push(book(path, required(&row["name"])?, row["picUrl"].as_str())?);
    }
    Ok(BookPage {
        books,
        has_next_page: u64::from(offset) + limit < response["total"].as_u64().ok_or(BAD)?,
    })
}

fn public_document(route: &str) -> ResultOf<Node> {
    let text = fetch(&format!("{SITE}/{route}"), false)?;
    if text.contains("user_hash")
        || text.contains("blockedForAnonymous")
        || text.contains("window.current_user_id")
        || text.contains("Запрещена публикация произведения по копирайту")
    {
        return Err(DENIED.into());
    }
    let doc = Node::parse(&text)?;
    if doc
        .select_first("div.alert, form.purchase-form, input[type=password]")?
        .is_some()
        || doc
            .select("h1")?
            .iter()
            .any(|n| n.text().to_lowercase().contains("требуется премиум"))
    {
        return Err(DENIED.into());
    }
    Ok(doc)
}

fn title(doc: &Node) -> ResultOf<String> {
    field(doc, ".cr-hero-names__main")?
        .or(attr(doc, "meta[itemprop=name]", "content")?)
        .ok_or_else(|| BAD.into())
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    validate(path)?;
    let doc = public_document(path)?;
    let poster = doc
        .select_first(".cr-hero-poster__img, .cr-hero-overlay__bg")?
        .and_then(|node| {
            ["src", "data-src", "data-original", "data-bg"]
                .iter()
                .find_map(|k| node.attr(k).filter(|s| !s.is_empty()))
        });
    let mut authors = vec![];
    for item in doc.select(".cr-main-person-item")? {
        if field(&item, ".cr-main-person-item__role")?
            .is_some_and(|v| v.to_lowercase().contains("автор"))
            && let Some(name) = field(&item, ".cr-main-person-item__name")?
        {
            authors.push(name);
        }
    }
    let genres=doc.select(".cr-hero-short-details a[href*='/list/category/'], .creation-element-tags .creation-element-tags__item:not(.creation-element-tags__item--misc) span:not(.text-secondary)")?
        .iter().map(Node::text).collect();
    let description = if PROFILE == "allhentai" {
        ".cr-description__content"
    } else {
        "div[itemprop=description].content-reset"
    };
    let mut status = None;
    for item in doc.select(".cr-hero .cr-info-details > *")? {
        if field(&item, ".cr-info-details-item__title")?
            .is_some_and(|v| v.to_lowercase() == "выпуск")
        {
            status = field(&item, ".cr-info-details-item__status")?;
        }
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: title(&doc)?,
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        description: field(&doc, description)?,
        genres,
        cover_url: cover(poster.as_deref()),
        status,
    })
}

fn chapter_id<'a>(path: &str, link: &'a str) -> ResultOf<&'a str> {
    let id = link
        .strip_prefix(path)
        .and_then(|s| s.strip_prefix('/'))
        .ok_or(DENIED)?;
    let (volume, number) = id.split_once('/').ok_or(DENIED)?;
    decimal(volume.strip_prefix("vol").ok_or(DENIED)?)?;
    let mut pieces = number.split('.');
    decimal(pieces.next().ok_or(DENIED)?)?;
    if let Some(s) = pieces.next() {
        decimal(s)?;
    }
    if pieces.next().is_some() || path.len() + id.len() + "/episode/".len() > 256 {
        return Err(DENIED.into());
    }
    Ok(id)
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    validate(path)?;
    let mut page = ChapterPage {
        chapters: vec![],
        has_next_page: false,
    };
    if n != 1 {
        return Ok(page.into());
    }
    let doc = public_document(path)?;
    let mut publication = Publication::titled(&title(&doc)?);
    let eligible =
        "tr.item-row:has(td.date:not(.text-info)):not(:has(.locked, .fa-lock, .purchase-form))";
    // Select eligible descendants from the document in one pass. HTML handles
    // are serialized as fragments, and reparsing a bare <tr> loses its cells.
    let links = doc.select(&format!("{eligible} td.item-title > a.chapter-link[href]"))?;
    let date_nodes = doc.select(&format!("{eligible} td.date"))?;
    if links.len() != date_nodes.len() {
        return Err(BAD.into());
    }
    let mut dates = Vec::with_capacity(links.len());
    for (a, date_node) in links.iter().zip(&date_nodes) {
        let raw = a.attr("href").ok_or(BAD)?;
        if raw.contains(['?', '#']) {
            return Err(DENIED.into());
        }
        let route = local_path(&raw)?;
        let id = chapter_id(path, &route)?;
        // A bare <td> fragment loses its attributes in the host HTML parser.
        // The validated route carries the same chapter number without a
        // second, row-scoped lookup.
        let num = id
            .rsplit('/')
            .next()
            .ok_or(BAD)?
            .parse::<f32>()
            .map_err(|_| BAD)?
            / 10.0;
        let item = chapter(path, id, &a.text(), Some(num))?;
        publication.credit(&item, a.attr("title").as_deref());
        page.chapters.push(item);
        dates.push(day_first(&date_node.text()).unwrap_or_default());
    }
    upload_dates(&mut page.chapters, &dates);
    Ok(Index { page, publication })
}

fn pages(input: &str) -> ResultOf<Images> {
    // Accept a literal page array. Arbitrary JS expressions, split authorities
    // and the site's static "sign in" substitutes cannot form an edition.
    let mut values = serde_json::Deserializer::from_str(input).into_iter::<Value>();
    let data = values.next().ok_or(DENIED)?.map_err(|_| DENIED)?;
    if !input[values.byte_offset()..]
        .trim_start()
        .starts_with([')', ','])
    {
        return Err(DENIED.into());
    }
    let rows = array(&data)?;
    if rows.is_empty() || rows.len() > 1024 {
        return Err(DENIED.into());
    }
    let mut urls = Vec::with_capacity(rows.len());
    for row in rows {
        let [host, middle, end, ..] = array(row).map_err(|_| DENIED)? else {
            return Err(DENIED.into());
        };
        let path = required(end).map_err(|_| DENIED)?;
        let host = required(host).map_err(|_| DENIED)?;
        if middle != ""
            || !path.starts_with('/')
            || path.starts_with("//")
            || path.starts_with("/static/")
            || path.contains('?')
            || !(host == SITE || Some(host) == SITE.strip_prefix("https:"))
        {
            return Err(DENIED.into());
        }
        urls.push(image(SITE, path)?);
    }
    Ok(Images::Direct(urls))
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let route = format!("{path}/{id}");
    chapter_id(path, &route)?;
    let doc = public_document(&format!("{route}?mtr=true"))?;
    let mut result = None;
    for node in doc.select("script")? {
        let script = node.outer_html();
        if !script.contains("chapterInfo") {
            continue;
        }
        for marker in ["rm_h.readerInit(", "rm_h.readerDoInit("] {
            if let Some((_, args)) = script.split_once(marker) {
                if result.is_some() || args.contains(marker) {
                    return Err(DENIED.into());
                }
                result = Some(pages(args.trim_start())?);
            }
        }
    }
    result.ok_or_else(|| DENIED.into())
}
