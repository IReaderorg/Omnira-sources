//! Keiyoushi src/all/palscans and src/all/inkrush, 79b9d048914d, Apache-2.0.
//! Server-rendered cards and a public React Flight chapter index.
use mihon_flight::Models;
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use std::marker::PhantomData;

pub trait Config: Default {
    fn site() -> &'static Site;
    const PAL: bool;
}
#[derive(Default)]
pub struct Family<C: Config>(PhantomData<C>);

const PAL: &[Select<'static>] = &[
    Select {
        id: "lang",
        label: "Language",
        options: &[("English", "en"), ("Deutsch", "de"), ("Português", "pt-BR")],
    },
    Select {
        id: "type",
        label: "Type",
        options: &[
            ("Any", ""),
            ("Manhwa", "manhwa"),
            ("Manga", "manga"),
            ("Manhua", "manhua"),
            ("Comic", "comic"),
        ],
    },
    Select {
        id: "status",
        label: "Status",
        options: &[
            ("Any", ""),
            ("Ongoing", "ongoing"),
            ("Completed", "completed"),
            ("Hiatus", "hiatus"),
            ("Cancelled", "cancelled"),
            ("Dropped", "dropped"),
        ],
    },
    Select {
        id: "minChapters",
        label: "Minimum chapters",
        options: &[
            ("Any", ""),
            ("10+", "10"),
            ("25+", "25"),
            ("50+", "50"),
            ("100+", "100"),
            ("200+", "200"),
        ],
    },
    Select {
        id: "minRating",
        label: "Minimum rating",
        options: &[
            ("Any", ""),
            ("6.0+", "6"),
            ("7.0+", "7"),
            ("8.0+", "8"),
            ("9.0+", "9"),
        ],
    },
    Select {
        id: "sort",
        label: "Sort",
        options: &[
            ("Most popular", "popular"),
            ("Latest update", "latest"),
            ("Top rated", "rating"),
            ("Newest", "newest"),
            ("A–Z", "title"),
        ],
    },
];
const INK: &[Select<'static>] = &[
    Select {
        id: "lang",
        label: "Language",
        options: &[("English", "en"), ("Indonesia", "id")],
    },
    Select {
        id: "kind",
        label: "Type",
        options: &[
            ("All types", "all"),
            ("Manga", "manga"),
            ("All webtoons", "webtoon"),
            ("Manhwa", "manhwa"),
            ("Manhua", "manhua"),
        ],
    },
    Select {
        id: "status",
        label: "Status",
        options: &[
            ("Any status", ""),
            ("Ongoing", "ONGOING"),
            ("Completed", "COMPLETED"),
            ("On hiatus", "ON_HIATUS"),
            ("Cancelled", "CANCELLED"),
        ],
    },
    Select {
        id: "sort",
        label: "Sort",
        options: &[
            ("Default", ""),
            ("Latest updated", "latest"),
            ("Recently added", "added"),
            ("Title A–Z", "title"),
        ],
    },
];

fn path(id: &str) -> ResultOf<&str> {
    safe_path(id)?;
    if id.contains(['/', ':', '?']) {
        return Err(DENIED.into());
    }
    Ok(id)
}
fn options<C: Config>() -> &'static [Select<'static>] {
    if C::PAL { PAL } else { INK }
}
fn get_doc<C: Config>(route: &str) -> ResultOf<Node> {
    if !C::PAL && !C::site().nsfw {
        return Err(DENIED.into());
    }
    Node::parse(&get(&C::site().image(&format!("/{route}"))?)?)
}
fn identity<C: Config>(key: &str) -> ResultOf<(&str, &str)> {
    let (lang, id) = key.split_once('/').ok_or(DENIED)?;
    if !options::<C>()[0].options.iter().any(|v| v.1 == lang) {
        return Err(DENIED.into());
    }
    Ok((lang, path(id)?))
}
fn series<C: Config>(key: &str) -> ResultOf<Node> {
    let (lang, id) = identity::<C>(key)?;
    let route = if C::PAL {
        format!("series/{id}?lang={lang}")
    } else {
        format!("title/{id}")
    };
    get_doc::<C>(&route)
}

impl<C: Config> Reader for Family<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        identity::<C>(key).map(|v| v.0).unwrap_or("multi")
    }
    fn filters(&self) -> Vec<FilterDef> {
        let mut filters: Vec<_> = options::<C>().iter().map(|o| o.definition()).collect();
        if !C::PAL {
            for (id, label) in [
                ("genre", "Genres separated by commas"),
                ("min", "Minimum chapters"),
                ("author", "Author"),
            ] {
                filters.push(FilterDef::Text {
                    id: id.into(),
                    label: label.into(),
                });
            }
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
        let next = page.checked_add(1).ok_or(LIMIT)?;
        if page == 0 {
            return Err(INVALID.into());
        }
        let options = options::<C>();
        let lang = options[0].selected(fields)?.unwrap_or("en");
        let field = |id: &str| {
            fields
                .iter()
                .find(|v| listing == "search" && v.id == id && !v.value.trim().is_empty())
                .map(|f| f.value.trim())
        };
        let mut args = vec![];
        let author = field("author").filter(|_| !C::PAL);
        let route = if let Some(name) = author {
            format!("author?name={}", enc(name))
        } else {
            if !C::PAL {
                args.push(format!("lang={lang}"));
            }
            if !q.is_empty() {
                args.push(format!("q={}", enc(q)));
            }
            if listing != "search" {
                if C::PAL || listing == "latest" {
                    args.push(format!("sort={listing}"));
                }
            } else if !C::PAL || q.is_empty() {
                for filter in &options[1..] {
                    let val = filter.selected(fields)?.unwrap_or(filter.options[0].1);
                    if val.is_empty() {
                        continue;
                    }
                    if filter.id == "kind" && matches!(val, "manhwa" | "manhua") {
                        args.push("kind=webtoon".into());
                        args.push(format!("format={val}"));
                    } else {
                        args.push(format!("{}={val}", filter.id));
                    }
                }
                if !C::PAL {
                    if let Some(v) = field("genre") {
                        if v.len() > 512 {
                            return Err(LIMIT.into());
                        }
                        for s in v.split(',').map(str::trim).filter(|v| !v.is_empty()) {
                            args.push(format!("genre={}", enc(s)));
                        }
                    }
                    if let Some(v) = field("min") {
                        args.push(format!("min={}", v.parse::<u32>().map_err(|_| INVALID)?));
                    }
                }
            }
            args.push(format!("page={page}"));
            let list = if C::PAL && q.is_empty() {
                "browse"
            } else {
                "search"
            };
            format!("{list}?{}", args.join("&"))
        };
        let doc = get_doc::<C>(&route)?;
        let (cards, link, prefix) = if C::PAL {
            ("main article", "div > a[href^='/series/']", "series/")
        } else {
            ("article.comic-card", "h3 a", "title/")
        };
        let mut books = vec![];
        for card in doc.select(cards)? {
            let a = card.select_first(link)?.ok_or(INVALID)?;
            let href = a.attr("href").ok_or(INVALID)?;
            let p = links::path(self.site(), &route, href.split('?').next().ok_or(INVALID)?)?;
            let id = path(p.strip_prefix(prefix).ok_or(INVALID)?.trim_end_matches('/'))?;
            let cover_url = card
                .select_first("img")?
                .and_then(|n| links::absolute(self.site(), &route, &n.attr("src")?).ok());
            books.push(BookItem {
                key: format!("{lang}/{id}"),
                title: a.text(),
                author: None,
                cover_url,
            });
        }
        let expected = format!("page={next}");
        let has_next_page = author.is_none()
            && doc.select("a[href*='page=']")?.iter().any(|a| {
                a.attr("href")
                    .is_some_and(|s| s.split(['?', '&']).any(|p| p == expected))
            });
        Ok(BookPage {
            books,
            has_next_page,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let doc = series::<C>(key)?;
        let (title, cover, desc) = if C::PAL {
            ("h1", "aside img[src^=http]", "main section p:has(+ dialog)")
        } else {
            (
                ".title-identity h1",
                ".title-overview img",
                ".title-details details p",
            )
        };
        let mut author = vec![];
        for dt in doc.select(if C::PAL {
            "dt"
        } else {
            ".title-details dl > div dt"
        })? {
            if dt.text().starts_with("Author") {
                let names = doc.select(if C::PAL {
                    "dt + dd"
                } else {
                    ".title-details dl > div dd"
                })?;
                let labels = doc.select(if C::PAL {
                    "dt"
                } else {
                    ".title-details dl > div dt"
                })?;
                for (label, text) in labels.iter().zip(names) {
                    if label.text().starts_with("Author") {
                        author.push(text.text());
                    }
                }
                break;
            }
        }
        let mut genres: Vec<String> = vec![];
        let mut status = None;
        if C::PAL {
            let badges = doc.select("h1 + div > span")?;
            if let Some(kind) = badges.first() {
                genres.push(kind.text());
            }
            status = badges.get(1).map(|n| n.text());
        } else {
            genres.extend(
                doc.select(".title-details ul[aria-label=Genres] li")?
                    .iter()
                    .map(|n| n.text()),
            );
            for span in doc.select(".title-identity span")? {
                if let Some((_, s)) = span.text().split_once("● ") {
                    status = Some(s.into());
                }
            }
        }
        Ok(BookDetails {
            key: key.into(),
            title: doc.select_first(title)?.ok_or(INVALID)?.text(),
            genres,
            status,
            author: (!author.is_empty()).then(|| author.join(", ")),
            cover_url: doc
                .select_first(cover)?
                .and_then(|n| links::absolute(self.site(), "", &n.attr("src")?).ok()),
            description: doc.select_first(desc)?.map(|n| n.text()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let (lang, id) = identity::<C>(key)?;
        let rows = Models::document(&series::<C>(key)?)?.select(|v| {
            v.get("chapters").is_some()
                && if C::PAL {
                    v["seriesSlug"] == id && v["language"] == lang
                } else {
                    v.get("title").is_some()
                }
        })?;
        let mut chapters = vec![];
        for c in rows["chapters"].as_array().ok_or(INVALID)?.iter().rev() {
            if C::PAL && c["canRead"] != true {
                continue;
            }
            let n = c["number"].as_f64().ok_or(INVALID)?;
            let (slug, title) = if C::PAL {
                let label = match lang {
                    "de" => "Kapitel",
                    "pt-BR" => "Capítulo",
                    _ => "Chapter",
                };
                let mut title = format!("{label} {n}");
                if let Some(name) = c["title"].as_str().filter(|s| !s.is_empty()) {
                    title.push_str(&format!(": {name}"));
                }
                (format!("chapter-{n}"), title)
            } else {
                (
                    path(c["id"].as_str().ok_or(INVALID)?)?.to_string(),
                    c["name"].as_str().ok_or(INVALID)?.to_string(),
                )
            };
            chapters.push(ChapterItem {
                key: chapter_key(key, &slug),
                title,
                number: Some(n as f32),
                date_upload: c["uploadedAt"].as_i64(),
            });
        }
        Ok(chapters)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let (lang, id) = identity::<C>(key)?;
        if !self.chapters(key)?.iter().any(|c| c.key == part) {
            return Err(DENIED.into());
        }
        let chapter = part.rsplit('/').next().ok_or(DENIED)?;
        let route = if C::PAL {
            format!("series/{id}/{chapter}?lang={lang}")
        } else {
            format!("read/{chapter}")
        };
        let data = Models::document(&get_doc::<C>(&route)?)?
            .select(|v| v.get("chapter").is_some() && v.get("pages").is_some())?;
        if !C::PAL && data["title"]["mangaId"] != id {
            return Err(DENIED.into());
        }
        data["pages"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|p| {
                let raw = if C::PAL { &p["url"] } else { p }.as_str().ok_or(INVALID)?;
                if raw.starts_with('$') {
                    return Err(INVALID.into());
                }
                links::absolute(self.site(), "", raw)
            })
            .collect()
    }
}
