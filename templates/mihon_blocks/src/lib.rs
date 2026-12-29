//! Keiyoushi extensions-source 79b9d048914d src/en/rule34comic and src/all/xasiatalbums.
//! AJAX album blocks and get_image links. Apache-2.0, see guest notices.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use std::{collections::BTreeSet, marker::PhantomData};
pub trait Config: Default {
    fn site() -> &'static Site;
    const PHOTO: bool;
}
#[derive(Default)]
pub struct Albums<C: Config>(PhantomData<C>);
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[
        ("Most Viewed", "album_viewed"),
        ("Newest", "post_date"),
        ("Top Rated", "rating"),
    ],
};
const CATEGORY: Select<'static> = Select {
    id: "category",
    label: "Category",
    options: &[
        ("None", ""),
        ("Amateur", "amateur3"),
        ("China & Taiwan", "china-taiwan"),
        ("Gravure Idols", "gravure-idols"),
        ("JAV & AV Models", "jav"),
        ("JAV Amateur", "jav-amateur"),
        ("South Korea", "korea"),
        ("Southeast Asia", "southeast-asia"),
        ("Western Girls", "western-girls"),
    ],
};
const HOME: &str = "list_albums_most_recent_albums";
const LIST: &str = "list_albums_common_albums_list";
const SEARCH: &str = "list_albums_albums_list_search_result";
fn photo_path(list: &str, q: &str, page: u32, f: &[FilterValue]) -> ResultOf<String> {
    let offset = page
        .checked_sub(1)
        .and_then(|v| v.checked_mul(12))
        .and_then(|v| v.checked_add(1))
        .ok_or(LIMIT)?;
    let mut path = "albums".to_string();
    let mut block = LIST;
    let mut params = if list == "popular" {
        "&sort_by=album_viewed_week".to_owned()
    } else {
        "&sort_by=post_date".to_owned()
    };
    if !q.is_empty() {
        path = "search/search".into();
        block = SEARCH;
        params = format!("&from_albums={offset}&q={}", enc(q));
    } else if let Some(cat) = CATEGORY.selected(f)?.filter(|s| !s.is_empty()) {
        path = format!("albums/categories/{cat}");
        params.clear();
    } else if let Some(tag) = f
        .iter()
        .find(|v| v.id == "tag" && !v.value.trim().is_empty())
    {
        let slug = tag.value.trim().to_lowercase().replace(' ', "-");
        if !slug.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
            return Err(DENIED.into());
        }
        path = format!("albums/tags/{slug}");
        params.clear();
    }
    Ok(format!(
        "/{path}?mode=async&function=get_block&block_id={block}&from={offset}{params}"
    ))
}
fn comic_path(
    list: &str,
    q: &str,
    page: u32,
    f: &[FilterValue],
    link: Option<&str>,
) -> ResultOf<String> {
    let mut sort = match list {
        "popular" => "album_viewed",
        "latest" => "post_date",
        _ => SORT.selected(f)?.unwrap_or("album_viewed"),
    };
    let mut path = "/".to_owned();
    let mut block = HOME;
    let mut from = format!("from={page}");
    if let Some(url) = link {
        safe_path(url)?;
        if url.contains(['?', ':']) {
            return Err(DENIED.into());
        }
        sort = "post_date";
        let parts = url.trim_matches('/').split('/').collect::<Vec<_>>();
        match parts.as_slice() {
            ["comic"] => {}
            ["comic", n] => {
                let start = n.parse::<u32>().map_err(|_| INVALID)?;
                from = format!(
                    "from={}",
                    start
                        .checked_sub(1)
                        .and_then(|v| v.checked_add(page))
                        .ok_or(LIMIT)?
                );
            }
            ["search", term] => {
                path = "/search/".into();
                block = SEARCH;
                from = format!("q={term}&from_albums={page}");
            }
            ["models" | "categories" | "tags", _] => {
                path = format!("/{}/", url.trim_matches('/'));
                block = LIST;
            }
            _ => return Err(DENIED.into()),
        }
    } else if !q.is_empty() {
        path = "/search/".into();
        block = SEARCH;
        from = format!("q={}&from_albums={page}", enc(q));
    }
    Ok(format!(
        "{path}?mode=async&function=get_block&block_id={block}&sort_by={sort}&{from}"
    ))
}
fn allowed<C: Config>(key: &str) -> ResultOf<()> {
    safe_path(key)?;
    if key.contains(['?', ':']) || key.contains("/chapter/") {
        return Err(DENIED.into());
    }
    if C::PHOTO {
        if !key.starts_with("albums/")
            || key.starts_with("albums/tags/")
            || key.starts_with("albums/categories/")
        {
            return Err(DENIED.into());
        }
    } else if !key.starts_with("comic/") || key.trim_end_matches('/').split('/').count() != 3 {
        return Err(DENIED.into());
    }
    Ok(())
}
fn doc<C: Config>(key: &str) -> ResultOf<(Node, Option<i64>)> {
    allowed::<C>(key)?;
    let site = C::site();
    if C::PHOTO {
        return Ok((Node::parse(&ajax(site, &format!("/{key}"))?)?, None));
    }
    let res = response(&site.image(&format!("/{key}"))?)?;
    Ok((Node::parse(&res.body)?, time::origin_date(&res).ok()))
}
fn meta(d: &Node, label: &str) -> ResultOf<Option<Node>> {
    for row in d.select(".album-meta-row")? {
        if row
            .select_first(".album-meta-row__label")?
            .is_some_and(|n| n.text().trim_end_matches(':') == label)
        {
            return row.select_first(".album-meta-row__values");
        }
    }
    Ok(None)
}
fn relative(now: i64, s: &str) -> Option<i64> {
    let mut chunks = s.split_whitespace();
    let count = chunks.next()?.parse::<u32>().ok()?;
    let unit = match chunks.next()?.trim_end_matches('s') {
        "second" => 1,
        "minute" => 60,
        "hour" => 3600,
        "day" => 86400,
        "week" => 604800,
        "month" => 2592000,
        "year" => 31536000,
        _ => return None,
    };
    if chunks.next() != Some("ago") {
        return None;
    }
    now.checked_sub(i64::from(count).checked_mul(unit * 1000i64)?)
}
impl<C: Config> Reader for Albums<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }
    fn filters(&self) -> Vec<FilterDef> {
        if C::PHOTO {
            vec![
                CATEGORY.definition(),
                FilterDef::Text {
                    id: "tag".into(),
                    label: "Album tag slug".into(),
                },
            ]
        } else {
            vec![SORT.definition()]
        }
    }
    fn browse(&self, list: &str, q: &str, page: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
        let site = C::site();
        let q = q.trim();
        let path = if C::PHOTO {
            photo_path(list, q, page, f)?
        } else {
            let link = q
                .strip_prefix("https://rule34comic.party/")
                .or_else(|| q.strip_prefix("https://www.rule34comic.party/"));
            if let Some(key) = link.filter(|s| allowed::<C>(s).is_ok()) {
                let b = self.details(&format!("{}/", key.trim_end_matches('/')))?;
                return Ok(BookPage {
                    books: vec![BookItem {
                        key: b.key,
                        title: b.title,
                        cover_url: b.cover_url,
                        author: b.author,
                    }],
                    has_next_page: false,
                });
            }
            comic_path(list, q, page, f, link)?
        };
        let d = Node::parse(&ajax(site, &path)?)?;
        let sel = if C::PHOTO {
            ".list-albums .item a[href]"
        } else {
            "div.item.thumb:not(.adv-card) > a.th"
        };
        let mut seen = BTreeSet::new();
        let mut books = vec![];
        for link in d.select(sel)? {
            let Some(raw) = link.attr("href") else {
                continue;
            };
            let Ok(key) = links::path(site, &path, &raw) else {
                continue;
            };
            if allowed::<C>(&key).is_err() || !seen.insert(key.clone()) {
                continue;
            }
            let img = link.select_first("img")?;
            let title = if C::PHOTO {
                link.attr("title")
                    .filter(|v| !v.is_empty())
                    .or_else(|| img.as_ref()?.attr("alt"))
                    .ok_or(INVALID)?
            } else {
                link.select_first(".thumb_title")?.ok_or(INVALID)?.text()
            };
            let cover_url = img
                .and_then(|n| {
                    n.attr("data-original")
                        .filter(|v| !v.is_empty())
                        .or_else(|| n.attr("src"))
                })
                .and_then(|v| links::absolute(site, &path, &v).ok());
            books.push(BookItem {
                key,
                title,
                cover_url,
                author: None,
            });
        }
        let has_next_page = if C::PHOTO {
            books.len() >= 12
                || d.select(".pagination a[href], .pages a[href], .pager a[href]")?
                    .iter()
                    .any(|a| a.text().to_lowercase().contains("next"))
        } else {
            d.select_first(".pagination .item.next")?.is_some()
        };
        Ok(BookPage {
            books,
            has_next_page,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (d, _) = doc::<C>(key)?;
        let title = d
            .select_first(if C::PHOTO {
                ".entry-title"
            } else {
                "h1.album-hero__title"
            })?
            .ok_or(INVALID)?
            .text();
        let mut genres = vec![];
        let mut author = None;
        let (description, cover) = if C::PHOTO {
            genres.extend(
                d.select(".info-content a[href*='/albums/']")?
                    .iter()
                    .map(|n| n.text()),
            );
            (
                d.select_first("meta[property='og:description']")?
                    .and_then(|n| n.attr("content")),
                d.select_first("meta[property='og:image']")?
                    .and_then(|n| n.attr("content")),
            )
        } else {
            if let Some(row) = meta(&d, "Artists")? {
                let names = row
                    .select("a:not([href$='/unknown-artist/'])")?
                    .iter()
                    .map(|n| n.text())
                    .collect::<Vec<_>>();
                if !names.is_empty() {
                    author = Some(names.join(", "));
                }
            }
            if let Some(row) = meta(&d, "Tags")? {
                genres.extend(row.select("a.tag_item")?.iter().map(|n| n.text()));
            }
            (
                meta(&d, "Pages")?.map(|n| format!("{} pages", n.text())),
                d.select_first("img.thumb:not(.lazy-load)")?
                    .and_then(|n| n.attr("src")),
            )
        };
        Ok(BookDetails {
            key: key.into(),
            title,
            author,
            genres,
            description,
            status: Some("Completed".into()),
            cover_url: cover.and_then(|v| links::absolute(C::site(), key, &v).ok()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let (d, now) = doc::<C>(key)?;
        let date_upload = if let (Some(t), Some(row)) = (now, meta(&d, "Uploaded")?) {
            row.select_first(".meta_plain")?
                .and_then(|n| relative(t, &n.text()))
        } else {
            None
        };
        Ok(vec![ChapterItem {
            key: chapter_key(key, "1"),
            title: if C::PHOTO {
                "Photobook".into()
            } else {
                "Chapter".into()
            },
            number: None,
            date_upload,
        }])
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if part != chapter_key(key, "1") {
            return Err(DENIED.into());
        }
        let (d, _) = doc::<C>(key)?;
        let mut seen = BTreeSet::new();
        let mut out = vec![];
        for a in d.select(if C::PHOTO {
            "a[href*='/get_image/']"
        } else {
            "a.item[href*='/get_image/']"
        })? {
            let image = links::absolute(C::site(), key, &a.attr("href").ok_or(INVALID)?)?;
            if !C::PHOTO || seen.insert(image.clone()) {
                out.push(image);
            }
        }
        Ok(out)
    }
}
