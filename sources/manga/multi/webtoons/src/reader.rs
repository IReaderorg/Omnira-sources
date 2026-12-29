//! Keiyoushi src/all/webtoons 79b9d048914d, Apache-2.0, see NOTICE.
//! No cookies, motion assets, audio, app-only viewer or inferred CDN access.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};

#[derive(Default)]
pub struct Provider;

const LANG: Select<'static> = Select {
    id: "lang",
    label: "Language",
    options: &[
        ("English", "en"),
        ("Bahasa Indonesia", "id"),
        ("ไทย", "th"),
        ("Español", "es"),
        ("Français", "fr"),
        ("繁體中文", "zh-hant"),
        ("Deutsch", "de"),
    ],
};
const KIND: Select<'static> = Select {
    id: "kind",
    label: "Type",
    options: &[
        ("All", ""),
        ("Originals", "originals"),
        ("Canvas", "canvas"),
    ],
};
const DAY: Select<'static> = Select {
    id: "day",
    label: "Update day (Originals)",
    options: &[
        ("Any", ""),
        ("Monday", "monday"),
        ("Tuesday", "tuesday"),
        ("Wednesday", "wednesday"),
        ("Thursday", "thursday"),
        ("Friday", "friday"),
        ("Saturday", "saturday"),
        ("Sunday", "sunday"),
        ("Completed", "complete"),
    ],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[
        ("Popularity", "MANA"),
        ("Likes", "LIKEIT"),
        ("Date updated", "UPDATE"),
    ],
};

fn parameter(query: &str, name: &str) -> ResultOf<u64> {
    let mut matches = query
        .split('&')
        .filter_map(|v| v.split_once('='))
        .filter(|v| v.0 == name);
    let n = matches
        .next()
        .and_then(|(_, v)| v.parse::<u64>().ok())
        .ok_or(INVALID)?;
    if n == 0 || matches.next().is_some() {
        return Err(INVALID.into());
    }
    Ok(n)
}

struct Series<'a> {
    lang: &'a str,
    section: &'a str,
    route: &'a str,
    id: u64,
}

fn series(key: &str) -> ResultOf<Series<'_>> {
    safe_path(key)?;
    if key.len() > 220 || key.contains(['?', ':']) {
        return Err(DENIED.into());
    }
    let (route, id) = key.rsplit_once('/').ok_or(DENIED)?;
    let mut parts = route.split('/');
    let lang = parts.next().ok_or(DENIED)?;
    let section = parts.next().ok_or(DENIED)?;
    if !LANG.options.iter().any(|(_, code)| *code == lang)
        || section.is_empty()
        || parts.next().is_none_or(str::is_empty)
        || parts.next() != Some("list")
        || parts.next().is_some()
    {
        return Err(DENIED.into());
    }
    let id = id.parse::<u64>().map_err(|_| DENIED)?;
    if id == 0 {
        return Err(DENIED.into());
    }
    Ok(Series {
        lang,
        section,
        route,
        id,
    })
}

fn detail(key: &str) -> ResultOf<Node> {
    let s = series(key)?;
    let raw = get(&format!("{}/{}?title_no={}", SITE.base(), s.route, s.id))?;
    let page = Node::parse(&raw)?;
    if page.select_first("h1.subj, h3.subj")?.is_none() {
        return Err(DENIED.into());
    }
    for script in page.select("script")? {
        let state = script.outer_html();
        if !state.contains("episodeListParam") {
            continue;
        }
        let flags: String = state.chars().filter(|c| !c.is_whitespace()).collect();
        if flags.contains("isMatureTitle:true") || flags.contains("\"MATURE\"") {
            return Err(DENIED.into());
        }
    }
    Ok(page)
}

fn episodes(key: &str) -> ResultOf<Vec<(ChapterItem, String)>> {
    let s = series(key)?;
    detail(key)?;
    let canvas = s.section == "canvas";
    let kind = if canvas { "canvas" } else { "webtoon" };
    let mut url = format!(
        "{}/api/v1/{kind}/{}/episodes?pageSize=99999",
        SITE.origins[1], s.id
    );
    if canvas {
        url.push_str(&format!("&readingLanguageCode={}", s.lang));
    }
    let body = get(&url)?;
    let data: serde_json::Value = serde_json::from_str(&body).map_err(|_| INVALID)?;
    let mut result = vec![];
    let mut seen = std::collections::HashSet::new();
    for row in data["result"]["episodeList"].as_array().ok_or(INVALID)? {
        let Some(link) = row["viewerLink"].as_str().filter(|v| !v.is_empty()) else {
            continue;
        };
        let viewer = links::absolute(&SITE, s.route, link)?;
        let path = SITE.origins[..2]
            .iter()
            .find_map(|o| viewer.strip_prefix(*o)?.strip_prefix('/'))
            .ok_or(DENIED)?;
        let (route, query) = path.split_once('?').ok_or(DENIED)?;
        if !route.starts_with(&format!("{}/", s.lang))
            || !route.ends_with("/viewer")
            || parameter(query, "title_no")? != s.id
        {
            return Err(DENIED.into());
        }
        let episode = parameter(query, "episode_no")?;
        if !seen.insert(episode) {
            return Err(INVALID.into());
        }
        let title = row["episodeTitle"].as_str().ok_or(INVALID)?;
        result.push((
            ChapterItem {
                key: chapter_key(key, &episode.to_string()),
                title: title.into(),
                number: Some((result.len() + 1) as f32),
                date_upload: row["exposureDateMillis"].as_i64(),
            },
            viewer,
        ));
    }
    Ok(result)
}

fn genre(lang: &str, canvas: bool, label: &str) -> ResultOf<String> {
    let (path, selector) = if canvas {
        (
            "canvas/list?genreTab=ALL",
            "a[href*='genreTab=']:not(.pg_page):not(.pg_next):not(.pg_prev)",
        )
    } else {
        ("genres", "a[data-genre][href*='/genres/']")
    };
    let index = format!("{lang}/{path}");
    let doc = Node::parse(&get(&format!("{}/{index}", SITE.base()))?)?;
    for a in doc.select(selector)? {
        if !a.text().trim().eq_ignore_ascii_case(label) {
            continue;
        }
        let url = links::absolute(&SITE, &index, &a.attr("href").ok_or(INVALID)?)?;
        let route = url
            .strip_prefix(&format!("{}/{lang}/", SITE.base()))
            .ok_or(DENIED)?;
        if (canvas && route.starts_with("canvas/list?genreTab="))
            || (!canvas && route.starts_with("genres/"))
        {
            return Ok(route.into());
        }
    }
    Err(INVALID.into())
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        match key.split('/').next() {
            Some("zh-hant") => "zh-Hant",
            Some(s) => s,
            None => SITE.lang,
        }
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![
            LANG.definition(),
            KIND.definition(),
            DAY.definition(),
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
        filters: &[FilterValue],
    ) -> ResultOf<BookPage> {
        if page == 0 {
            return Err(INVALID.into());
        }
        let lang = LANG.selected(filters)?.unwrap_or("en");
        let kind = KIND.selected(filters)?.unwrap_or("");
        let day = DAY.selected(filters)?.unwrap_or("");
        let label = filters
            .iter()
            .find(|f| f.id == "genre")
            .map(|f| f.value.trim())
            .unwrap_or("");
        let ranking = listing == "popular"
            || (q.is_empty() && kind.is_empty() && day.is_empty() && label.is_empty());
        let mut path = if ranking {
            let Some(tab) = ["trending", "popular", "originals", "canvas"]
                .get((page - 1) as usize)
                .copied()
            else {
                return Ok(BookPage {
                    books: vec![],
                    has_next_page: false,
                });
            };
            format!("ranking/{tab}")
        } else if !q.is_empty() {
            let mut path = "search".to_string();
            if !kind.is_empty() {
                path.push('/');
                path.push_str(kind);
            }
            path.push_str(&format!("?keyword={}", enc(q)));
            path
        } else {
            let mut path = if !day.is_empty() {
                format!("originals/{day}")
            } else if !label.is_empty() {
                genre(lang, kind == "canvas", label)?
            } else if kind == "canvas" {
                "canvas/list?genreTab=ALL".into()
            } else {
                "ranking/originals".into()
            };
            if let Some(sort) = SORT.selected(filters)? {
                path.push(if path.contains('?') { '&' } else { '?' });
                path.push_str(&format!("sortOrder={sort}"));
            }
            path
        };
        if !ranking && page > 1 && (q.is_empty() || !kind.is_empty()) {
            path.push(if path.contains('?') { '&' } else { '?' });
            path.push_str(&format!("page={page}"));
        }
        let path = format!("{lang}/{path}");
        let doc = Node::parse(&get(&format!("{}/{path}", SITE.base()))?)?;
        let mut books = vec![];
        for a in doc.select(".webtoon_list li a, .challenge_lst li a")? {
            let Some(title) = a.select_first(".title, .subj")? else {
                continue;
            };
            let url = links::absolute(&SITE, &path, &a.attr("href").ok_or(INVALID)?)?;
            let route = url
                .strip_prefix(SITE.base())
                .and_then(|u| u.strip_prefix('/'))
                .ok_or(DENIED)?;
            let (list, params) = route.split_once('?').ok_or(INVALID)?;
            let key = format!("{list}/{}", parameter(params, "title_no")?);
            if series(&key)?.lang != lang {
                continue;
            }
            let cover_url = a
                .select_first("img")?
                .and_then(|i| links::absolute(&SITE, &path, &i.attr("src")?).ok());
            books.push(BookItem {
                key,
                title: title.text(),
                author: None,
                cover_url,
            });
        }
        let has_next_page = if ranking {
            page < 4
        } else if q.is_empty() {
            doc.select_first(".paginate a[aria-current='true'] + a")?
                .is_some()
        } else {
            !kind.is_empty()
                && doc
                    .select_first("a.pagination[aria-current='true'] + a")?
                    .is_some()
        };
        Ok(BookPage {
            books,
            has_next_page,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let doc = detail(key)?;
        let title = doc.select_first("h1.subj, h3.subj")?.ok_or(INVALID)?.text();
        let mut authors = doc.select(".ly_creator_in > p.by + *")?;
        if authors.is_empty() {
            authors = doc.select(".detail_header .info .author_area .author")?;
        }
        let status = if doc.select_first("#_asideDetail .txt_ico_up")?.is_some() {
            Some("Ongoing".into())
        } else if doc
            .select_first("#_asideDetail .txt_ico_completed")?
            .is_some()
        {
            Some("Completed".into())
        } else {
            None
        };
        Ok(BookDetails {
            key: key.into(),
            title,
            status,
            author: (!authors.is_empty()).then(|| {
                authors
                    .iter()
                    .map(Node::text)
                    .collect::<Vec<_>>()
                    .join(", ")
            }),
            genres: doc
                .select(".detail_header .info .genre")?
                .iter()
                .map(Node::text)
                .collect(),
            description: doc
                .select_first("#_asideDetail p.summary")?
                .map(|n| n.text()),
            cover_url: doc
                .select_first(".detail_header .thmb img")?
                .and_then(|n| SITE.image(&n.attr("src")?).ok()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        Ok(episodes(key)?.into_iter().map(|(c, _)| c).collect())
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let (_, url) = episodes(key)?
            .into_iter()
            .find(|(c, _)| c.key == part)
            .ok_or(DENIED)?;
        let doc = Node::parse(&get(&url)?)?;
        let images = doc.select("div#_imageList > img")?;
        if images.is_empty() {
            return Err(DENIED.into());
        }
        images
            .iter()
            .map(|n| SITE.image(&n.attr("data-url").ok_or(INVALID)?))
            .collect()
    }
}
