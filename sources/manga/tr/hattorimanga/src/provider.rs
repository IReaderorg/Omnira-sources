use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;

pub fn filters() -> Vec<FilterDef> {
    vec![FilterDef::Text {
        id: "genres".into(),
        label: "Türler".into(),
    }]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/manga/")) {
        let path = format!("manga/{}", raw.split(['/', '?', '#']).next().ok_or(DENIED)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut books = vec![];
    if mode == "latest" {
        let data = json(&format!("{SITE}/latest-chapters?page={n}"))?;
        let mut seen = std::collections::BTreeSet::new();
        for row in array(&data["chapters"])? {
            let series = &row["manga"];
            let path = format!("manga/{}", required(&series["slug"])?);
            validate(&path)?;
            if seen.insert(path.clone()) {
                let src = series["cover_image"]
                    .as_str()
                    .map(|name| format!("{SITE}/storage/{name}"));
                books.push(book(&path, required(&series["title"])?, src.as_deref())?);
            }
        }
        return Ok(BookPage {
            books,
            has_next_page: data["hasMorePages"].as_bool().unwrap_or(true),
        });
    }
    let url = if mode == "popular" {
        format!("{SITE}/manga?page={n}")
    } else {
        if !q.trim().is_empty() {
            return Err(UNSUPPORTED.into());
        }
        let mut url = format!("{SITE}/manga-index?page={n}");
        for tag in filter_text(filters, "genres")
            .split(',')
            .map(str::trim)
            .filter(|v| !v.is_empty())
        {
            url.push_str(&format!("&genres%5B%5D={}", encode(tag)));
        }
        url
    };
    let doc = document(&url)?;
    for card in doc.select(".product-card.grow-box")? {
        let script = card.attr("onclick").ok_or(BAD)?;
        let (_, value) = script.split_once("='").ok_or(BAD)?;
        let path = local_path(value.split_once('\'').ok_or(BAD)?.0)?;
        validate(&path)?;
        books.push(book(
            &path,
            &field(&card, "h5")?.ok_or(BAD)?,
            attr(&card, ".img-con", "data-setbg")?.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc
            .select_first(".pagination .page-item:last-child:not(.disabled)")?
            .is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut people = vec![];
    let mut status = None;
    let mut genres = vec![];
    for row in doc.select(".anime-details-widget li")? {
        let Some(label) = field(&row, "span")? else {
            continue;
        };
        let value = row
            .text()
            .replace(&label, "")
            .trim()
            .trim_start_matches(':')
            .trim()
            .to_string();
        if value.is_empty() {
            continue;
        }
        match label.trim_end_matches(':').trim() {
            "Yazar" | "Çizer" => people.push(value),
            "Durum" => status = Some(value),
            "Etiketler" => genres = value.split(',').map(|s| s.trim().to_owned()).collect(),
            _ => {}
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "h3")?.ok_or(BAD)?,
        genres,
        status,
        author: (!people.is_empty()).then(|| people.join(", ")),
        cover_url: cover(attr(&doc, ".set-bg", "data-setbg")?.as_deref()),
        description: field(&doc, ".anime-details-text p")?,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let slug = path.strip_prefix("manga/").ok_or(DENIED)?;
    let v = json(&format!("{SITE}/load-more-chapters/{slug}?page={n}"))?;
    let mut chapters = vec![];
    let mut dates = vec![];
    if v["currentPage"].as_u64() != Some(u64::from(n)) {
        return Err(DENIED.into());
    }
    for row in array(&v["chapters"])? {
        let id = required(&row["chapter_slug"])?;
        work_path(id, "")?;
        dates.push(
            row["formattedUploadTime"]
                .as_str()
                .and_then(day_first)
                .unwrap_or_default(),
        );
        chapters.push(chapter(path, id, required(&row["title"])?, None)?);
    }
    upload_dates(&mut chapters, &dates);
    Ok(ChapterPage {
        chapters,
        has_next_page: u64::from(n) < v["lastPage"].as_u64().ok_or(BAD)?,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{path}/{id}"))?;
    let mut urls = vec![];
    for img in doc.select(".image-wrapper img")? {
        urls.push(image(SITE, &img.attr("data-src").ok_or(BAD)?)?);
    }
    if urls.is_empty() {
        return Err(DENIED.into());
    }
    Ok(Images::Direct(urls))
}
