//! Keiyoushi src/all/xkcd 79b9d048914d, Apache-2.0. See NOTICE.
//! Static comic pages only. Preserve accompanying text as image descriptions.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    templates::media::Edition,
};
use omnira_source_sdk::{host::html::Node, templates::catalog::Select};
use std::collections::{BTreeMap, HashMap};

#[derive(Default)]
pub struct Provider {
    // A translated strip may have no numeric permalink. Keep this operation's URL.
    listed: std::cell::RefCell<HashMap<String, String>>,
}

const LANGUAGE: Select<'static> = Select {
    id: "language",
    label: "Language",
    options: &[
        ("English", "en"),
        ("Español", "es"),
        ("中文", "zh"),
        ("Français", "fr"),
        ("Русский", "ru"),
    ],
};
const GROUP: Select<'static> = Select {
    id: "group",
    label: "Organization",
    options: &[
        ("Single manga (all comics)", "single"),
        ("By year", "year"),
        ("By year-month", "month"),
    ],
};

fn origin(lang: &str) -> ResultOf<&'static str> {
    let i = LANGUAGE
        .options
        .iter()
        .position(|(_, s)| *s == lang)
        .ok_or(DENIED)?;
    SITE.origins.get(i).copied().ok_or_else(|| DENIED.into())
}

struct Strip {
    id: u32,
    date: String,
    title: String,
    url: String,
    cover: Option<String>,
}

fn link(base: &str, page: &str, raw: &str) -> ResultOf<String> {
    let url = if raw.starts_with("https://") {
        raw.into()
    } else if raw.starts_with("//") {
        format!("https:{raw}")
    } else if raw.starts_with('/') {
        format!("{base}{raw}")
    } else if raw.starts_with('?') {
        format!("{page}{raw}")
    } else {
        let parent = page.rsplit_once('/').ok_or(INVALID)?.0;
        format!("{parent}/{raw}")
    };
    SITE.image(&url)
}

fn archive(lang: &str) -> ResultOf<Vec<Strip>> {
    let base = origin(lang)?;
    let english = format!("{}/archive/", origin("en")?);
    let html = get(&english)?;
    let fields = [("", "href"), ("", "title"), ("", "")];
    let entries = omnira_source_sdk::host::utilities::html_rows(
        &html,
        "#middleContainer > a",
        &fields,
        10_000,
    )?;
    let mut rows = vec![];
    let mut dates = BTreeMap::new();
    for entry in entries {
        let [Some(href), Some(stamp), Some(title)] = entry.as_slice() else {
            continue;
        };
        let Ok(id) = href.trim_matches('/').parse::<u32>() else {
            continue;
        };
        let mut fields = stamp.split('-').map(str::parse::<u32>);
        let (Some(Ok(year)), Some(Ok(month)), Some(Ok(day)), None) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        let date = format!("{year:04}-{month:02}-{day:02}");
        if lang == "en" {
            rows.push(Strip {
                id,
                date,
                title: title.clone(),
                url: link(base, &english, href)?,
                cover: None,
            });
        } else {
            dates.insert(id, date);
        }
    }
    if rows.is_empty() && dates.is_empty() {
        return Err(INVALID.into());
    }
    if lang == "zh" {
        let data: BTreeMap<String, serde_json::Value> =
            serde_json::from_str(&get(&format!("{base}/api/strips.json"))?).map_err(|_| INVALID)?;
        for strip in data.values() {
            let id = strip["id"]
                .as_u64()
                .and_then(|v| u32::try_from(v).ok())
                .ok_or(INVALID)?;
            rows.push(Strip {
                id,
                date: dates.get(&id).cloned().unwrap_or_default(),
                title: strip["title"].as_str().ok_or(INVALID)?.into(),
                url: format!("{base}/{id}"),
                cover: None,
            });
        }
    } else if lang != "en" {
        let (path, selector) = match lang {
            "es" => ("archive", ".archive-entry"),
            "fr" => ("tous-episodes.php", "#content .s > a:not(:last-of-type)"),
            "ru" => ("img", ".main > a"),
            _ => return Err(DENIED.into()),
        };
        let url = format!("{base}/{path}");
        let doc = Node::parse(&get(&url)?)?;
        let by_date: BTreeMap<_, _> = dates.iter().map(|(id, d)| (d.as_str(), *id)).collect();
        for row in doc.select(selector)? {
            let time = if lang == "es" {
                row.select_first("time")?.map(|n| n.text())
            } else {
                None
            };
            let anchor = if lang == "es" {
                row.select_first("a")?.ok_or(INVALID)?
            } else {
                row
            };
            let href = anchor.attr("href").ok_or(INVALID)?;
            let page = link(base, &url, &href)?;
            let local = page
                .strip_prefix(base)
                .filter(|p| p.starts_with('/'))
                .ok_or(DENIED)?;
            let id = match lang {
                "es" if local == "/strips/geografia/" => 1472,
                "es" => {
                    let Some(n) = by_date.get(time.as_deref().unwrap_or("")) else {
                        continue;
                    };
                    *n
                }
                "fr" => local
                    .split_once('=')
                    .ok_or(INVALID)?
                    .1
                    .parse::<u32>()
                    .map_err(|_| INVALID)?,
                _ => local
                    .trim_matches('/')
                    .parse::<u32>()
                    .map_err(|_| INVALID)?,
            };
            let cover = anchor
                .select_first("img")?
                .and_then(|n| n.attr("src"))
                .filter(|src| !src.is_empty())
                .and_then(|src| link(base, &url, &src).ok())
                .filter(|url| url.strip_prefix(base).is_some_and(|p| p.starts_with('/')));
            let title = if lang == "ru" {
                anchor
                    .select_first("img")?
                    .and_then(|n| n.attr("alt"))
                    .ok_or(INVALID)?
            } else {
                anchor.text()
            };
            rows.push(Strip {
                id,
                date: dates.get(&id).cloned().unwrap_or_default(),
                title,
                url: page,
                cover,
            });
        }
    }
    rows.sort_by_key(|row| row.id);
    Ok(rows)
}

fn chapters(key: &str) -> ResultOf<Vec<(ChapterItem, String)>> {
    let (lang, group) = key.split_once('/').ok_or(DENIED)?;
    if group != "single" && !matches!(group.len(), 4 | 7) {
        return Err(DENIED.into());
    }
    let mut items = vec![];
    for strip in archive(lang)? {
        if group != "single" && !strip.date.starts_with(group) {
            continue;
        }
        items.push((
            ChapterItem {
                key: chapter_key(key, &strip.id.to_string()),
                title: format!("{}: {}", strip.id, strip.title),
                number: Some(strip.id as f32),
                date_upload: None,
            },
            strip.url,
        ));
    }
    Ok(items)
}

fn book(lang: &str, group: &str, cover_url: Option<String>) -> BookItem {
    let author = match lang {
        "ru" => "Рэндел Манро",
        "zh" => "兰德尔·门罗",
        _ => "Randall Munroe",
    };
    BookItem {
        key: format!("{lang}/{group}"),
        title: if group == "single" {
            "xkcd".into()
        } else {
            format!("xkcd {group}")
        },
        author: Some(author.into()),
        cover_url,
    }
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![LANGUAGE.definition(), GROUP.definition()]
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        key.split('/').next().unwrap_or(SITE.lang)
    }
    fn browse(&self, _: &str, q: &str, page: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
        let lang = LANGUAGE.selected(f)?.unwrap_or("en");
        let mode = GROUP.selected(f)?.unwrap_or("single");
        let mut groups = BTreeMap::new();
        if mode == "single" {
            groups.insert("single".to_string(), None);
        } else {
            let len = if mode == "year" { 4 } else { 7 };
            for strip in archive(lang)? {
                if let Some(group) = strip.date.get(..len) {
                    let cover = groups.entry(group.to_string()).or_insert(None);
                    if cover.is_none() {
                        *cover = strip.cover;
                    }
                }
            }
        }
        let offset = page
            .checked_sub(1)
            .and_then(|n| n.checked_mul(10))
            .ok_or(INVALID)?;
        let mut books: Vec<_> = groups
            .iter()
            .rev()
            .map(|(group, cover)| book(lang, group, cover.clone()))
            .filter(|b| b.title.contains(&q.to_lowercase()))
            .skip(offset as usize)
            .take(11)
            .collect();
        let has_next_page = books.len() > 10;
        books.truncate(10);
        Ok(BookPage {
            books,
            has_next_page,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (lang, group) = key.split_once('/').ok_or(DENIED)?;
        origin(lang)?;
        let cover = if group == "single" {
            None
        } else {
            if !matches!(group.len(), 4 | 7) {
                return Err(DENIED.into());
            }
            let mut matches = archive(lang)?
                .into_iter()
                .filter(|row| row.date.starts_with(group))
                .peekable();
            matches.peek().ok_or(DENIED)?;
            matches.find_map(|row| row.cover)
        };
        let item = book(lang, group, cover);
        Ok(BookDetails {
            key: key.into(),
            title: item.title,
            author: item.author,
            cover_url: item.cover_url,
            description: Some(SITE.description.into()),
            status: None,
            genres: vec![],
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let mut listed = self.listed.borrow_mut();
        listed.clear();
        Ok(chapters(key)?
            .into_iter()
            .map(|(item, url)| {
                listed.insert(item.key.clone(), url);
                item
            })
            .collect())
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        Ok(self
            .illustrated_pages(key, part)?
            .into_iter()
            .map(|r| r.0)
            .collect())
    }
    fn illustrated_pages(&self, key: &str, part: &str) -> ResultOf<Vec<(String, Option<String>)>> {
        let lang = self.language(key);
        let (_, url) = chapters(key)?
            .into_iter()
            .find(|(c, _)| c.key == part)
            .ok_or(DENIED)?;
        Ok(vec![comic(lang, &url, false)?])
    }
    fn listed_pages(
        &self,
        work: &str,
        chapter: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        let url = self
            .listed
            .borrow_mut()
            .remove(&chapter.key)
            .ok_or(DENIED)?;
        Ok(vec![comic(self.language(work), &url, false)?])
    }
}

fn comic(lang: &str, url: &str, review: bool) -> ResultOf<(String, Option<String>)> {
    let doc = Node::parse(&get(url)?)?;
    let selector = match lang {
        "fr" => "#content .s img[src^='strips/']",
        "ru" => ".main img[src*='/i/']",
        "es" => "#middleContent .strip:last-child",
        "zh" => "#content > img:not([id])",
        _ => "#comic > img:last-child",
    };
    let img = doc.select_first(selector)?.ok_or(UNSUPPORTED)?;
    let src = img.attr("src").ok_or(INVALID)?;
    let srcset = img.attr("srcset").unwrap_or_default();
    let base = origin(lang)?;
    let approved = |raw: &str| {
        let image = link(base, url, raw)?;
        if !image.strip_prefix(base).is_some_and(|p| p.starts_with('/')) {
            return Err(DENIED.to_owned());
        }
        Ok(image)
    };
    let preferred = if matches!(lang, "en" | "es") {
        srcset
            .split_whitespace()
            .next()
            .and_then(|s| approved(s.trim_end_matches(',')).ok())
    } else {
        None
    };
    let image = preferred
        .or_else(|| approved(&src).ok())
        .or_else(|| {
            if !review || lang != "en" {
                return None;
            }
            srcset
                .split_whitespace()
                .next()
                .and_then(|s| comic_asset(s.trim_end_matches(',')))
                .or_else(|| comic_asset(&src))
        })
        .ok_or(DENIED)?;
    let first = if lang == "fr" {
        doc.select_first("#content .s div:not(.buttons)")?
            .map(|n| n.text())
    } else {
        None
    };
    let second = if lang == "ru" {
        doc.select_first(".comics_text")?.map(|n| n.text())
    } else {
        img.attr("title")
    };
    let alt = [first.or_else(|| img.attr("alt")), second]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    if alt.len() > 4096 {
        return Err(LIMIT.into());
    }
    Ok((image, (!alt.is_empty()).then_some(alt)))
}

pub(super) const IMAGES: &str = "https://imgs.xkcd.com";

fn comic_asset(raw: &str) -> Option<String> {
    let path = raw
        .strip_prefix("https://")
        .or_else(|| raw.strip_prefix("//"))?
        .strip_prefix("imgs.xkcd.com/comics/")?;
    let (stem, ext) = path.rsplit_once('.')?;
    if stem.is_empty()
        || stem.len() > 200
        || !matches!(ext, "png" | "jpg" | "jpeg" | "gif" | "webp")
        || !stem
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'(' | b')'))
    {
        return None;
    }
    Some(format!("{IMAGES}/comics/{path}"))
}

fn failure(err: String) -> Failure {
    match err.as_str() {
        DENIED => Failure::Permission,
        INVALID | LIMIT => Failure::InvalidResponse,
        UNSUPPORTED => Failure::Unsupported,
        "source.authentication" => Failure::Authentication,
        "source.verification" => Failure::Verification,
        "source.subscription" => Failure::Subscription,
        "source.removed" => Failure::Removed,
        "source.rate_limited" => Failure::RateLimited,
        "source.unavailable" => Failure::Unavailable,
        _ => Failure::Network,
    }
}

pub(super) fn selected_english(req: &Request, key: &str) -> Result<Page, Failure> {
    let (chapter, url) = chapters(&req.work_key)
        .map_err(failure)?
        .into_iter()
        .find(|(c, _)| c.key == key)
        .ok_or(Failure::Permission)?;
    let (image, alt) = comic("en", &url, true).map_err(failure)?;
    let edition = Edition {
        direction: Some(SITE.direction),
        language: Some("en"),
        ..Edition::manga()
    };
    let mut segments = edition.numbered_images(0, [image])?;
    segments[0].alt = alt;
    let mut part = edition.part(key, &chapter.title, segments);
    part.number = chapter.number.map(|n| n.to_string());
    Ok(edition.work(&req.work_key, SITE.name, vec![part]).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_exact_english_image_paths_are_allowed() {
        assert_eq!(
            comic_asset("//imgs.xkcd.com/comics/one_2x.png").as_deref(),
            Some("https://imgs.xkcd.com/comics/one_2x.png")
        );
        for s in [
            "http://imgs.xkcd.com/comics/a.png",
            "//imgs.xkcd.com/comics/../a.png",
            "//imgs.xkcd.com/comics/abc.svg",
            "//imgs.xkcd.com/comics/a.png?q=11",
            "//imgs.xkcd.com/comics/%2E.png",
            "//imgs.xkcd.com.invalid/comics/a.png",
        ] {
            assert!(comic_asset(s).is_none());
        }
        assert!(!SITE.origins.contains(&IMAGES));
    }
}
