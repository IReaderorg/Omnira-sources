// SPDX-License-Identifier: Apache-2.0
use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const STATUS: Select<'static> = Select {
    id: "status",
    label: "状態",
    options: &[
        ("すべて", ""),
        ("連載中", "2"),
        ("完結", "1"),
        ("休止中", "3"),
    ],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "並び順",
    options: &[
        ("更新日", "last_update"),
        ("閲覧数", "views"),
        ("作品名", "name"),
    ],
};
const DIRECTION: Select<'static> = Select {
    id: "direction",
    label: "順序",
    options: &[("降順", "DESC"), ("昇順", "ASC")],
};

pub fn filters() -> Vec<FilterDef> {
    let mut out = vec![
        STATUS.definition(),
        SORT.definition(),
        DIRECTION.definition(),
    ];
    for (id, label) in [
        ("author", "作者"),
        ("group", "翻訳グループ"),
        ("include", "ジャンル（カンマ区切り）"),
        ("exclude", "除外ジャンル（カンマ区切り）"),
    ] {
        out.push(FilterDef::Text {
            id: id.into(),
            label: label.into(),
        });
    }
    out
}

fn slug(path: &str) -> ResultOf<&str> {
    let value = path
        .strip_prefix("teap-")
        .and_then(|v| v.strip_suffix(".html"))
        .ok_or(DENIED)?;
    if value.is_empty() || value.len() > 220 || value.contains('/') || local_path(path)? != path {
        return Err(DENIED.into());
    }
    Ok(value)
}
pub fn validate(path: &str) -> ResultOf<()> {
    slug(path).map(drop)
}

fn linked(path: &str) -> ResultOf<String> {
    let path = local_path(path)?;
    if let Some(name) = path
        .strip_prefix("zmqs-")
        .and_then(|s| s.strip_suffix(".html"))
        .and_then(|s| s.rsplit_once("-chapter-").map(|p| p.0))
    {
        let key = format!("teap-{name}.html");
        validate(&key)?;
        return Ok(key);
    }
    validate(&path)?;
    Ok(path)
}

fn artwork(node: &Node, selector: &str, key: &str) -> ResultOf<Option<String>> {
    // Use the published same-origin cover endpoint, including PageSpeed
    // variants. Inline thumbnails never become external requests.
    let value = attr(node, selector, key)?;
    Ok(cover(value.as_deref().map(str::trim)))
}

fn genre_terms(args: &mut Vec<String>, filters: &[FilterValue]) -> ResultOf<()> {
    let include = filter_text(filters, "include");
    let exclude = filter_text(filters, "exclude");
    if include.is_empty() && exclude.is_empty() {
        return Ok(());
    }
    let doc = document(&format!("{SITE}/manga-list.html"))?;
    let options = doc.select("button.filter-genre-pill")?;
    for (kind, list) in [("include", include), ("exclude", exclude)] {
        for term in list.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let choice = options
                .iter()
                .find_map(|button| {
                    let slug = button.attr("data-slug")?;
                    (slug == term || button.attr("data-name").as_deref() == Some(term))
                        .then_some(slug)
                })
                .ok_or(UNSUPPORTED)?;
            args.push(format!("{kind}_genres%5B%5D={}", encode(&choice)));
        }
    }
    Ok(())
}

pub fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with(&format!("{SITE}/")) {
        return Ok(one_book(details(&linked(q)?)?));
    }
    let mut args = vec!["listType=pagination".to_owned(), format!("page={n}")];
    let (sort, dir) = match mode {
        "popular" => ("views", "DESC"),
        "latest" => ("last_update", "DESC"),
        _ => {
            if !q.is_empty() {
                args.push(format!("title={}", encode(q)));
            }
            genre_terms(&mut args, f)?;
            if let Some(value) = STATUS.selected(f)?.filter(|s| !s.is_empty()) {
                args.push(format!("m_status={value}"));
            }
            for kind in ["author", "group"] {
                let value = filter_text(f, kind);
                if !value.is_empty() {
                    args.push(format!("{kind}={}", encode(value)));
                }
            }
            (
                SORT.selected(f)?.unwrap_or("last_update"),
                DIRECTION.selected(f)?.unwrap_or("DESC"),
            )
        }
    };
    args.push(format!("sort={sort}&sort_type={dir}"));
    let doc = document(&format!("{SITE}/manga-list.html?{}", args.join("&")))?;
    let mut books = vec![];
    for card in doc.select("article.manga-update-card")? {
        let link = card.select_first("h3.update-title a")?.ok_or(BAD)?;
        let path = href(&link)?;
        validate(&path)?;
        let art = artwork(&card, "img.update-cover-img", "src")?;
        books.push(book(&path, &link.text(), art.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc
            .select_first("a.pagination-btn[title='Next Page']")?
            .is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    validate(path)?;
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let authors: Vec<_> = doc
        .select(
            "a.cinema-meta-link[href^='/manga-author'], a.cinema-meta-link[href^='/manga-artist']",
        )?
        .iter()
        .map(Node::text)
        .filter(|s| !s.is_empty() && s != "Updating")
        .collect();
    let genres = doc
        .select("a.cinema-genre-pill")?
        .iter()
        .map(Node::text)
        .collect();
    let mut info = vec![];
    for selector in ["#synopsis-content", "span.alt-value"] {
        if let Some(s) = field(&doc, selector)?.filter(|s| s != "Updating") {
            info.push(s);
        }
    }
    let status = match field(&doc, "span.poster-status-chip")?
        .unwrap_or_default()
        .to_lowercase()
        .as_str()
    {
        "ongoing" => Some("Ongoing".into()),
        "completed" => Some("Completed".into()),
        "paused" => Some("On hiatus".into()),
        _ => None,
    };
    Ok(BookDetails {
        key,
        title: field(&doc, "h1.cinema-title")?.ok_or(BAD)?,
        description: (!info.is_empty()).then(|| info.join("\n\n")),
        cover_url: artwork(&doc, "#btn-manga-bookmark", "data-cover")?,
        genres,
        status,
        author: (!authors.is_empty()).then(|| authors.join(", ")),
    })
}

// The public site dispatches by extension and query parameter. Keiyoushi
// varies the alphanumeric filename on each call. Use a repeatable filename
// of the same length for the same resource so URL matching is deterministic.
fn filename(id: &str, length: usize) -> String {
    id.chars()
        .filter(char::is_ascii_alphanumeric)
        .chain(std::iter::repeat('0'))
        .take(length)
        .collect()
}

fn chapter_id(raw: &str) -> ResultOf<&str> {
    if raw.is_empty()
        || raw.len() > 128
        || !raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
    {
        return Err(DENIED.into());
    }
    Ok(raw)
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let name = slug(path)?;
        let decoded = decode_query_value(name)?;
        let data = xhr_json(&format!(
            "{SITE}/{}.lst?manga={}",
            filename(name, 25),
            encode(&decoded)
        ))?;
        let mut dates = vec![];
        for row in array(&data)? {
            if required(&row["manga"])? != decoded.as_ref() {
                return Err(DENIED.into());
            }
            let id = chapter_id(required(&row["id"])?)?;
            let raw = required(&row["chapter"])?;
            let number = raw.strip_suffix(".0").unwrap_or(raw);
            let mut label = format!("Chapter {number}");
            if let Some(title) = row["name"].as_str().filter(|s| !s.trim().is_empty()) {
                label.push_str(&format!(" - {}", title.trim()));
            }
            chapters.push(chapter(path, id, &label, number.parse().ok())?);
            dates.push(row["last_update"].as_str().unwrap_or_default().to_owned());
        }
        upload_dates(&mut chapters, &dates);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}
pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let url = format!("{SITE}/{}.iog?cid={}", filename(id, 30), chapter_id(id)?);
    let doc = document(&url)?;
    let mut urls = vec![];
    for img in doc.select("img")? {
        let Some(src) = ["data-pagespeed-lazy-src", "src"].iter().find_map(|name| {
            img.attr(name)
                .filter(|s| !s.trim().is_empty() && !s.trim().starts_with("data:"))
        }) else {
            continue;
        };
        urls.push(image(SITE, src.trim())?);
    }
    if urls.is_empty() {
        return Err(BAD.into());
    }
    Ok(Images::Direct(urls))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paths_are_bounded() {
        assert_eq!(filename("star-2", 25).len(), 25);
        assert_eq!(filename("第", 30).len(), 30);
        assert!(chapter_id("4&other=5").is_err());
        assert!(validate("teap-../a.html").is_err());
    }
    #[test]
    fn chapter_links_keep_hyphenated_work_names() {
        assert_eq!(
            linked("zmqs-wind-chapter-one-chapter-7.html").as_deref(),
            Ok("teap-wind-chapter-one.html")
        );
    }
}
