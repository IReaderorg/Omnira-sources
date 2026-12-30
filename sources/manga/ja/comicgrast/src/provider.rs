// SPDX-License-Identifier: Apache-2.0
//! Public Comic Grast links only. See NOTICE and the passthrough case in
//! Keiyoushi src/ja/comicgrast/ImageInterceptor.kt.
use crate::{SITE, reader::*};
use omnira_source_sdk::host::utilities::join;
use omnira_source_sdk::simple::encode_query_component as encode;
use std::collections::BTreeSet;

pub fn filters() -> Vec<FilterDef> {
    Vec::new()
}

pub fn validate(path: &str) -> ResultOf<()> {
    if path.ends_with('/') || path.contains("/episode/") || local_path(&format!("/{path}"))? != path
    {
        return Err(DENIED.into());
    }
    Ok(())
}

fn route(base: &str, link: &Node) -> ResultOf<String> {
    let raw = link.attr("href").ok_or(BAD)?;
    if raw.contains(['?', '#']) {
        return Err(DENIED.into());
    }
    local_path(&join(base, &raw)?)
}

pub fn catalog(mode: &str, query: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    let url = if mode == "search" {
        format!("{SITE}/comic/search/{n}?type=0&word={}", encode(query))
    } else {
        format!("{SITE}/comic/serial/{n}")
    };
    let doc = document(&url)?;
    let mut books = Vec::new();
    let mut seen = BTreeSet::new();
    for row in doc.select("ul.comicList > li")? {
        let route = route(&url, &row.select_first("a[href]")?.ok_or(BAD)?)?;
        let path = route.trim_end_matches('/');
        validate(path)?;
        if seen.insert(path.to_owned()) {
            let title = field(&row, "dl > dt > p.line-clamp.n2")?.ok_or(BAD)?;
            books.push(book(
                path,
                &title,
                attr(&row, "img", "data-src")?.as_deref(),
            )?);
        }
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select_first(".pageList li.next")?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let author = doc
        .select(".credit li")?
        .iter()
        .map(Node::text)
        .collect::<Vec<_>>()
        .join(", ");
    Ok(BookDetails {
        key,
        title: field(&doc, ".comicTit")?.ok_or(BAD)?,
        author: (!author.is_empty()).then_some(author),
        cover_url: cover(attr(&doc, ".serialMainImage", "src")?.as_deref()),
        description: field(&doc, ".comicStory .txtAcd_text_inner")?,
        genres: doc
            .select(".topCategoryTag ul li a")?
            .iter()
            .map(|a| a.text().trim_start_matches('#').to_owned())
            .collect(),
        status: None,
    })
}

// Use the complete relative path, not a translated title or the position
// inside the current list. Escape the separator used in shared chapter keys.
fn episode_id(path: &str) -> String {
    path.replace('_', "__").replace('/', "_s")
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut page = ChapterPage {
        chapters: vec![],
        has_next_page: false,
    };
    if n != 1 {
        return Ok(page.into());
    }
    let base = format!("{SITE}/{path}");
    let doc = document(&base)?;
    let mut publication = Publication::titled(&field(&doc, ".comicTit")?.ok_or(BAD)?);
    let mut routes = serde_json::Map::new();
    let mut dates = Vec::new();
    for link in doc
        .select(".comicSerialList article a[href]")?
        .into_iter()
        .rev()
    {
        if link
            .attr("href")
            .is_none_or(|v| v.trim().is_empty() || v.starts_with('#'))
        {
            continue;
        }
        let url = route(&base, &link)?;
        let id = episode_id(&url);
        if routes.contains_key(&id) {
            continue;
        }
        routes.insert(id.clone(), Value::String(url));
        let name = field(&link, ".storyTitle")?.ok_or(BAD)?;
        page.chapters.push(chapter(path, &id, &name, None)?);
        dates.push(
            field(&link, ".update")?
                .unwrap_or_default()
                .trim_end_matches(" 更新")
                .replace('/', "-"),
        );
    }
    if page.chapters.is_empty() {
        return Err(DENIED.into());
    }
    upload_dates(&mut page.chapters, &dates);
    publication.current_index = Some(Value::Object(routes));
    Ok(Index { page, publication })
}

fn number(v: &Value) -> ResultOf<i32> {
    v.as_u64()
        .and_then(|v| i32::try_from(v).ok())
        .ok_or_else(|| BAD.into())
}

fn base(data: &Value) -> ResultOf<String> {
    let serial = number(&data["serial_comic_id"])?;
    let story = number(&data["story_number"])?;
    if serial == 0 {
        return Err(BAD.into());
    }
    Ok(format!("{SITE}/img/serial-comic/{serial}/{story}/content"))
}

fn ordinary_url(directory: &str, row: &Value) -> ResultOf<String> {
    // The original viewer leaves only an explicitly empty seed untouched.
    // An omitted or unrecognized field is never evidence of a plain page.
    if !row["seed"].as_str().ok_or(BAD)?.is_empty() {
        return Err(UNSUPPORTED.into());
    }
    let size = number(&row["size"])?;
    let name = row["name"].as_str().ok_or(BAD)?;
    if name.starts_with('.')
        || name.len() > 200
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return Err(DENIED.into());
    }
    let extension = name.rsplit_once('.').ok_or(UNSUPPORTED)?.1;
    if !matches!(
        extension.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "gif"
    ) {
        return Err(UNSUPPORTED.into());
    }
    Ok(format!("{directory}/{name}?seed=&size={size}"))
}

pub fn images(selection: &Selection<'_>, id: &str) -> ResultOf<Images> {
    let path = required(&selection.index()?[id])?;
    let doc = document(&format!("{SITE}/{path}"))?;
    let scripts = doc.select("script#comic-data")?;
    let [script] = scripts.as_slice() else {
        return Err(DENIED.into());
    };
    let html = script.outer_html();
    let data = html
        .split_once('>')
        .and_then(|(_, v)| v.strip_suffix("</script>"))
        .ok_or(BAD)?;
    let directory = base(&serde_json::from_str(data).map_err(|_| BAD)?)?;
    let index = json(&format!("{directory}/index.json"))?;
    let pages = array(&index)?;
    if pages.is_empty() {
        return Err(BAD.into());
    }
    if pages.len() > 1024 {
        return Err(LIMIT.into());
    }
    pages
        .iter()
        .map(|page| ordinary_url(&directory, page))
        .collect::<ResultOf<_>>()
        .map(Images::Direct)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn literal_underscores_and_path_separators_are_distinct() {
        assert_ne!(episode_id("a/b"), episode_id("a_sb"));
        assert_ne!(episode_id("a/b_c"), episode_id("a_b/c"));
    }

    #[test]
    fn empty_seed_is_explicit_and_the_provider_query_is_preserved() {
        let mut row = json!({"name":"001.png", "seed":"", "size":4});
        assert_eq!(
            ordinary_url(SITE, &row),
            Ok(format!("{SITE}/001.png?seed=&size=4"))
        );
        for (marker, error) in [
            (json!(null), BAD),
            (json!(0), BAD),
            (json!(" "), UNSUPPORTED),
            (json!("protected"), UNSUPPORTED),
        ] {
            row["seed"] = marker;
            assert_eq!(ordinary_url(SITE, &row), Err(error.to_owned()));
        }
    }

    #[test]
    fn viewer_ids_and_leaf_names_cannot_be_routes() {
        for malformed in [
            json!(false),
            json!(1.2),
            json!(-2),
            json!("else"),
            json!(u32::MAX),
        ] {
            assert!(base(&json!({"serial_comic_id":malformed, "story_number":0})).is_err());
        }
        for name in [
            "//unknown.invalid/1.jpg",
            "x.jpg?seed=",
            "%2f1.png",
            "folder/2.png",
            "x.ptimg.json",
            "x.svg",
        ] {
            assert!(ordinary_url(SITE, &json!({"name":name, "seed":"", "size":1})).is_err());
        }
    }
}
