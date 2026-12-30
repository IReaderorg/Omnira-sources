//! ManhuaTop discovery and reader. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use serde_json::Value;

static SITE: Site = Site {
    id: "org.omnira.en.manhuatop",
    name: "ManhuaTop",
    lang: "en",
    origins: &["https://manhuatop.org"],
    nsfw: true,
    latest: true,
    direction: "vertical",
    kind: "manga",
    description: "ManhuaTop discovery and illustrated chapters.",
};
const FILTERS: [Select<'static>; 3] = [
    Select {
        id: "sort",
        label: "Sort by",
        options: &[
            ("Default", ""),
            ("Latest Update", "latest_update"),
            ("Newest", "newest"),
            ("Title", "title"),
            ("Highest Rated", "rating"),
            ("Most Viewed", "views"),
            ("Trending This Week", "trending-week"),
            ("Trending This Month", "trending-month"),
            ("Trending This Year", "trending-year"),
        ],
    },
    Select {
        id: "manga_type",
        label: "Type",
        options: &[
            ("All types", ""),
            ("Manhwa", "Manhwa"),
            ("Manga", "Manga"),
            ("Manhua", "Manhua"),
            ("Webtoons", "Webtoons"),
        ],
    },
    Select {
        id: "status",
        label: "Status",
        options: &[
            ("All statuses", ""),
            ("Ongoing", "on-going"),
            ("Completed", "end"),
            ("On hold", "on-hold"),
            ("Canceled", "canceled"),
        ],
    },
];
#[derive(Default)]
struct Provider;
fn slug(s: &str) -> ResultOf<&str> {
    safe_path(s)?;
    if s.contains(['?', ':', '/']) {
        return Err(DENIED.into());
    }
    Ok(s)
}
fn api(resource: &str, path: &str) -> ResultOf<Value> {
    let endpoint = if resource.is_empty() {
        "discovery?".into()
    } else {
        format!("reader?resource={resource}&")
    };
    let url = format!("{}/api/{endpoint}path={}", SITE.base(), enc(path));
    serde_json::from_str(&get(&url)?).map_err(|_| INVALID.into())
}
fn work(path: &str) -> ResultOf<&str> {
    let key = path
        .strip_prefix("/manhua/")
        .ok_or(DENIED)?
        .trim_end_matches('/');
    slug(key)
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        let mut out: Vec<_> = FILTERS.iter().map(|f| f.definition()).collect();
        out.push(FilterDef::Text {
            id: "genre".into(),
            label: "Genre IDs, comma separated".into(),
        });
        out
    }
    fn browse(
        &self,
        listing: &str,
        q: &str,
        page: u32,
        fields: &[FilterValue],
    ) -> ResultOf<BookPage> {
        if page == 0 || q.chars().count() == 1 || matches!(q, ".." | ".") {
            return Err(INVALID.into());
        }
        if let Some(path) = q.strip_prefix(SITE.base()) {
            let b = self.details(work(path)?)?;
            return Ok(BookPage {
                books: vec![BookItem {
                    key: b.key,
                    title: b.title,
                    author: b.author,
                    cover_url: b.cover_url,
                }],
                has_next_page: false,
            });
        }
        let mut params = vec![];
        let mut route = if q.is_empty() {
            if page > 1 {
                format!("/series/page/{page}/")
            } else {
                "/series/".to_string()
            }
        } else {
            if page > 1 {
                params.push(format!("page={page}"));
            }
            format!("/search/{}/", enc(q))
        };
        if listing == "search" {
            for f in &FILTERS {
                if let Some(value) = f.selected(fields)?.filter(|s| !s.is_empty()) {
                    params.push(format!("{}={value}", f.id));
                }
            }
            if let Some(v) = fields
                .iter()
                .find(|v| v.id == "genre" && !v.value.trim().is_empty())
            {
                let ids = v
                    .value
                    .split(',')
                    .map(str::trim)
                    .map(slug)
                    .collect::<ResultOf<Vec<_>>>()?;
                params.push(format!("genre={}", enc(&ids.join(","))));
            }
        } else {
            params.push(
                if listing == "latest" {
                    "sort=latest_update"
                } else {
                    "sort=trending-week"
                }
                .into(),
            );
        }
        if !params.is_empty() {
            route.push('?');
            route.push_str(&params.join("&"));
        }
        let data = api("", &route)?;
        let mut books = vec![];
        for row in data["items"].as_array().ok_or(INVALID)? {
            let key = work(row["path"].as_str().ok_or(INVALID)?)?;
            books.push(BookItem {
                key: key.into(),
                title: row["title"].as_str().ok_or(INVALID)?.into(),
                author: None,
                cover_url: row["thumbnail"].as_str().and_then(|v| SITE.image(v).ok()),
            });
        }
        Ok(BookPage {
            books,
            has_next_page: data["hasMore"].as_bool().ok_or(INVALID)?,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let path = format!("manhua/{}/", slug(key)?);
        let d = Node::parse(&get(&format!("{}/{path}", SITE.base()))?)?;
        let mut genres = vec![];
        let mut authors = vec![];
        for (label, row) in d
            .select(".metadata-list dt")?
            .iter()
            .zip(d.select(".metadata-list dt + dd")?)
        {
            let names = row.select("a")?.into_iter().map(|n| n.text());
            match label.text().as_str() {
                "Type" => genres.extend(names),
                "Author" | "Authors" => authors.extend(names),
                _ => {}
            }
        }
        for n in d.select(".genre-chips a, .tags-chips a")? {
            let tag = n.text();
            if !genres.contains(&tag) {
                genres.push(tag);
            }
        }
        Ok(BookDetails {
            key: key.into(),
            title: d.select_first("h1#manga-title")?.ok_or(INVALID)?.text(),
            genres,
            author: (!authors.is_empty()).then(|| authors.join(", ")),
            status: d
                .select_first(".detail-stats .status-badge")?
                .map(|v| v.text()),
            description: d.select_first(".rich-content.synopsis")?.map(|v| v.text()),
            cover_url: d
                .select_first(".detail-cover img")?
                .and_then(|v| links::absolute(&SITE, &path, &v.attr("src")?).ok()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let series = format!("/manhua/{}/", slug(key)?);
        let mut seen = std::collections::BTreeSet::new();
        let mut chapters = vec![];
        for p in 1..=12 {
            let data = api(
                "chapters",
                &format!("{series}?tab=chapters&chapter_page={p}"),
            )?;
            for row in data["items"].as_array().ok_or(INVALID)? {
                let Some(path) = row["path"].as_str() else {
                    continue;
                };
                if !seen.insert(path.to_string()) {
                    continue;
                }
                let id = slug(row["slug"].as_str().ok_or(INVALID)?)?;
                let mut title = row["title"].as_str().ok_or(INVALID)?.to_owned();
                if let Some(extra) = row["extra"].as_str().filter(|s| !s.trim().is_empty()) {
                    title.push_str(&format!(" - {extra}"));
                }
                chapters.push(ChapterItem {
                    key: chapter_key(key, id),
                    title,
                    number: None,
                    date_upload: row["date"].as_str().and_then(time::timestamp),
                });
            }
            if p * 30 >= data["total"].as_u64().ok_or(INVALID)? {
                chapters.reverse();
                return Ok(chapters);
            }
        }
        Err(LIMIT.into())
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let raw = part.split_once("/chapter/").ok_or(DENIED)?.1;
        let id = raw
            .strip_prefix(&format!("/manhua/{key}/"))
            .map(|s| s.trim_end_matches('/'))
            .unwrap_or(raw);
        if !self
            .chapters(key)?
            .iter()
            .any(|v| v.key == chapter_key(key, id))
        {
            return Err(DENIED.into());
        }
        let data = api("content", &format!("/manhua/{key}/{id}/"))?;
        data["images"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|v| SITE.image(v["url"].as_str().ok_or(INVALID)?))
            .collect()
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
