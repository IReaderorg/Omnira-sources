//! Keiyoushi src/all/mangaplustv, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;

#[derive(Default)]
pub struct Provider;

use omnira_source_sdk::{simple::encode_query_component as enc, templates::catalog::Select};

const LANG: Select<'static> = Select {
    id: "lang",
    label: "Language",
    options: &[
        ("English", "en"),
        ("日本語", "ja"),
        ("Tiếng Việt", "vi"),
        ("ไทย", "th"),
        ("Bahasa Indonesia", "id"),
    ],
};
const ADVANCED: &[Select<'static>] = &[
    Select {
        id: "sort",
        label: "Sort",
        options: &[
            ("Updated ↓", "2"),
            ("Updated ↑", "3"),
            ("Added ↓", "0"),
            ("Added ↑", "1"),
            ("Views ↓", "4"),
            ("Views ↑", "5"),
        ],
    },
    Select {
        id: "country",
        label: "Country",
        options: &[("Any", "0"), ("China", "1"), ("Japan", "4"), ("Korea", "3")],
    },
    Select {
        id: "status",
        label: "Status",
        options: &[("Any", "0"), ("Ongoing", "1"), ("Completed", "2")],
    },
    Select {
        id: "minchapter",
        label: "Minimum chapters",
        options: &[
            ("Any", "0"),
            ("50", "50"),
            ("100", "100"),
            ("200", "200"),
            ("300", "300"),
            ("400", "400"),
            ("500", "500"),
        ],
    },
];

fn suffix(lang: &str) -> ResultOf<&str> {
    match lang {
        "en" | "th" => Ok(lang),
        "ja" => Ok("jp"),
        "vi" => Ok("vn"),
        "id" => Ok("ind"),
        _ => Err(DENIED.into()),
    }
}
fn identity(key: &str) -> ResultOf<(&str, &str)> {
    let (lang, slug) = key.split_once('/').ok_or(DENIED)?;
    suffix(lang)?;
    safe_path(slug)?;
    if slug.contains(['/', ':', '?'])
        || !slug
            .rsplit_once('-')
            .is_some_and(|(name, id)| !name.is_empty() && id.parse::<u64>().is_ok())
    {
        return Err(DENIED.into());
    }
    Ok((lang, slug))
}
fn load(path: &str, lang: &str) -> ResultOf<Node> {
    if !SITE.nsfw {
        return Err(DENIED.into());
    }
    Node::parse(&localized(&format!("{}/{path}", SITE.base()), lang)?)
}
fn work(key: &str) -> ResultOf<Node> {
    let (lang, slug) = identity(key)?;
    load(&format!("manga/{slug}-{}", suffix(lang)?), lang)
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        identity(key).map(|v| v.0).unwrap_or("multi")
    }
    fn filters(&self) -> Vec<FilterDef> {
        let mut defs = vec![LANG.definition()];
        defs.extend(ADVANCED.iter().map(|s| s.definition()));
        for (id, label) in [
            ("category", "Include genre IDs"),
            ("notcategory", "Exclude genre IDs"),
        ] {
            defs.push(FilterDef::Text {
                id: id.into(),
                label: label.into(),
            });
        }
        defs
    }
    fn browse(
        &self,
        listing: &str,
        q: &str,
        page: u32,
        fields: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let lang = LANG.selected(fields)?.unwrap_or("en");
        let mut args = vec![];
        let list = match listing {
            "popular" => "top-monthly",
            "latest" => "latest-updates",
            "search" if !q.is_empty() => {
                args.push(format!("q={}", enc(q)));
                "search"
            }
            "search" => {
                for field in ADVANCED {
                    args.push(format!(
                        "{}={}",
                        field.id,
                        field.selected(fields)?.unwrap_or(field.options[0].1)
                    ));
                }
                for id in ["category", "notcategory"] {
                    if let Some(f) = fields.iter().find(|v| v.id == id && !v.value.is_empty()) {
                        if f.value.len() > 200
                            || !f.value.split(',').all(|s| s.parse::<u32>().is_ok())
                        {
                            return Err(INVALID.into());
                        }
                        args.push(format!("{id}={}", enc(&f.value)));
                    }
                }
                "advanced-search"
            }
            _ => return Err(UNSUPPORTED.into()),
        };
        let mut route = match page {
            0 => return Err(INVALID.into()),
            1 => format!("{list}.html"),
            _ => format!("{list}/page-{page}.html"),
        };
        if !args.is_empty() {
            route.push('?');
            route.push_str(&args.join("&"));
        }
        let doc = load(&route, lang)?;
        let mut books = vec![];
        for item in doc.select(".story-item")? {
            let Some(a) = item.select_first(&format!(".sl-langs a[hreflang='{lang}']"))? else {
                continue;
            };
            let path = links::path(&SITE, &route, &a.attr("href").ok_or(INVALID)?)?;
            let slug = path
                .trim_end_matches(".html")
                .strip_prefix("manga/")
                .and_then(|v| v.rsplit_once('-'))
                .ok_or(INVALID)?;
            if slug.1 != suffix(lang)? {
                continue;
            }
            let key = format!("{lang}/{}", slug.0);
            identity(&key)?;
            let title = a.attr("title").ok_or(INVALID)?;
            let title = title
                .split_once(" — ")
                .map_or(title.as_str(), |v| v.1)
                .trim()
                .to_string();
            let cover_url = item
                .select_first("img")?
                .and_then(|n| links::absolute(&SITE, &route, &n.attr("src")?).ok());
            books.push(BookItem {
                key,
                title,
                cover_url,
                author: None,
            });
        }
        Ok(BookPage {
            books,
            has_next_page: doc.select_first("a[rel=next]")?.is_some(),
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let doc = work(key)?;
        let status = match doc.select_first(".sd-status")?.map(|n| n.text()).as_deref() {
            Some("OnGoing") => Some("Ongoing".into()),
            Some("Finished") => Some("Completed".into()),
            _ => None,
        };
        Ok(BookDetails {
            key: key.into(),
            title: doc.select_first("h1")?.ok_or(INVALID)?.text(),
            author: None,
            status,
            genres: doc
                .select(".sd-genres .sd-chip")?
                .iter()
                .map(|n| n.text())
                .filter(|s| s != "Shueisha TV")
                .collect(),
            cover_url: doc
                .select_first(".sd-cover img")?
                .and_then(|n| SITE.image(&n.attr("src")?).ok()),
            description: doc.select_first(".story-detail-info")?.map(|n| n.text()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        work(key)?
            .select(".works-chapter-item")?
            .iter()
            .rev()
            .map(|n| {
                let id = n.attr("data-n").ok_or(INVALID)?;
                if !id.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
                    return Err(INVALID.into());
                }
                let number = id
                    .parse::<f32>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .ok_or(INVALID)?;
                Ok(ChapterItem {
                    key: chapter_key(key, &id),
                    title: n.attr("title").ok_or(INVALID)?,
                    number: Some(number),
                    date_upload: None,
                })
            })
            .collect()
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|v| v.key == part) {
            return Err(DENIED.into());
        }
        let (lang, slug) = identity(key)?;
        let n = part.rsplit('/').next().ok_or(DENIED)?;
        let path = format!("manga/{slug}-chap-{n}-{}.html", suffix(lang)?);
        load(&path, lang)?
            .select(".story-see-content img")?
            .iter()
            .map(|i| links::absolute(&SITE, &path, &i.attr("src").ok_or(INVALID)?))
            .collect()
    }
}
