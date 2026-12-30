// SPDX-License-Identifier: GPL-3.0-or-later
//! Public metadata and user-selected direct links only. See NOTICE.
#[path = "../../../../anime/en/bingecloud/src/catalog.rs"]
mod catalog;
#[path = "../../../../series/en/watchdrama/src/direct.rs"]
mod direct;
use omnira_cloud_video::renditions;

omnira_source_sdk::export_extended_source!(catalog::Video<4>);

const ID: &str = "org.omnira.tr.trt1";
const PROVIDER: &str = "trt1";
const NAME: &str = "TRT 1";
const LANG: &str = "tr";
const NSFW: bool = false;
const ORIGINS: &[&str] = &["https://www.trt1.com.tr"];
const DESCRIPTION: &str =
    "TRT 1 güncel ve arşiv dizileri. Yalnızca TRT tarafından doğrudan sunulan bölümler.";

use catalog::{field, get};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    host::utilities::html_rows,
    protocol::*,
    simple::encode_query_component,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
const LINKS: Option<catalog::Links> = Some(resolve);
const SECTIONS: &[(&str, &str)] = &[("current", "Güncel Diziler"), ("archive", "Arşiv Diziler")];
const GRID: &str = "GridGenerator";

fn kind(_: &str) -> &'static str {
    "series"
}

fn identify(path: &str) -> Result<&str, Failure> {
    path.strip_prefix("diziler/")
        .filter(|id| direct::slug(id, 128))
        .ok_or(Failure::InvalidResponse)
}

// The site publishes its page tree as static JSON. Never execute scripts,
// scrape another page's player, or follow a YouTube ID as an asset.
fn data(body: &str) -> Result<Value, Failure> {
    let json = body
        .split("<script")
        .skip(1)
        .find_map(|node| {
            let (attrs, rest) = node.split_once('>')?;
            if !attrs
                .split_ascii_whitespace()
                .any(|a| matches!(a, r#"id="__NEXT_DATA__""# | "id='__NEXT_DATA__'"))
            {
                return None;
            }
            rest.split_once("</script>").map(|p| p.0)
        })
        .ok_or(Failure::InvalidResponse)?;
    serde_json::from_str(json).map_err(|_| Failure::InvalidResponse)
}

fn component<'a>(doc: &'a Value, name: &str) -> Option<&'a Value> {
    doc.pointer("/props/pageProps/pageComponents/componentData")?
        .as_array()?
        .iter()
        .map(|c| &c["data"])
        .find(|block| block["component"] == name)
}

fn grid(doc: &Value) -> Result<(&[Value], u32), Failure> {
    let grid = component(doc, GRID).ok_or(Failure::Unavailable)?;
    let items = grid["data"]
        .as_array()
        .filter(|a| a.len() <= 256)
        .ok_or(Failure::InvalidResponse)?;
    let count = match &grid["pagination"]["totalPages"] {
        Value::Null => 1,
        n => n
            .as_u64()
            .or_else(|| {
                let digits = n.as_str()?.trim();
                if !digits.bytes().all(|c| c.is_ascii_digit()) {
                    return None;
                }
                digits.parse().ok()
            })
            .filter(|n| *n <= 500)
            .ok_or(Failure::InvalidResponse)?
            .max(1) as u32,
    };
    Ok((items, count))
}

fn list(section: &str, search: Option<&str>, page: u32) -> Result<BookPage, Failure> {
    let suffix = if page == 1 {
        String::new()
    } else {
        format!("/{page}")
    };
    let path = match search {
        Some(q) if q.contains(['/', '\\']) || matches!(q, "." | "..") => {
            return Err(Failure::InvalidResponse);
        }
        Some(q) => format!(
            "arama/{}{suffix}?contenttype=series",
            encode_query_component(q)
        ),
        None => format!("diziler{suffix}?archive={}", section == "archive"),
    };
    let doc = data(&get(&format!("{}/{path}", ORIGINS[0]))?)?;
    let (items, total) = grid(&doc)?;
    let mut seen = BTreeSet::new();
    let books = items
        .iter()
        .filter_map(|row| {
            if row["type"] != "series" || !direct::public(row) {
                return None;
            }
            let path = field(&row["path"])?;
            let id = identify(path.strip_prefix('/')?).ok()?;
            if !seen.insert(id) {
                return None;
            }
            let title = field(&row["title"])?.into();
            let cover_url = ["verticalImage", "horizontalImage"]
                .iter()
                .find_map(|key| direct::home_href(field(&row["images"][key])?));
            Some(BookItem {
                key: format!("{}{path}", ORIGINS[0]),
                title,
                author: None,
                cover_url,
            })
        })
        .collect();
    Ok(BookPage {
        books,
        has_next_page: page < total,
    })
}

fn details(key: &str, _: &str) -> Result<BookDetails, Failure> {
    let doc = data(&get(key)?)?;
    let title = component(&doc, "Breadcrumbs")
        .and_then(|c| c["data"].as_array())
        .and_then(|items| items.iter().rev().find_map(|r| field(&r["title"])))
        .or_else(|| {
            doc.pointer("/props/pageProps/data/pageSeo")?
                .as_array()?
                .iter()
                .find_map(|r| {
                    if r["seoKey"] == "title" {
                        field(&r["seoValue"])
                    } else {
                        None
                    }
                })
        })
        .ok_or(Failure::InvalidResponse)?;
    let detail = component(&doc, "MediaDetailCard")
        .map(|v| &v["data"])
        .unwrap_or(&Value::Null);
    let cover_url = field(&detail["media"]["src"])
        .filter(|_| detail["media"]["type"] == "image")
        .and_then(direct::home_href);
    let description = detail["detail"]
        .as_str()
        .and_then(|s| html_rows(s, "body", &[("", "")], 1).ok())
        .and_then(|values| values.into_iter().next()?.into_iter().next()?);
    Ok(BookDetails {
        key: key.into(),
        title: title.into(),
        cover_url,
        description,
        author: None,
        status: None,
        genres: vec![],
    })
}

fn fetch(id: &str, n: u32) -> Result<Value, Failure> {
    let suffix = if n == 1 {
        String::new()
    } else {
        format!("/{n}")
    };
    data(&get(&format!("{}/diziler/{id}/bolum{suffix}", ORIGINS[0]))?)
}

fn number(row: &Value, id: &str) -> Option<u32> {
    if row["type"] != "series-episode" || !direct::public(row) {
        return None;
    }
    let (series, index) = field(&row["path"])?
        .strip_prefix("/diziler/")?
        .split_once("/bolum/")?;
    if series != id || !direct::slug(index, 112) {
        return None;
    }
    index.split('-').next()?.parse().ok().filter(|i| *i > 0)
}

fn index(req: &Request, id: &str) -> Result<Page, Failure> {
    // Maximum four source calls in an index page and four pages in the
    // reader. Never label the beginning of a longer archive as complete.
    let (start, expected) = match req.cursor.as_deref() {
        None => (1, None),
        Some(c) => {
            let (n, max) = c.split_once('-').ok_or(Failure::Stale)?;
            let n = n
                .parse::<u32>()
                .ok()
                .filter(|v| matches!(v, 5 | 9 | 13))
                .ok_or(Failure::Stale)?;
            (n, Some(max.parse::<u32>().map_err(|_| Failure::Stale)?))
        }
    };
    let mut expected = expected;
    let mut entries = BTreeMap::<u32, (String, direct::Item)>::new();
    let mut next = None;
    for n in start..start + 4 {
        let doc = fetch(id, n)?;
        let (items, total) = grid(&doc)?;
        if total > 16 {
            return Err(Failure::Unsupported);
        }
        if expected.is_some_and(|v| v != total) {
            return Err(Failure::Stale);
        }
        expected = Some(total);
        for row in items {
            let Some(number) = number(row, id) else {
                continue;
            };
            let path = field(&row["path"]).ok_or(Failure::InvalidResponse)?;
            if let Some(old) = entries.get(&number) {
                if old.0 != path {
                    return Err(Failure::InvalidResponse);
                }
                continue;
            }
            let label = field(&row["title"])
                .filter(|s| s.len() <= 200)
                .map(str::to_owned)
                .unwrap_or_else(|| format!("{number}. Bölüm"));
            let part = direct::Item {
                key: format!("episode-{number}"),
                label,
                number,
                season: 1,
                handle: format!("{id}.{n}.{number}"),
            };
            entries.insert(number, (path.into(), part));
        }
        if n >= total {
            break;
        }
        if n == start + 3 {
            next = Some(format!("{}-{total}", n + 1));
        }
    }
    direct::page(
        &req.work_key,
        entries.into_values().map(|v| v.1).collect(),
        next,
        ORIGINS[0],
    )
}

fn media(doc: &Value) -> Result<Value, Failure> {
    let detail = component(doc, "MediaDetailCard").ok_or(Failure::Unavailable)?;
    let media = &detail["data"]["media"];
    if !direct::public(detail) || !direct::public(&detail["data"]) || !direct::public(media) {
        return Err(Failure::Permission);
    }
    if media["platform"] != "asset" {
        return Err(Failure::Unsupported);
    }
    field(&media["src"])
        .and_then(direct::stream)
        .ok_or(Failure::Unavailable)
}

fn resolve(req: &Request, handle: &str) -> Result<Page, Failure> {
    direct::selected(req, handle, "series", |suffix, links| {
        let (id, rest) = suffix.split_once('.').ok_or(Failure::InvalidResponse)?;
        let (page, n) = rest.split_once('.').ok_or(Failure::InvalidResponse)?;
        if !direct::slug(id, 128) {
            return Err(Failure::InvalidResponse);
        }
        let page = page
            .parse::<u32>()
            .ok()
            .filter(|v| (1..=16).contains(v))
            .ok_or(Failure::InvalidResponse)?;
        let n = n.parse::<u32>().map_err(|_| Failure::InvalidResponse)?;
        let doc = fetch(id, page)?;
        let (items, _) = grid(&doc)?;
        let mut candidates = items
            .iter()
            .filter(|r| number(r, id) == Some(n))
            .filter_map(|r| field(&r["path"]));
        let path = candidates.next().ok_or(Failure::Stale)?;
        if candidates.any(|p| p != path) {
            return Err(Failure::Stale);
        }
        let player = data(&get(&format!("{}{path}", ORIGINS[0]))?)?;
        direct::emit(&[media(&player)?], &[], links)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn reject_external_players_and_locked_media() {
        let doc = |platform: &str, paid: bool| {
            json!({"props":{"pageProps":{"pageComponents":{"componentData":[{"data":{
            "component":"MediaDetailCard","data":{"isPaid":paid,"media":{"platform":platform,"src":"https://media.example.test/file.m3u8"}}}}]}}}})
        };
        let page = format!(
            r#"<script type="application/json" id="__NEXT_DATA__">{}</script>"#,
            doc("asset", false)
        );
        assert_eq!(
            media(&data(&page).unwrap()).unwrap()["url"],
            "https://media.example.test/file.m3u8"
        );
        assert_eq!(
            media(&doc("youtube", false)).err(),
            Some(Failure::Unsupported)
        );
        assert_eq!(media(&doc("asset", true)).err(), Some(Failure::Permission));
        assert!(data(r#"<script src="https://example.test/player"></script>"#).is_err());
    }
    #[test]
    fn grid_accepts_only_bounded_page_counts() {
        let doc = |total: Value| {
            json!({"props":{"pageProps":{"pageComponents":{"componentData":[{"data":{
        "component":"GridGenerator","data":[],"pagination":{"totalPages":total}}}]}}}})
        };
        for value in [json!("2"), json!(2)] {
            assert_eq!(grid(&doc(value)).unwrap().1, 2);
        }
        assert_eq!(grid(&doc(json!("0"))).unwrap().1, 1);
        for value in [
            json!("501"),
            json!("+2"),
            json!(false),
            json!("1.5"),
            json!(""),
        ] {
            assert!(grid(&doc(value)).is_err());
        }
    }

    #[test]
    fn exact_published_episode_only() {
        let mut row = json!({"type":"series-episode","path":"/diziler/example/bolum/12-yeni"});
        assert_eq!(number(&row, "example"), Some(12));
        assert_eq!(number(&row, "another"), None);
        row["type"] = "clip".into();
        assert_eq!(number(&row, "example"), None);
    }
}
