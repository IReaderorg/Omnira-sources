//! Tailspace. See NOTICE.
use mihon_illustrated::*;
use mihon_route::{slug, turbo};
use omnira_source_sdk::{simple::encode_query_component as enc, templates::catalog::Select};
use serde_json::Value;
use std::collections::{BTreeSet, VecDeque};
static SITE: Site = Site {
    id: "org.omnira.en.tailspace",
    name: "Tailspace",
    lang: "en",
    kind: "manga",
    direction: "ltr",
    nsfw: true,
    latest: true,
    origins: &["https://tailspace.com", "https://pics.tailspace.com"],
    description: "Tailspace comic search and linked series.",
};
const BROWSE: &str = "routes/pages/browse/BrowsePage";
const COMIC: &str = "routes/pages/comic/ComicPage";
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[
        ("Updated", ""),
        ("Trending", "trending"),
        ("Score (popularity)", "score-(popularity)"),
        ("Average score (quality)", "average-score (quality)"),
        ("Most pages", "most-pages"),
        ("Fewest pages", "fewest-pages"),
        ("Random", "random"),
    ],
};
#[derive(Default)]
struct Provider;
fn comic(id: &str) -> ResultOf<Value> {
    let url = format!(
        "{}/c/{}.data?_routes={}",
        SITE.base(),
        slug(id)?,
        enc(COMIC)
    );
    let mut response = turbo(&get(&url)?, Some(COMIC))?;
    let v = response["comic"].take();
    if v["slug"] != id {
        return Err(DENIED.into());
    }
    Ok(v)
}
fn series(key: &str) -> ResultOf<VecDeque<Value>> {
    let (mode, id) = key.split_once('/').ok_or(DENIED)?;
    if !matches!(mode, "series" | "single") {
        return Err(DENIED.into());
    }
    let anchor = comic(id)?;
    let mut seen = BTreeSet::from([anchor["id"].as_u64().ok_or(INVALID)?]);
    let mut list = VecDeque::from([anchor]);
    if mode == "series" {
        for (field, back) in [("previousComic", true), ("nextComic", false)] {
            loop {
                let edge = if back { list.front() } else { list.back() }.ok_or(INVALID)?;
                let Some(target) = edge[field]["slug"].as_str() else {
                    break;
                };
                if list.iter().any(|v| v["slug"] == target) {
                    break;
                }
                if list.len() >= 10 {
                    return Err(LIMIT.into());
                }
                let item = comic(target)?;
                if !seen.insert(item["id"].as_u64().ok_or(INVALID)?) {
                    break;
                }
                if back {
                    list.push_front(item);
                } else {
                    list.push_back(item);
                }
            }
        }
    }
    Ok(list)
}
fn title(s: &str) -> &str {
    let lower = s.to_ascii_lowercase();
    for (pos, c) in lower.char_indices() {
        if !c.is_alphabetic() || lower[..pos].ends_with(char::is_alphabetic) {
            continue;
        }
        let Some(part) = lower[pos..].split(|c: char| !c.is_alphabetic()).next() else {
            continue;
        };
        if matches!(
            part,
            "chapter"
                | "chap"
                | "ch"
                | "part"
                | "pt"
                | "vol"
                | "volume"
                | "issue"
                | "episode"
                | "ep"
                | "act"
        ) && lower[pos + part.len()..]
            .trim_start_matches(['.', ' ', '#'])
            .starts_with(|c: char| c.is_ascii_digit())
        {
            let name = s[..pos].trim_end_matches([' ', '-', '–', '—', ':', ',', '|', '(']);
            if !name.is_empty() {
                return name;
            }
        }
    }
    s
}
fn item(mode: &str, v: &Value) -> ResultOf<BookItem> {
    let name = v["name"].as_str().ok_or(INVALID)?;
    let title = if mode == "series" { title(name) } else { name };
    let id = v["id"].as_u64().ok_or(INVALID)?;
    let version = v["thumbnailVersion"].as_u64().unwrap_or(0);
    let cover = SITE.image(&format!(
        "{}/comics/{id}/thumbnail-2x.webp?v={version}",
        SITE.origins[1]
    ))?;
    Ok(BookItem {
        key: format!("{mode}/{}", slug(v["slug"].as_str().ok_or(INVALID)?)?),
        title: title.into(),
        author: v["artistName"].as_str().map(String::from),
        cover_url: Some(cover),
    })
}
fn prose(v: &Value, out: &mut String) {
    match v["type"].as_str() {
        Some("text") => out.push_str(v["text"].as_str().unwrap_or("")),
        Some("hardBreak") => out.push('\n'),
        t => {
            for child in v["content"].as_array().into_iter().flatten() {
                prose(child, out);
            }
            if matches!(t, Some("paragraph" | "heading")) {
                out.push('\n');
            }
        }
    }
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        let mut filters = vec![SORT.definition()];
        for (id, label, default) in [
            ("series", "Combine linked entries", true),
            ("finishedOnly", "Finished only", false),
            ("sfwOnly", "Safe-ish only", false),
            ("Male", "Male", false),
            ("Female", "Female", false),
            ("Intersex", "Intersex", false),
            ("Mix", "Mix", false),
        ] {
            filters.push(FilterDef::Toggle {
                id: id.into(),
                label: label.into(),
                default,
            });
        }
        for (id, label) in [
            ("tag", "Include tag IDs"),
            ("excludeTag", "Exclude tag IDs"),
        ] {
            filters.push(FilterDef::Text {
                id: id.into(),
                label: label.into(),
            });
        }
        filters
    }
    fn browse(
        &self,
        listing: &str,
        q: &str,
        page: u32,
        fields: &[FilterValue],
    ) -> ResultOf<BookPage> {
        if page == 0 {
            return Err(INVALID.into());
        }
        let value = |id: &str| {
            fields
                .iter()
                .find(|v| v.id == id)
                .map(|v| v.value.trim())
                .unwrap_or("")
        };
        let mode = if value("series") == "false" {
            "single"
        } else {
            "series"
        };
        if let Some(p) = q.strip_prefix("https://tailspace.com/c/") {
            return Ok(BookPage {
                books: vec![item(mode, &comic(p.trim_end_matches('/'))?)?],
                has_next_page: false,
            });
        }
        let mut url = format!(
            "{}/browse.data?_routes={}&page={page}",
            SITE.base(),
            enc(BROWSE)
        );
        if listing == "popular" {
            url.push_str("&sort=trending");
        }
        if listing == "search" {
            if !q.is_empty() {
                url.push_str(&format!("&search={}", enc(q)));
            }
            if let Some(sort) = SORT.selected(fields)?.filter(|s| !s.is_empty()) {
                url.push_str(&format!("&sort={}", enc(sort)));
            }
            for category in ["Male", "Female", "Intersex", "Mix"] {
                if value(category) == "true" {
                    url.push_str(&format!("&c={category}"));
                }
            }
            for field in ["finishedOnly", "sfwOnly"] {
                if value(field) == "true" {
                    url.push_str(&format!("&{field}=true"));
                }
            }
            for field in ["tag", "excludeTag"] {
                for tag in value(field)
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    url.push_str(&format!(
                        "&{field}={}",
                        tag.parse::<u32>().map_err(|_| INVALID)?
                    ));
                }
            }
        }
        if url.len() > 4096 {
            return Err(LIMIT.into());
        }
        let data = turbo(&get(&url)?, Some(BROWSE))?;
        let books = data["comicsAndAds"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .filter(|v| v.get("slug").is_some())
            .map(|v| item(mode, v))
            .collect::<ResultOf<_>>()?;
        Ok(BookPage {
            books,
            has_next_page: u64::from(page) < data["numberOfPages"].as_u64().ok_or(INVALID)?,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let list = series(key)?;
        let first = list.front().ok_or(INVALID)?;
        let b = item(key.split_once('/').ok_or(DENIED)?.0, first)?;
        let artists = std::iter::once(&first["artist"])
            .chain(first["additionalArtists"].as_array().into_iter().flatten())
            .filter_map(|v| v["name"].as_str())
            .collect::<Vec<_>>();
        let description = list
            .iter()
            .filter_map(|v| v["description"].as_str())
            .find(|s| !s.trim().is_empty())
            .map(|s| {
                if !s.starts_with('{') {
                    return s.to_string();
                }
                let mut out = String::new();
                if let Ok(v) = serde_json::from_str(s) {
                    prose(&v, &mut out);
                }
                out.trim().to_string()
            });
        let status = if list.iter().any(|v| v["state"] == "wip") {
            Some("Ongoing")
        } else if list.iter().all(|v| v["state"] == "finished") {
            Some("Completed")
        } else {
            None
        };
        let mut genres = BTreeSet::new();
        for v in &list {
            if let Some(cat) = v["category"].as_str() {
                genres.insert(cat.to_string());
            }
            if let Some(sfw) = v["isSfw"].as_bool() {
                genres.insert(if sfw { "Safe-ish" } else { "Explicit" }.to_string());
            }
            genres.extend(
                v["tags"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|v| v["name"].as_str().map(String::from)),
            );
        }
        Ok(BookDetails {
            key: key.into(),
            title: b.title,
            cover_url: b.cover_url,
            author: (!artists.is_empty()).then(|| artists.join(", ")),
            status: status.map(String::from),
            genres: genres.into_iter().collect(),
            description,
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let list = series(key)?;
        list.iter()
            .enumerate()
            .map(|(i, v)| {
                let title = if list.len() == 1 {
                    "Chapter"
                } else {
                    v["name"].as_str().ok_or(INVALID)?
                };
                Ok(ChapterItem {
                    key: chapter_key(key, v["slug"].as_str().ok_or(INVALID)?),
                    title: title.into(),
                    number: Some((i + 1) as f32),
                    date_upload: v["published"].as_i64(),
                })
            })
            .collect()
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let p = part.split_once("/chapter/").ok_or(DENIED)?.1;
        let v = series(key)?
            .into_iter()
            .find(|v| v["slug"] == p)
            .ok_or(DENIED)?;
        let id = v["id"].as_u64().ok_or(INVALID)?;
        let mut pages = std::collections::BTreeMap::new();
        for page in v["pages"].as_array().ok_or(DENIED)? {
            let n = page["pageNumber"].as_u64().ok_or(INVALID)?;
            let file = slug(page["token"].as_str().ok_or(INVALID)?)?;
            let ext = page["fileType"].as_str().unwrap_or("jpg");
            if !matches!(ext, "jpg" | "jpeg" | "png" | "webp" | "avif" | "gif") {
                return Err(UNSUPPORTED.into());
            }
            let url = SITE.image(&format!("{}/comics/{id}/{file}.{ext}", SITE.origins[1]))?;
            if pages.insert(n, url).is_some() {
                return Err(INVALID.into());
            }
        }
        Ok(pages.into_values().collect())
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
