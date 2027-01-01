//! Aethon series and free episode reader. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use serde_json::Value;
use std::collections::BTreeMap;

static SITE: Site = Site {
    id: "org.omnira.en.aethonwebcomics",
    name: "Aethon Webcomics",
    lang: "en",
    kind: "manga",
    direction: "vertical",
    origins: &[
        "https://aethonwebcomics.com",
        "https://b4600180.assetcdn.net",
    ],
    nsfw: false,
    latest: true,
    description: "Aethon series and publicly accessible episodes.",
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[
        ("Oldest", "date&order=asc"),
        ("Newest", "date&order=desc"),
        ("Title", "title&order=asc"),
    ],
};
const FIELDS: &str = concat!(
    "slug,title,_links,_embedded,meta.webcomic_status,meta.webcomic_series_card_image_id,",
    "meta.webcomic_series_description,meta.webcomic_logline,meta.webcomic_age_rating,",
    "meta.webcomic_update_cadence,meta.webcomic_update_day"
);

#[derive(Default)]
struct Provider;

fn slug(id: &str) -> ResultOf<&str> {
    safe_path(id)?;
    if id.contains(['/', ':', '?']) {
        return Err(DENIED.into());
    }
    Ok(id)
}
fn api(route: &str) -> ResultOf<(Vec<Value>, u32)> {
    let res = response(&format!("{}/wp-json/wp/v2/{route}", SITE.base()))?;
    let total = res
        .headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("X-WP-TotalPages"))
        .and_then(|v| v.1.parse().ok())
        .unwrap_or(0);
    let records = serde_json::from_str(&res.body).map_err(|_| INVALID)?;
    Ok((records, total))
}
fn series(args: &str, page: u32) -> ResultOf<(Vec<Value>, BTreeMap<u64, String>, bool)> {
    let route = format!(
        "webcomic_series?per_page=24&_embed=wp%3Aterm&_fields={}&{args}&page={page}",
        enc(FIELDS)
    );
    let (rows, total) = api(&route)?;
    let mut covers = BTreeMap::new();
    let ids = rows
        .iter()
        .filter_map(|s| s["meta"]["webcomic_series_card_image_id"].as_u64())
        .map(|v| v.to_string())
        .collect::<Vec<_>>();
    if !ids.is_empty() {
        let params = format!(
            "media?include={}&per_page=100&_fields=id%2Csource_url",
            enc(&ids.join(","))
        );
        for media in api(&params)?.0 {
            if let Some(url) = media["source_url"]
                .as_str()
                .and_then(|v| SITE.image(v).ok())
                .filter(|url| {
                    url.strip_prefix(SITE.base())
                        .is_some_and(|path| path.starts_with('/'))
                })
            {
                covers.insert(media["id"].as_u64().ok_or(INVALID)?, url);
            }
        }
    }
    Ok((rows, covers, page < total))
}
fn terms(row: &Value, kind: &str) -> Vec<String> {
    row["_embedded"]["wp:term"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_array)
        .flatten()
        .filter(|v| v["taxonomy"] == kind)
        .filter_map(|v| v["name"].as_str().map(String::from))
        .collect()
}
fn item(row: &Value, covers: &BTreeMap<u64, String>) -> ResultOf<BookItem> {
    let key = slug(row["slug"].as_str().ok_or(INVALID)?)?.into();
    let title = Node::parse(row["title"]["rendered"].as_str().ok_or(INVALID)?)?.text();
    let authors = terms(row, "webcomic_writer");
    let cover_url = row["meta"]["webcomic_series_card_image_id"]
        .as_u64()
        .and_then(|id| covers.get(&id).cloned());
    Ok(BookItem {
        key,
        title,
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        cover_url,
    })
}
fn free(key: &str) -> ResultOf<Vec<(ChapterItem, u64)>> {
    let path = format!("webcomics/{}/", slug(key)?);
    let doc = Node::parse(&get(&format!("{}/{path}", SITE.base()))?)?;
    let mut chapters = vec![];
    for card in doc
        .select("[data-webcomic-episode-page] .modfarm-webcomic-episode-card")?
        .iter()
        .rev()
    {
        if card
            .select(".modfarm-webcomic-episode-card-meta")?
            .iter()
            .any(|n| n.text().contains("Premium"))
        {
            continue;
        }
        let href = card
            .select_first("a")?
            .and_then(|a| a.attr("href"))
            .ok_or(INVALID)?;
        let link = links::path(&SITE, &path, &href)?;
        let episode = slug(
            link.strip_prefix("comic-episode/")
                .ok_or(INVALID)?
                .trim_end_matches('/'),
        )?;
        let id = card
            .attr("id")
            .and_then(|v| v.strip_prefix("webcomic-episode-")?.parse::<u64>().ok())
            .ok_or(INVALID)?;
        let title = card
            .select_first(".modfarm-webcomic-episode-card-title")?
            .ok_or(INVALID)?
            .text();
        let number = card
            .select_first(".modfarm-webcomic-episode-number")?
            .and_then(|n| n.text().trim_start_matches('#').parse::<f32>().ok())
            .filter(|n| n.is_finite());
        chapters.push((
            ChapterItem {
                key: chapter_key(key, episode),
                title,
                number,
                date_upload: None,
            },
            id,
        ));
    }
    Ok(chapters)
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![
            SORT.definition(),
            FilterDef::Text {
                id: "genre".into(),
                label: "Genre".into(),
            },
        ]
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
        let args = if listing == "latest" {
            let mut ids = vec![];
            let feed = api("webcomic_episode?per_page=100&_fields=meta.webcomic_series_id")?.0;
            for e in feed {
                let id = e["meta"]["webcomic_series_id"]
                    .as_u64()
                    .ok_or(INVALID)?
                    .to_string();
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
            if ids.is_empty() {
                return Ok(BookPage {
                    books: vec![],
                    has_next_page: false,
                });
            }
            format!("include={}&orderby=include&order=asc", enc(&ids.join(",")))
        } else {
            let order = if listing == "popular" {
                "date&order=asc"
            } else {
                SORT.selected(fields)?.unwrap_or("date&order=asc")
            };
            let mut args = format!("orderby={order}");
            if !q.is_empty() {
                args.push_str(&format!("&search={}", enc(q)));
            }
            if let Some(genre) = fields
                .iter()
                .find(|v| listing == "search" && v.id == "genre" && !v.value.trim().is_empty())
            {
                let genres = api("webcomic_genre?per_page=100&_fields=id%2Cname")?.0;
                let id = genres
                    .iter()
                    .find(|r| {
                        r["name"]
                            .as_str()
                            .is_some_and(|s| s.eq_ignore_ascii_case(genre.value.trim()))
                    })
                    .and_then(|v| v["id"].as_u64())
                    .ok_or(INVALID)?;
                args.push_str(&format!("&webcomic_genre={id}"));
            }
            args
        };
        let (rows, covers, has_next_page) = series(&args, page)?;
        let books = rows
            .iter()
            .map(|row| item(row, &covers))
            .collect::<ResultOf<_>>()?;
        Ok(BookPage {
            books,
            has_next_page,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (rows, covers, _) = series(&format!("slug={}", enc(slug(key)?)), 1)?;
        let row = rows.iter().find(|r| r["slug"] == key).ok_or(DENIED)?;
        let book = item(row, &covers)?;
        let meta = &row["meta"];
        let mut desc = vec![];
        for k in [
            "webcomic_age_rating",
            "webcomic_update_cadence",
            "webcomic_update_day",
            "webcomic_logline",
            "webcomic_series_description",
        ] {
            if let Some(s) = meta[k].as_str().filter(|s| !s.trim().is_empty()) {
                desc.push(Node::parse(s)?.text());
            }
        }
        let artists = terms(row, "webcomic_artist");
        if !artists.is_empty() {
            desc.push(format!("Art by {}", artists.join(", ")));
        }
        Ok(BookDetails {
            key: book.key,
            title: book.title,
            author: book.author,
            cover_url: book.cover_url,
            genres: terms(row, "webcomic_genre"),
            description: (!desc.is_empty()).then(|| desc.join("\n\n")),
            status: meta["webcomic_status"].as_str().map(String::from),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let mut rows = free(key)?;
        if rows.len() > 800 {
            return Err(LIMIT.into());
        }
        for group in rows.chunks_mut(100) {
            let ids = group
                .iter()
                .map(|v| v.1.to_string())
                .collect::<Vec<_>>()
                .join(",");
            let route = format!(
                "webcomic_episode?include={}&per_page=100&_fields=id%2Cdate_gmt",
                enc(&ids)
            );
            for row in api(&route)?.0 {
                if let Some((chapter, _)) = group.iter_mut().find(|v| row["id"] == v.1) {
                    chapter.date_upload = row["date_gmt"]
                        .as_str()
                        .and_then(|s| time::timestamp(&format!("{s}Z")));
                }
            }
        }
        Ok(rows.into_iter().map(|v| v.0).collect())
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !free(key)?.iter().any(|v| v.0.key == part) {
            return Err(DENIED.into());
        }
        let episode = part.rsplit('/').next().ok_or(DENIED)?;
        let path = format!("comic-episode/{episode}/");
        let doc = Node::parse(&get(&format!("{}/{path}", SITE.base()))?)?;
        if doc.select_first(".mf-member-lock")?.is_some() {
            return Err(DENIED.into());
        }
        doc.select("[data-webcomic-reader] img[data-panel-img]")?
            .iter()
            .map(|n| links::absolute(&SITE, &path, &n.attr("src").ok_or(INVALID)?))
            .collect()
    }
}
type Extension = Guest<Provider, 4>;
omnira_source_sdk::export_extended_source!(Extension);
