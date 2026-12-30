//! Public InitManga reader. Adapted from Keiyoushi extensions-source@79b9d04891
//! lib-multisrc/initmanga (Apache-2.0). Site profiles own their routes.
use crate::{DIRECTORY, POPULAR, RECENT, SITE, UTC, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;
use std::collections::BTreeSet;

pub fn filters() -> Vec<FilterDef> {
    vec![FilterDef::Text {
        id: "genre".into(),
        label: "Kategori".into(),
    }]
}

pub fn validate(path: &str) -> ResultOf<()> {
    let prefix = format!("{DIRECTORY}/");
    let slug = path
        .strip_prefix(&prefix)
        .and_then(|s| s.strip_suffix('/'))
        .ok_or(DENIED)?;
    if slug.is_empty() || slug.contains('/') {
        return Err(DENIED.into());
    }
    work_path(path, &prefix)
}

fn work(raw: &str) -> ResultOf<String> {
    let path = format!("{}/", local_path(raw)?.trim_end_matches('/'));
    validate(&path)?;
    Ok(path)
}

fn paths(img: &Node) -> impl Iterator<Item = String> + '_ {
    ["data-original-src", "data-src", "src"]
        .into_iter()
        .filter_map(|attr| img.attr(attr))
        .map(|raw| raw.trim().to_owned())
        .filter(|s| !s.is_empty() && !s.starts_with("data:"))
}

fn poster(card: &Node, selector: &str) -> ResultOf<Option<String>> {
    Ok(card
        .select_first(selector)?
        .and_then(|img| paths(&img).find_map(|url| cover(Some(&url)))))
}

fn search(q: &str, n: u32) -> ResultOf<BookPage> {
    let url = format!(
        "{SITE}/wp-json/initlise/v1/search?term={}&page={n}",
        encode(q)
    );
    let result = json(&url)?;
    let rows = array(&result)?;
    let mut books = vec![];
    let mut seen = BTreeSet::new();
    for row in rows {
        if row["post_type"] != "manga" {
            continue;
        }
        let Ok(path) = required(&row["url"]).and_then(work) else {
            continue;
        };
        let title = Node::parse(required(&row["title"])?)?.text();
        if !title.trim().is_empty() && seen.insert(path.clone()) {
            books.push(book(&path, &title, row["thumb"].as_str())?);
        }
    }
    // The limit counts all post types, including filtered sticker results.
    Ok(BookPage {
        books,
        has_next_page: rows.len() == 10,
    })
}

fn category(label: &str) -> ResultOf<String> {
    let doc = document(&format!("{SITE}/{DIRECTORY}/"))?;
    for a in doc.select("ul.uk-list.uk-text-small a[href]")? {
        if a.text().trim() == label {
            let path = href(&a)?;
            return Ok(path.trim_end_matches('/').to_owned());
        }
    }
    Err(UNSUPPORTED.into())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.contains("://") {
        let route = local_path(q)?;
        let (directory, rest) = route.split_once('/').ok_or(DENIED)?;
        let slug = rest.split('/').next().ok_or(DENIED)?;
        let path = work(&format!("/{directory}/{slug}"))?;
        return Ok(one_book(details(&path)?));
    }
    if !q.is_empty() {
        return search(q, n);
    }
    let genre = filter_text(filters, "genre").trim();
    let route = match mode {
        "popular" => POPULAR.to_owned(),
        "latest" => RECENT.to_owned(),
        _ if !genre.is_empty() => category(genre)?,
        _ => DIRECTORY.to_owned(),
    };
    let suffix = if n == 1 {
        String::new()
    } else {
        format!("page/{n}/")
    };
    let doc = document(&format!("{SITE}/{route}/{suffix}"))?;
    let mut books = vec![];
    let mut seen = BTreeSet::new();
    for card in
        doc.select("div.manga-card, div.manga-item-grid > div.uk-panel, div.manga-item-details")?
    {
        let Some(link) = card.select_first("h2 a[href], h3 a[href]")? else {
            continue;
        };
        let Some(path) = link.attr("href").and_then(|href| work(&href).ok()) else {
            continue;
        };
        let title = link.text();
        if title.trim().is_empty() || !seen.insert(path.clone()) {
            continue;
        }
        books.push(book(&path, &title, poster(&card, "img")?.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc
            .select_first("ul.uk-pagination li:not(.uk-disabled) a [uk-pagination-next]")?
            .is_some(),
    })
}

fn header(path: &str) -> ResultOf<(Node, String, String)> {
    let html = fetch(&format!("{SITE}/{path}"), false)?;
    let doc = Node::parse(&html)?;
    // The host reparses each selected node as a fragment. A selected <body>
    // loses its attributes. Bind numeric hints to the original body and h1
    // with a document-level selector before using any post ID.
    let mut seen = BTreeSet::new();
    let mut selected = None;
    for candidate in html.split("postid-").skip(1) {
        let end = candidate.bytes().take_while(u8::is_ascii_digit).count();
        let Ok(id) = decimal(&candidate[..end]) else {
            continue;
        };
        if id.starts_with('0') || !seen.insert(id) {
            continue;
        }
        if seen.len() > 8 {
            return Err(LIMIT.into());
        }
        if let Some(title) = field(&doc, &format!("body.postid-{id} h1"))? {
            if selected.is_some() {
                return Err(BAD.into());
            }
            selected = Some((title, id));
        }
    }
    let (title, id) = selected.ok_or(BAD)?;
    Ok((doc, title, id.into()))
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let (doc, title, _) = header(path)?;
    let cover_url = match cover(attr(&doc, "meta[property='og:image']", "content")?.as_deref()) {
        Some(url) => Some(url),
        None => poster(&doc, "a.story-cover img")?,
    };
    let status = match field(&doc, "#manga-status")? {
        Some(label) => Some(label),
        None => attr(
            &doc,
            "div.story-cover-wrap span.manga-status-ribbon",
            "class",
        )?
        .and_then(|classes| {
            classes
                .split_whitespace()
                .find_map(|s| s.strip_prefix("ribbon-"))
                .map(str::to_owned)
        }),
    };
    let mut people = vec![];
    for row in doc.select("div.manga-info-details")? {
        let label = row.text();
        if (label.starts_with("Yazar:") || label.starts_with("İllüstratör:"))
            && let Some(person) = field(&row, "a, span")?
            && !people.contains(&person)
        {
            people.push(person);
        }
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title,
        author: (!people.is_empty()).then(|| people.join(", ")),
        status,
        description: field(&doc, "div#manga-description")?,
        genres: doc
            .select("div#genre-tags a:not(.uk-disabled)")?
            .iter()
            .map(|a| a.text())
            .collect(),
        cover_url,
    })
}

fn chapter_title(row: &Value, number: f64) -> String {
    let title = row["title"].as_str().unwrap_or_default().trim();
    let lower = title.to_lowercase();
    if lower.starts_with("bölüm") || lower.starts_with("chapter") {
        title.into()
    } else if title.is_empty() {
        format!("Bölüm {number}")
    } else {
        format!("Bölüm {number} - {title}")
    }
}

fn timestamp(value: &Value) -> String {
    let Some(raw) = value.as_str().map(str::trim).filter(|t| t.len() == 19) else {
        return String::new();
    };
    let Some((date, time)) = raw.split_once(' ') else {
        return String::new();
    };
    // Avoid guessing historical daylight-saving offsets before Türkiye
    // adopted permanent UTC+3 in September 2016.
    if !UTC && date < "2016-09-07" {
        return String::new();
    }
    let offset = if UTC { "Z" } else { "+03:00" };
    format!("{date}T{time}{offset}")
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let (_, title, id) = header(path)?;
    let result = json(&format!(
        "{SITE}/wp-json/initmanga/v1/chapters?manga_id={id}&per_page=50&paged={n}"
    ))?;
    let total = result["total_pages"].as_u64().ok_or(BAD)?;
    let rows = array(&result["items"])?;
    if rows.len() > 50 || (u64::from(n) > total && !rows.is_empty()) {
        return Err(BAD.into());
    }

    // No account is used. Ignore purchased or missing access claims on private
    // rows, including a duplicate public slug also present as locked.
    let blocked: BTreeSet<_> = rows
        .iter()
        .filter(|r| r["lock_type"] != "none")
        .filter_map(|r| r["slug"].as_str().map(|slug| slug.trim_matches('/')))
        .collect();
    let mut seen = BTreeSet::new();
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in rows {
        if row["lock_type"] != "none" {
            continue;
        }
        let slug = required(&row["slug"])?.trim_matches('/');
        if slug.is_empty() || blocked.contains(slug) || !seen.insert(slug) {
            continue;
        }
        work_path(slug, "")?;
        let number = row["number"].as_f64().ok_or(BAD)?;
        chapters.push(chapter(
            path,
            slug,
            &chapter_title(row, number),
            Some(number as f32),
        )?);
        dates.push(timestamp(&row["created_at"]));
    }
    upload_dates(&mut chapters, &dates);
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: u64::from(n) < total,
        },
        publication: Publication::titled(&title),
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let html = fetch(&format!("{SITE}/{path}{id}/"), false)?;
    if html.contains("\"ciphertext\"") {
        return Err(DENIED.into());
    }
    let doc = Node::parse(&html)?;
    if doc
        .select_first(".lock-card, .imip-protected-gallery, .login-required, .post-password-form, #chapter-content canvas")?
        .is_some()
    {
        return Err(DENIED.into());
    }
    let mut pages = vec![];
    for img in doc.select("div#chapter-content > img")? {
        if pages.len() == 1024 {
            return Err(LIMIT.into());
        }
        let raw = paths(&img).next().ok_or(BAD)?;
        pages.push(image(SITE, &raw)?);
    }
    if pages.is_empty() {
        return Err(BAD.into());
    }
    Ok(Images::Direct(pages))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_routes_are_local_and_canonical() -> ResultOf<()> {
        let key = format!("{DIRECTORY}/rain/");
        assert_eq!(work(&format!("{SITE}/{key}?sort=1"))?, key);
        assert_eq!(work(&format!("/{DIRECTORY}/rain"))?, key);
        for raw in [
            format!("{SITE}/news/rain/"),
            format!("https://other.invalid/{key}"),
            format!("/{DIRECTORY}/rain/bolum-2/"),
            format!("/{DIRECTORY}/%2e%2e/"),
        ] {
            assert!(work(&raw).is_err());
        }
        Ok(())
    }

    #[test]
    fn keep_fractional_numbers_and_provider_captions() {
        assert_eq!(chapter_title(&Value::Null, 1.5), "Bölüm 1.5");
        assert_eq!(
            chapter_title(&serde_json::json!({"title":"Bölüm 1.5"}), 1.5),
            "Bölüm 1.5"
        );
        assert_eq!(
            chapter_title(&serde_json::json!({"title":"Autumn"}), 3.0),
            "Bölüm 3 - Autumn"
        );
    }
}
