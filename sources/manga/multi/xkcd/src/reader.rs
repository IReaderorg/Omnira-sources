//! Keiyoushi src/all/xkcd 79b9d048914d, Apache-2.0. See NOTICE.
//! Static comic pages only. Preserve accompanying text as image descriptions.
use super::SITE;
use mihon_illustrated::*;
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
    let doc = Node::parse(&get(&english)?)?;
    let mut rows = vec![];
    let mut dates = BTreeMap::new();
    for a in doc.select("#middleContainer > a")? {
        let href = a.attr("href").ok_or(INVALID)?;
        let id = href.trim_matches('/').parse::<u32>().map_err(|_| INVALID)?;
        let stamp = a.attr("title").ok_or(INVALID)?;
        let mut fields = stamp.split('-').filter_map(|s| s.parse::<u32>().ok());
        let date = format!(
            "{:04}-{:02}-{:02}",
            fields.next().ok_or(INVALID)?,
            fields.next().ok_or(INVALID)?,
            fields.next().ok_or(INVALID)?
        );
        if lang == "en" {
            rows.push(Strip {
                id,
                date,
                title: a.text(),
                url: link(base, &english, &href)?,
                cover: None,
            });
        } else {
            dates.insert(id, date);
        }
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
        comic(lang, &url)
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
        comic(self.language(work), &url)
    }
}

fn comic(lang: &str, url: &str) -> ResultOf<Vec<(String, Option<String>)>> {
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
    let image = preferred.map_or_else(|| approved(&src), Ok)?;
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
    Ok(vec![(image, (!alt.is_empty()).then_some(alt))])
}
