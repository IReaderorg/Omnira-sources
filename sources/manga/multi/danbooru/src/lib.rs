//! Danbooru public pools, artists, and image variants. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use serde_json::Value;
#[derive(Default)]
struct Provider;
static SITE: Site = Site {
    id: "org.omnira.multi.danbooru",
    name: "Danbooru",
    lang: "multi",
    kind: "manga",
    direction: "ltr",
    nsfw: true,
    latest: true,
    origins: &["https://danbooru.donmai.us"],
    description: "Danbooru public pools, artists and image posts.",
};
const TYPE: Select<'static> = Select {
    id: "type",
    label: "Type",
    options: &[("Pools", "pools"), ("Artists", "artists")],
};
const ORDER: Select<'static> = Select {
    id: "order",
    label: "Order",
    options: &[
        ("Last updated", "updated_at"),
        ("Name", "name"),
        ("Recently created", "created_at"),
        ("Post count", "post_count"),
    ],
};
const CAT: Select<'static> = Select {
    id: "category",
    label: "Category",
    options: &[
        ("Series", "series"),
        ("Collection", "collection"),
        ("All", ""),
    ],
};
fn split(key: &str) -> ResultOf<(&str, u64, bool)> {
    let (base, split) = if let Some(v) = key.strip_prefix("split/") {
        (v, true)
    } else {
        (key, false)
    };
    let (kind, id) = base.split_once('/').ok_or(DENIED)?;
    if !matches!(kind, "pools" | "artists" | "posts") || (split && kind != "pools") {
        return Err(DENIED.into());
    }
    Ok((kind, id.parse::<u64>().map_err(|_| DENIED)?, split))
}
fn api(path: &str) -> ResultOf<Value> {
    serde_json::from_str(&ajax(&SITE, path)?).map_err(|_| INVALID.into())
}
fn posts(tag: &str, fields: &str) -> ResultOf<Vec<Value>> {
    let mut out = vec![];
    for page in 1..=4 {
        let mut v = api(&format!(
            "/posts.json?tags={}&limit=200&page={page}&only={}",
            enc(tag),
            enc(fields)
        ))?;
        let rows = v.as_array_mut().ok_or(INVALID)?;
        let last = rows.len() < 200;
        out.append(rows);
        if last {
            return Ok(out);
        }
    }
    Err(LIMIT.into())
}
fn preview(row: &Node) -> ResultOf<Option<String>> {
    let raw = row.select_first("source")?.and_then(|n| n.attr("srcset"));
    Ok(raw.and_then(|s| {
        SITE.image(s.rsplit(',').next()?.split_whitespace().next()?)
            .ok()
    }))
}
fn artist(v: &Value) -> ResultOf<BookItem> {
    Ok(BookItem {
        key: format!("artists/{}", v["id"].as_u64().ok_or(INVALID)?),
        title: v["name"].as_str().ok_or(INVALID)?.replace('_', " "),
        author: None,
        cover_url: None,
    })
}
fn field<'a>(f: &'a [FilterValue], id: &str) -> Option<&'a str> {
    f.iter()
        .find(|v| v.id == id)
        .map(|v| v.value.trim())
        .filter(|v| !v.is_empty())
}
fn variant(v: &Value) -> ResultOf<Option<String>> {
    if v["file_url"].as_str().is_none() {
        return Ok(None);
    }
    let best = v["media_asset"]["variants"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| {
            matches!(
                r["file_ext"].as_str(),
                Some("jpg" | "png" | "gif" | "webp" | "avif")
            )
        })
        .max_by_key(|r| (r["width"].as_u64().unwrap_or(0), r["type"] == "original"));
    best.map(|r| SITE.image(r["url"].as_str().ok_or(INVALID)?))
        .transpose()
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![
            TYPE.definition(),
            ORDER.definition(),
            CAT.definition(),
            FilterDef::Text {
                id: "description".into(),
                label: "Description".into(),
            },
            FilterDef::Text {
                id: "tags".into(),
                label: "Tags".into(),
            },
            FilterDef::Toggle {
                id: "split".into(),
                label: "Split posts into individual chapters".into(),
                default: false,
            },
        ]
    }
    fn browse(&self, list: &str, q: &str, page: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
        let mut books = vec![];
        let prefix = if field(f, "split") == Some("true") {
            "split/"
        } else {
            ""
        };
        if let Some(link) = q.strip_prefix("https://danbooru.donmai.us/") {
            if let Some(tag) = link.strip_prefix("posts?tags=") {
                if tag.contains(['&', '#', '?']) {
                    return Err(DENIED.into());
                }
                let data = api(&format!(
                    "/artists.json?search%5Bname%5D={tag}&only=id%2Cname"
                ))?;
                if let Some(v) = data.as_array().ok_or(INVALID)?.first() {
                    books.push(artist(v)?);
                }
            } else {
                let path = link.split('?').next().ok_or(DENIED)?.trim_end_matches('/');
                let key = if path.starts_with("pools/") {
                    format!("{prefix}{path}")
                } else {
                    path.into()
                };
                let b = self.details(&key)?;
                books.push(BookItem {
                    key,
                    title: b.title,
                    author: b.author,
                    cover_url: b.cover_url,
                });
            }
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
        let order = match list {
            "latest" => Some("created_at"),
            "popular" => None,
            _ => Some(ORDER.selected(f)?.unwrap_or("updated_at")),
        };
        if list == "search" && TYPE.selected(f)? == Some("artists") {
            let mut path = format!(
                "/artists.json?search%5Bis_deleted%5D=false&only=id%2Cname&limit=50&page={page}"
            );
            if let Some(o) = order {
                path.push_str(&format!("&search%5Border%5D={o}"));
            }
            if !q.is_empty() {
                path.push_str(&format!("&search%5Bany_name_matches%5D=*{}*", enc(q)));
            }
            let rows = api(&path)?;
            for row in rows.as_array().ok_or(INVALID)? {
                books.push(artist(row)?);
            }
            return Ok(BookPage {
                has_next_page: books.len() == 50,
                books,
            });
        }
        let mut url = format!(
            "{}/pools/gallery?search[category]={}",
            SITE.base(),
            CAT.selected(f)?.unwrap_or("series")
        );
        for (id, name) in [
            ("tags", "post_tags_match"),
            ("description", "description_matches"),
        ] {
            if let Some(v) = field(f, id) {
                url.push_str(&format!("&search%5B{name}%5D={}", enc(v)));
            }
        }
        if let Some(o) = order {
            url.push_str(&format!("&search[order]={o}"));
        }
        url.push_str(&format!("&page={page}"));
        if !q.is_empty() {
            url.push_str(&format!("&search%5Bname_contains%5D={}", enc(q)));
        }
        let d = Node::parse(&get(&url)?)?;
        for row in d.select("article.post-preview")? {
            let link = row
                .select_first(".post-preview-link")?
                .and_then(|a| a.attr("href"))
                .ok_or(INVALID)?;
            let key = format!("{prefix}{}", links::path(&SITE, "pools/gallery", &link)?);
            split(&key)?;
            books.push(BookItem {
                key,
                title: row.select_first("div.text-center")?.ok_or(INVALID)?.text(),
                author: None,
                cover_url: preview(&row)?,
            });
        }
        Ok(BookPage {
            books,
            has_next_page: d.select_first("a.paginator-next")?.is_some(),
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (kind, id, _) = split(key)?;
        let d = Node::parse(&get(&format!("{}/{kind}/{id}", SITE.base()))?)?;
        let mut genres = vec![];
        let (title, author, description, cover_url) = match kind {
            "pools" => (
                d.select_first(".pool-category-series, .pool-category-collection")?
                    .or(d.select_first("h1")?)
                    .ok_or(INVALID)?
                    .text(),
                d.select_first("#description a[href*='artists']")?
                    .map(|n| n.text()),
                d.select_first("#description")?.map(|n| n.text()),
                None,
            ),
            "artists" => {
                let name = d.select_first("#a-show a.heading")?.ok_or(INVALID)?.text();
                let img = if let Some(row) = d.select_first("article.post-preview")? {
                    preview(&row)?
                } else {
                    None
                };
                (
                    name.clone(),
                    Some(name),
                    d.select_first(".artist-wiki")?.map(|n| n.text()),
                    img,
                )
            }
            _ => {
                let authors = d
                    .select("ul.artist-tag-list a.search-tag")?
                    .iter()
                    .map(|n| n.text())
                    .collect::<Vec<_>>();
                genres.extend(
                    d.select("#tag-list ul:not(.artist-tag-list) a.search-tag")?
                        .iter()
                        .map(|n| n.text()),
                );
                (
                    d.select_first("title")?
                        .ok_or(INVALID)?
                        .text()
                        .trim_end_matches(" | Danbooru")
                        .into(),
                    (!authors.is_empty()).then(|| authors.join(", ")),
                    d.select_first("#post-info-rating")?.map(|n| n.text()),
                    d.select_first("meta[property='og:image']")?
                        .and_then(|n| n.attr("content"))
                        .and_then(|s| SITE.image(&s).ok()),
                )
            }
        };
        Ok(BookDetails {
            key: key.into(),
            title,
            author,
            genres,
            description,
            cover_url,
            status: None,
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let (kind, id, individual) = split(key)?;
        let mut out = vec![];
        if kind == "pools" {
            let pool = api(&format!("/pools/{id}.json"))?;
            if pool["id"].as_u64() != Some(id) {
                return Err(DENIED.into());
            }
            let date = pool["updated_at"].as_str().and_then(time::timestamp);
            if !individual {
                return Ok(vec![ChapterItem {
                    key: chapter_key(key, "pool"),
                    title: "Oneshot".into(),
                    number: None,
                    date_upload: date,
                }]);
            }
            let ids = pool["post_ids"].as_array().ok_or(INVALID)?;
            for (i, n) in ids.iter().enumerate() {
                let post = n.as_u64().ok_or(INVALID)?;
                out.push(ChapterItem {
                    key: chapter_key(key, &post.to_string()),
                    title: format!("Post {}", i + 1),
                    number: None,
                    date_upload: if i + 1 == ids.len() { date } else { None },
                });
            }
        } else {
            let query = if kind == "artists" {
                api(&format!("/artists/{id}.json?only=id%2Cname"))?["name"]
                    .as_str()
                    .ok_or(INVALID)?
                    .to_owned()
            } else {
                format!("id:{id}")
            };
            for row in posts(&query, "id,created_at,file_url")? {
                if row["file_url"].as_str().is_none() {
                    continue;
                }
                let n = row["id"].as_u64().ok_or(INVALID)?;
                out.push(ChapterItem {
                    key: chapter_key(key, &n.to_string()),
                    title: format!("Post #{n}"),
                    number: None,
                    date_upload: row["created_at"].as_str().and_then(time::timestamp),
                });
            }
            out.reverse();
        }
        Ok(out)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let (kind, id, individual) = split(key)?;
        let suffix = part.strip_prefix(&chapter_key(key, "")).ok_or(DENIED)?;
        let many = kind == "pools" && !individual;
        let tag = if many && suffix == "pool" {
            format!("ordpool:{id}")
        } else {
            if !self.chapters(key)?.iter().any(|c| c.key == part) {
                return Err(DENIED.into());
            }
            format!("id:{suffix}")
        };
        let mut out = vec![];
        for row in posts(&tag, "id,file_url,media_asset[variants]")? {
            if !many && row["id"].as_u64() != suffix.parse::<u64>().ok() {
                return Err(DENIED.into());
            }
            if let Some(url) = variant(&row)? {
                out.push(url);
            }
        }
        Ok(out)
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
