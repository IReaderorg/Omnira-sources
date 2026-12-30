// SPDX-License-Identifier: Apache-2.0
use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};
use std::cmp::Reverse;

const STATUS: Select<'static> = Select {
    id: "status",
    label: "สถานะเรื่อง",
    options: &[("ทั้งหมด", ""), ("กำลังอัปเดต", "ongoing"), ("จบแล้ว", "ended")],
};
const ORDER: Select<'static> = Select {
    id: "sort",
    label: "เรียงลำดับ",
    options: &[
        ("ยอดอ่าน", "views"),
        ("อัปเดตล่าสุด", "latest"),
        ("คะแนน", "rating"),
        ("ชื่อ ก-ฮ", "title"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        FilterDef::Text {
            id: "category".into(),
            label: "หมวดหมู่".into(),
        },
        STATUS.definition(),
        ORDER.definition(),
    ]
}

fn forum_id(path: &str) -> ResultOf<&str> {
    let (id, page) = path
        .strip_prefix("forum-")
        .and_then(|p| p.strip_suffix(".html"))
        .and_then(|p| p.split_once('-'))
        .ok_or(DENIED)?;
    decimal(page)?;
    decimal(id)
}

pub fn validate(path: &str) -> ResultOf<()> {
    forum_id(path)?;
    if !path.ends_with("-1.html") {
        return Err(DENIED.into());
    }
    Ok(())
}

fn script(doc: &Node, selector: &str) -> ResultOf<Value> {
    let text = doc.select_first(selector)?.ok_or(BAD)?.outer_html();
    let raw = text
        .split_once('>')
        .and_then(|(_, s)| s.rsplit_once("</"))
        .ok_or(BAD)?
        .0;
    serde_json::from_str(raw).map_err(|_| BAD.into())
}

fn matches(row: &Value, terms: &[&str], category: &str, status: &str) -> bool {
    if !category.is_empty() && row["g"] != category {
        return false;
    }
    if !status.is_empty() && (row["e"].as_u64().unwrap_or(0) != 0) != (status == "ended") {
        return false;
    }
    if terms.is_empty() {
        return true;
    }
    let text = ["n", "s", "g", "d"]
        .iter()
        .filter_map(|k| row[*k].as_str())
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    terms.iter().all(|term| text.contains(term))
}

pub fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(path) = q.strip_prefix(&format!("{SITE}/")) {
        return Ok(one_book(details(&format!(
            "forum-{}-1.html",
            forum_id(path)?
        ))?));
    }
    let doc = document(&format!("{SITE}/forum.php?mod=guide"))?;
    let data = script(&doc, "script#dz8idx")?;
    let status = STATUS.selected(f)?.unwrap_or("");
    let category = filter_text(f, "category");
    let search = q.to_lowercase();
    let terms: Vec<_> = search.split_whitespace().collect();
    let mut rows: Vec<_> = array(&data)?
        .iter()
        .filter(|v| matches(v, &terms, category, status))
        .collect();
    let order = match mode {
        "popular" => "views",
        "latest" => "latest",
        _ => ORDER.selected(f)?.unwrap_or("views"),
    };
    match order {
        "latest" => rows.sort_by_key(|v| Reverse(v["u"].as_u64().unwrap_or(0))),
        "rating" => rows.sort_by(|a, b| {
            b["r"]
                .as_f64()
                .unwrap_or(0.0)
                .total_cmp(&a["r"].as_f64().unwrap_or(0.0))
                .then_with(|| b["rc"].as_u64().cmp(&a["rc"].as_u64()))
                .then_with(|| b["v"].as_u64().cmp(&a["v"].as_u64()))
        }),
        "title" => rows.sort_by(|a, b| a["n"].as_str().cmp(&b["n"].as_str())),
        _ => rows.sort_by_key(|v| Reverse(v["v"].as_u64().unwrap_or(0))),
    }
    // The guide includes the entire site. Return bounded chunks to the host.
    let start = (n as usize - 1) * 50;
    let mut books = vec![];
    for row in rows.iter().skip(start).take(50) {
        let id = row["f"].as_u64().ok_or(BAD)?;
        let path = format!("forum-{id}-1.html");
        validate(&path)?;
        books.push(book(&path, required(&row["n"])?, row["c"].as_str())?);
    }
    Ok(BookPage {
        books,
        has_next_page: start + 50 < rows.len(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    validate(path)?;
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let head = doc.select_first("section.dz8-sh")?.ok_or(BAD)?;
    let title = field(&head, "h1")?.ok_or(BAD)?;
    let mut desc = field(&head, "#dz8desc")?.into_iter().collect::<Vec<_>>();
    if let Some(alt) = field(&head, ".dz8-sh-alt")? {
        desc.extend(
            alt.split_once(": ")
                .map_or(alt.as_str(), |p| p.1)
                .split('︱')
                .map(str::trim)
                .filter(|s| !s.is_empty() && *s != title)
                .map(str::to_owned),
        );
    }
    let genres = field(&head, ".dz8-shchip-genre")?
        .map(|g| {
            g.split_once(' ')
                .map_or(g.as_str(), |p| p.1)
                .trim()
                .to_owned()
        })
        .into_iter()
        .collect();
    let status = match field(&head, ".dz8-sh-tags .dz8-stamp")?.as_deref() {
        Some("กำลังออก") => Some("Ongoing".into()),
        Some("จบแล้ว") => Some("Completed".into()),
        _ => None,
    };
    Ok(BookDetails {
        key,
        title,
        cover_url: cover(attr(&head, ".dz8-sh-cov img", "src")?.as_deref()),
        author: None,
        genres,
        status,
        description: (!desc.is_empty()).then(|| desc.join("\n\n")),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut publication = Publication::default();
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        publication.title = field(&doc, "section.dz8-sh h1")?;
        let translator = field(&doc, ".dz8-sh-chips a[href*='uid='] b")?;
        let rows = script(&doc, "script#dz8chidx")?;
        for row in array(&rows)? {
            // Neither a preview nor a missing price is an open chapter.
            if row[3].as_u64() != Some(0) {
                continue;
            }
            let id = row[1].as_u64().ok_or(BAD)?.to_string();
            let number = row[0].as_str().and_then(|s| s.parse().ok());
            let mut item = chapter(path, &id, required(&row[2])?, number)?;
            item.date_upload = row[5]
                .as_i64()
                .filter(|s| *s > 0)
                .and_then(|s| s.checked_mul(1000));
            publication.credit(&item, translator.as_deref());
            chapters.push(item);
        }
    }
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let chapter_url = format!("{SITE}/thread-{}-1-1.html", decimal(id)?);
    let doc = document(&chapter_url)?;
    let pg = attr(&doc, "#dz8pages[data-pg]", "data-pg")?
        .filter(|s| !s.trim().is_empty())
        .ok_or(DENIED)?;
    let data = form_query(
        &format!("{SITE}/plugin.php?id=dong_wallet:pages"),
        &format!("pg={}", encode(&pg)),
    )?;
    let mut urls = vec![];
    for url in array(&data["img"])? {
        urls.push(image(SITE, required(url)?)?);
    }
    if urls.is_empty() {
        return Err(DENIED.into());
    }
    Ok(Images::Direct(urls))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn public_forum_routes() {
        assert_eq!(forum_id("forum-17-2.html").ok(), Some("17"));
        assert!(validate("forum-17-2.html").is_err());
        assert!(validate("forum-17-1.html?extra").is_err());
    }
    #[test]
    fn terms_can_span_title_and_genre() {
        let row = serde_json::json!({"n":"Cloud","g":"Drama","e":1});
        assert!(matches(&row, &["cloud", "drama"], "Drama", "ended"));
        assert!(!matches(&row, &["cloud"], "", "ongoing"));
    }
}
