//! Comick (Unoriginal). See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use serde_json::Value;
mod search;

static SITE: Site = Site {
    id: "org.omnira.multi.comicklive",
    name: "Comick (Unoriginal)",
    lang: "multi",
    kind: "manga",
    direction: "rtl",
    nsfw: true,
    latest: true,
    origins: &["https://comick.live", "https://comick.art"],
    description: "Comick mirror search and language-filtered chapter lists.",
};
#[derive(Default)]
struct Provider;
fn mirror(which: &str) -> ResultOf<Site> {
    let i = match which {
        "live" => 0,
        "art" => 1,
        _ => return Err(DENIED.into()),
    };
    Ok(Site {
        origins: &SITE.origins[i..i + 1],
        ..SITE
    })
}
fn slug(s: &str) -> ResultOf<&str> {
    safe_path(s)?;
    if s.contains(['/', ':', '?']) {
        return Err(DENIED.into());
    }
    Ok(s)
}
fn identity(key: &str) -> ResultOf<(Site, &str, &str)> {
    let (which, rest) = key.split_once('/').ok_or(DENIED)?;
    let (langs, id) = rest.split_once('/').ok_or(DENIED)?;
    if search::languages(langs)? != langs {
        return Err(DENIED.into());
    }
    Ok((mirror(which)?, langs, slug(id)?))
}
fn api(site: &Site, p: &str) -> ResultOf<Value> {
    serde_json::from_str(&get(&format!("{}/api/{p}", site.base()))?).map_err(|_| INVALID.into())
}
fn embedded(site: &Site, p: &str, sel: &str) -> ResultOf<Value> {
    let doc = Node::parse(&get(&format!("{}/comic/{p}", site.base()))?)?;
    let raw = doc.select_first(sel)?.ok_or(INVALID)?.outer_html();
    let json = raw
        .split_once('>')
        .and_then(|v| v.1.rsplit_once("</"))
        .ok_or(INVALID)?
        .0;
    serde_json::from_str(json).map_err(|_| INVALID.into())
}
fn cover(site: &Site, row: &Value) -> Option<String> {
    site.image(row["default_thumbnail"].as_str()?).ok()
}
fn index(key: &str) -> ResultOf<Vec<(ChapterItem, String)>> {
    let (site, langs, work) = identity(key)?;
    let mut out = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for page in 1..=12 {
        let mut args = vec![];
        if langs != "all" && !langs.contains(',') {
            args.push(format!("lang={langs}"));
        }
        if page > 1 {
            args.push(format!("page={page}"));
        }
        let mut path = format!("comics/{work}/chapter-list");
        if !args.is_empty() {
            path.push('?');
            path.push_str(&args.join("&"));
        }
        let response = api(&site, &path)?;
        for row in response["data"].as_array().ok_or(INVALID)? {
            let lang = slug(row["lang"].as_str().ok_or(INVALID)?)?;
            if langs != "all" && !langs.split(',').any(|code| code == lang) {
                continue;
            }
            let hid = slug(row["hid"].as_str().ok_or(INVALID)?)?;
            let chap = slug(row["chap"].as_str().ok_or(INVALID)?)?;
            if !seen.insert(hid.to_string()) {
                continue;
            }
            let mut title = String::new();
            if let Some(vol) = row["vol"].as_str().filter(|v| !v.is_empty()) {
                title.push_str(&format!("Vol. {vol} "));
            }
            title.push_str(&format!("Ch. {chap}"));
            if let Some(s) = row["title"].as_str().filter(|s| !s.is_empty()) {
                title.push_str(&format!(": {s}"));
            }
            let groups = row["group_name"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>();
            title.push_str(&format!(" [{lang}]"));
            if !groups.is_empty() {
                title.push_str(&format!(" {}", groups.join(", ")));
            }
            let info = ChapterItem {
                key: chapter_key(key, hid),
                title,
                number: chap.parse::<f32>().ok().filter(|v| v.is_finite()),
                date_upload: row["created_at"].as_str().and_then(time::timestamp),
            };
            out.push((info, format!("{work}/{hid}-chapter-{chap}-{lang}")));
        }
        if page
            >= response["pagination"]["last_page"]
                .as_u64()
                .ok_or(INVALID)?
        {
            out.reverse();
            return Ok(out);
        }
    }
    Err(LIMIT.into())
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        search::filters()
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        identity(key)
            .map(|v| v.1)
            .ok()
            .filter(|s| *s != "all" && !s.contains(','))
            .unwrap_or("multi")
    }
    fn browse(
        &self,
        listing: &str,
        q: &str,
        page: u32,
        fields: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let choice = search::MIRROR.selected(fields)?.unwrap_or("live");
        let site = mirror(choice)?;
        let langs = search::languages(search::value(fields, "langs"))?;
        let mut books = vec![];
        for (origin, which) in SITE.origins.iter().zip(["live", "art"]) {
            if let Some(p) = q.strip_prefix(&format!("{origin}/comic/")) {
                let b = self.details(&format!(
                    "{which}/{langs}/{}",
                    slug(p.split('/').next().ok_or(DENIED)?)?
                ))?;
                books.push(BookItem {
                    key: b.key,
                    title: b.title,
                    author: b.author,
                    cover_url: b.cover_url,
                });
                return Ok(BookPage {
                    books,
                    has_next_page: false,
                });
            }
        }
        let (data, has_next_page) = search::list(&site, listing, q, page, fields)?;
        for row in data["data"].as_array().ok_or(INVALID)? {
            let id = slug(row["slug"].as_str().ok_or(INVALID)?)?;
            books.push(BookItem {
                key: format!("{choice}/{langs}/{id}"),
                title: row["title"].as_str().ok_or(INVALID)?.into(),
                author: None,
                cover_url: cover(&site, row),
            });
        }
        Ok(BookPage {
            books,
            has_next_page,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (site, _, id) = identity(key)?;
        let row = embedded(&site, id, "#comic-data")?;
        if row["slug"] != id {
            return Err(DENIED.into());
        }
        let status = match row["status"].as_i64() {
            Some(1) => Some("Ongoing"),
            Some(2) => Some(if row["translation_completed"] == true {
                "Completed"
            } else {
                "Publishing finished"
            }),
            Some(3) => Some("Cancelled"),
            Some(4) => Some("Hiatus"),
            _ => None,
        };
        let authors = row["authors"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v["name"].as_str())
            .collect::<Vec<_>>();
        let mut genres: Vec<_> = row["md_comic_md_genres"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v["md_genres"]["name"].as_str().map(String::from))
            .collect();
        for k in ["demographic_name", "content_rating", "country"] {
            if let Some(v) = row[k].as_str().filter(|s| !s.is_empty()) {
                genres.push(v.into());
            }
        }
        Ok(BookDetails {
            key: key.into(),
            title: row["title"].as_str().ok_or(INVALID)?.into(),
            author: (!authors.is_empty()).then(|| authors.join(", ")),
            cover_url: cover(&site, &row),
            status: status.map(String::from),
            genres,
            description: row["parsed"]
                .as_str()
                .map(Node::parse)
                .transpose()?
                .map(|n| n.text()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        Ok(index(key)?.into_iter().map(|v| v.0).collect())
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let (site, _, _) = identity(key)?;
        let (_, p) = index(key)?
            .into_iter()
            .find(|v| v.0.key == part)
            .ok_or(DENIED)?;
        let data = embedded(&site, &p, "#sv-data")?;
        data["chapter"]["images"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|v| site.image(v["url"].as_str().ok_or(INVALID)?))
            .collect()
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
