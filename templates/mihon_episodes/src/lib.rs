//! Adapted from Keiyoushi src/all/qtoonunoriginal, saymanhwa and susunova.
//! Apache-2.0, 79b9d048914d. See provider NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use std::marker::PhantomData;

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Qtoon,
    Say,
    Susu,
}
use Mode::*;
pub trait Config: Default {
    fn site() -> &'static Site;
    const MODE: Mode;
}
#[derive(Default)]
pub struct Family<C: Config>(PhantomData<C>);

const QLANG: Select<'static> = Select {
    id: "lang",
    label: "Language",
    options: &[
        ("English", "en"),
        ("Español", "es"),
        ("Français", "fr"),
        ("Português", "pt-BR"),
    ],
};
const SLANG: Select<'static> = Select {
    id: "lang",
    label: "Language",
    options: &[
        ("English", "en"),
        ("العربية", "ar"),
        ("Deutsch", "de"),
        ("Español", "es"),
        ("Filipino", "fil"),
        ("Français", "fr"),
        ("Indonesia", "id"),
        ("日本語", "ja"),
        ("Português", "pt"),
        ("ไทย", "th"),
        ("Tiếng Việt", "vi"),
        ("简体中文", "zh-Hans"),
        ("繁體中文", "zh-Hant"),
    ],
};
const SITE: Select<'static> = Select {
    id: "site",
    label: "Site",
    options: &[("SayManhwa", "0"), ("Say Comics", "1")],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[
        ("Latest", "latest"),
        ("Most popular", "popular"),
        ("Top rated", "rating"),
        ("A-Z", "az"),
    ],
};
const SUSU: &[Select<'static>] = &[
    Select {
        id: "sort",
        label: "Sort by",
        options: &[("Popular", "popular"), ("Latest", "latest")],
    },
    Select {
        id: "genre",
        label: "Genre",
        options: &[
            ("All", ""),
            ("Action", "action"),
            ("Adult", "adult"),
            ("Adventure", "adventure"),
            ("Award Winning", "award-winning"),
            ("Comedy", "comedy"),
            ("Drama", "drama"),
            ("Fantasy", "fantasy"),
            ("Hentai", "hentai"),
            ("Historical", "historical"),
            ("Horror", "horror"),
            ("Isekai", "isekai"),
            ("Mature", "mature"),
            ("Mystery", "mystery"),
            ("Psychological", "psychological"),
            ("Reincarnation", "reincarnation"),
            ("Romance", "romance"),
            ("School Life", "school-life"),
            ("Sci-fi", "sci-fi"),
            ("Shoujo", "shoujo"),
            ("Shounen", "shounen"),
            ("Shounen Ai", "shounen-ai"),
            ("Slice of Life", "slice-of-life"),
            ("Smut", "smut"),
            ("Sports", "sports"),
            ("Supernatural", "supernatural"),
            ("Tragedy", "tragedy"),
            ("Yaoi", "yaoi"),
        ],
    },
    Select {
        id: "criteria",
        label: "Type",
        options: &[
            ("All", ""),
            ("Manga", "Manga"),
            ("Manhwa", "Manhwa"),
            ("Manhua", "Manhua"),
            ("Comic", "Comic"),
        ],
    },
    Select {
        id: "language",
        label: "Language",
        options: &[
            ("All", ""),
            ("Indonesia", "indonesia"),
            ("English", "english"),
            ("Japanese", "japanese"),
            ("Korean", "korean"),
            ("Chinese (Simplified)", "chinese_simplified"),
            ("Chinese (Traditional)", "chinese_traditional"),
        ],
    },
    Select {
        id: "nation",
        label: "Nation",
        options: &[
            ("All", ""),
            ("Japan", "japan"),
            ("Korea", "korea"),
            ("Indonesia", "indonesia"),
            ("Western", "western"),
            ("China", "china"),
        ],
    },
    Select {
        id: "status",
        label: "Status",
        options: &[
            ("All", ""),
            ("Ongoing", "ongoing"),
            ("Completed", "completed"),
            ("Hiatus", "hiatus"),
        ],
    },
];

fn locale(lang: &str) -> &str {
    match lang {
        "pt" => "pt-br",
        "zh-Hans" => "zh-cn",
        "zh-Hant" => "zh-tw",
        _ => lang,
    }
}
struct Edition {
    site: &'static Site,
    lang: String,
    idx: usize,
    mode: Mode,
}
impl Edition {
    fn new<C: Config>(idx: usize, lang: &str) -> ResultOf<Self> {
        let site = C::site();
        let ok = match C::MODE {
            Qtoon => idx == 0 && QLANG.options.iter().any(|v| v.1 == lang),
            Say => idx < 2 && SLANG.options.iter().any(|v| v.1 == lang),
            Susu => idx == 0 && lang == "multi",
        };
        if !ok || !site.nsfw {
            return Err(DENIED.into());
        }
        Ok(Self {
            site,
            lang: lang.into(),
            idx,
            mode: C::MODE,
        })
    }
    fn url(&self, path: &str) -> ResultOf<String> {
        if path.starts_with('/') || path.contains(':') {
            return Err(DENIED.into());
        }
        self.site
            .image(&format!("{}/{path}", self.site.origins[self.idx]))
    }
    fn doc(&self, path: &str) -> ResultOf<Node> {
        Node::parse(&get(&self.url(path)?)?)
    }
    fn link(&self, path: &str, href: &str) -> ResultOf<String> {
        if href.starts_with("//") || href.starts_with("https://") {
            return links::absolute(self.site, path, href);
        }
        if let Some(relative) = href.strip_prefix('/') {
            return self.url(relative);
        }
        let url = links::absolute(self.site, path, href)?;
        self.url(
            url.strip_prefix(self.site.base())
                .and_then(|s| s.strip_prefix('/'))
                .ok_or(DENIED)?,
        )
    }
    fn path(&self, path: &str, a: &Node) -> ResultOf<String> {
        let url = self.link(path, &a.attr("href").ok_or(INVALID)?)?;
        let p = url
            .strip_prefix(self.site.origins[self.idx])
            .and_then(|s| s.strip_prefix('/'))
            .ok_or(DENIED)?;
        if p.starts_with('/') || p.len() > 280 {
            return Err(DENIED.into());
        }
        Ok(p.into())
    }
    fn work(&self, path: &str) -> ResultOf<String> {
        let valid = match self.mode {
            Qtoon => matches!(
                path.split('/').next(),
                Some("manga" | "manhwa" | "manhua" | "comic" | "one_shot")
            ),
            Say => path.starts_with(&format!("{}/series/", locale(&self.lang))),
            Susu => path.starts_with("manga/"),
        };
        if !valid || path.contains('?') || path.contains("/chapter/") {
            return Err(DENIED.into());
        }
        safe_path(path)?;
        Ok(format!("{}/{}/{path}", self.lang, self.idx))
    }
    fn route(&self, listing: &str, q: &str, page: u32, fields: &[FilterValue]) -> ResultOf<String> {
        if page == 0 {
            return Err(INVALID.into());
        }
        let search = listing == "search";
        let genre = fields
            .iter()
            .find(|v| search && v.id == "genre" && !v.value.is_empty())
            .map(|v| v.value.as_str());
        let mut args = vec![];
        let route = match self.mode {
            Say => {
                let name = if !search {
                    listing.into()
                } else if let Some(g) = genre {
                    format!("genres/{}", enc(g))
                } else {
                    "series".into()
                };
                if !q.is_empty() {
                    args.push(format!("q={}", enc(q)));
                }
                if page > 1 {
                    args.push(format!("page={page}"));
                }
                format!("{}/{name}", locale(&self.lang))
            }
            Qtoon => {
                let sort = if search {
                    SORT.selected(fields)?.unwrap_or("latest")
                } else {
                    listing
                };
                args.push(format!("sort={sort}"));
                if !q.is_empty() {
                    args.push(format!("q={}", enc(q)));
                }
                if let Some(g) = genre {
                    args.push(format!("genre={}", enc(g)));
                }
                args.push(format!("page={page}"));
                "browse".into()
            }
            Susu => {
                let sort = if search {
                    SUSU[0].selected(fields)?.unwrap_or("popular")
                } else {
                    listing
                };
                args.push(format!("sort={sort}"));
                args.push(format!("page={page}"));
                if !q.is_empty() {
                    args.push(format!("q={}", enc(q)));
                }
                if search {
                    for f in &SUSU[1..] {
                        if let Some(v) = f.selected(fields)?.filter(|s| !s.is_empty()) {
                            args.push(format!("{}={}", f.id, enc(v)));
                        }
                    }
                }
                "catalog/manga".into()
            }
        };
        Ok(if args.is_empty() {
            route
        } else {
            format!("{route}?{}", args.join("&"))
        })
    }
}

fn work<C: Config>(key: &str) -> ResultOf<(Edition, String, Node)> {
    let (lang, rest) = key.split_once('/').ok_or(DENIED)?;
    let (idx, path) = rest.split_once('/').ok_or(DENIED)?;
    let ed = Edition::new::<C>(idx.parse().map_err(|_| DENIED)?, lang)?;
    if ed.work(path)? != key {
        return Err(DENIED.into());
    }
    let path = if C::MODE == Qtoon {
        format!("{path}?lang={lang}")
    } else {
        path.into()
    };
    let doc = ed.doc(&path)?;
    Ok((ed, path, doc))
}

fn index<C: Config>(key: &str) -> ResultOf<(Edition, Vec<(ChapterItem, String)>)> {
    let (ed, path, doc) = work::<C>(key)?;
    let (rows, title) = match C::MODE {
        Qtoon => ("#episode-list > li[data-ep-num]", "h3.name"),
        Say => (
            ".series-v72-chapter-list > a.series-v72-chapter-row",
            ".series-chapter-number-text",
        ),
        Susu => (
            "div[x-show=\"tab === 'chapters'\"] a[href]",
            "span.truncate",
        ),
    };
    let mut chapters = vec![];
    for row in doc.select(rows)?.iter().rev() {
        if C::MODE == Say && row.select_first(".chapter-mini-lock")?.is_some() {
            continue;
        }
        if C::MODE == Susu
            && row
                .select("span")?
                .iter()
                .any(|s| s.text().trim() == "Lock")
        {
            continue;
        }
        let link = if C::MODE == Qtoon {
            let Some(a) = row.select_first(&format!(".ch-langs a[data-lang='{}']", ed.lang))?
            else {
                continue;
            };
            ed.path(&path, &a)?
        } else {
            ed.path(&path, row)?
        };
        let name = row.select_first(title)?.ok_or(INVALID)?.text();
        let raw = row.attr("data-ep-num").unwrap_or_else(|| {
            name.split(|c: char| !c.is_ascii_digit() && c != '.')
                .find(|s| s.starts_with(|c: char| c.is_ascii_digit()))
                .unwrap_or("")
                .into()
        });
        let number = raw.parse::<f32>().ok().filter(|v| v.is_finite());
        let id = link.split('?').next().ok_or(INVALID)?;
        chapters.push((
            ChapterItem {
                key: chapter_key(key, id),
                title: name,
                number,
                date_upload: None,
            },
            link,
        ));
    }
    Ok((ed, chapters))
}
fn parse_details<C: Config>(
    key: &str,
    ed: &Edition,
    path: &str,
    doc: &Node,
) -> ResultOf<BookDetails> {
    let (title, cover, author, tags, synopsis) = match C::MODE {
        Qtoon => (
            "h1.title",
            "img.image",
            "a.detail-author-link",
            ".detail-meta-chip[class*='detail-meta-chip--'], ul.tag a",
            "#syn-clamp",
        ),
        Say => (
            "h1",
            ".series-v72-cover img",
            ".series-v72-meta-row strong.series-creator-links",
            ".series-v72-genres a",
            ".series-v72-description",
        ),
        Susu => (
            "h1",
            "img[alt$=cover]",
            "",
            "div.mt-4.flex-wrap > span.rounded-full",
            "p.whitespace-pre-line",
        ),
    };
    let names = if author.is_empty() {
        String::new()
    } else {
        doc.select(author)?
            .iter()
            .map(|n| n.text())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let status = match C::MODE {
        Say => doc
            .select_first(".series-v72-meta-pair > div:first-child strong")?
            .map(|n| n.text()),
        Qtoon
            if doc
                .select_first(".detail-meta-chip.chip-ongoing")?
                .is_some() =>
        {
            Some("Ongoing".into())
        }
        Qtoon if doc.select_first(".detail-meta-chip.chip-done")?.is_some() => {
            Some("Completed".into())
        }
        _ => None,
    };
    Ok(BookDetails {
        key: key.into(),
        title: doc.select_first(title)?.ok_or(INVALID)?.text(),
        author: (!names.is_empty()).then_some(names),
        status,
        genres: doc.select(tags)?.iter().map(|n| n.text()).collect(),
        cover_url: doc
            .select_first(cover)?
            .and_then(|n| ed.link(path, &n.attr("src")?).ok()),
        description: doc.select_first(synopsis)?.map(|n| n.text()),
    })
}

// Resolve pasted links through the selected registration. Never forward a URL
// as a search term or use its authority directly for a request.
fn pasted<C: Config>(query: &str, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let (host, raw) = query
        .strip_prefix("https://")
        .and_then(|s| s.split_once('/'))
        .ok_or(DENIED)?;
    let raw = raw.split('#').next().ok_or(DENIED)?;
    let (raw, args) = raw.split_once('?').unwrap_or((raw, ""));
    let raw = raw.trim_end_matches('/');
    safe_path(raw)?;
    if raw.len() > 280 || raw.contains("//") || raw.contains(':') {
        return Err(DENIED.into());
    }
    let (ed, route) = match C::MODE {
        Say => {
            let host = host.strip_prefix("www.").unwrap_or(host);
            let idx = C::site()
                .origins
                .iter()
                .position(|s| s.strip_prefix("https://") == Some(host))
                .ok_or(DENIED)?;
            if SITE
                .selected(filters)?
                .is_some_and(|choice| usize::from(choice == "1") != idx)
            {
                return Err(DENIED.into());
            }
            let mut fields = raw.split('/');
            let first = fields.next().ok_or(DENIED)?;
            let inferred = if first == "series" {
                None
            } else {
                if fields.next() != Some("series") {
                    return Err(DENIED.into());
                }
                Some(
                    SLANG
                        .options
                        .iter()
                        .find(|(_, lang)| locale(lang) == first)
                        .ok_or(DENIED)?
                        .1,
                )
            };
            let slug = fields.next().filter(|s| !s.is_empty()).ok_or(DENIED)?;
            let lang = SLANG.selected(filters)?.or(inferred).unwrap_or("en");
            (
                Edition::new::<C>(idx, lang)?,
                format!("{}/series/{slug}", locale(lang)),
            )
        }
        Qtoon => {
            let lang = match QLANG.selected(filters)? {
                Some(selected) => selected,
                None => {
                    let mut langs = args
                        .split('&')
                        .filter_map(|entry| entry.strip_prefix("lang="));
                    let lang = langs.next().unwrap_or("en");
                    if langs.next().is_some() {
                        return Err(DENIED.into());
                    }
                    lang
                }
            };
            let ed = Edition::new::<C>(0, lang)?;
            if ed.site.base().strip_prefix("https://") != Some(host) {
                return Err(DENIED.into());
            }
            let route = if raw.starts_with("read/") {
                let doc = ed.doc(raw)?;
                let back = doc.select_first("a.rdr-back")?.ok_or(DENIED)?;
                let link = ed.path(raw, &back)?;
                link.split('?')
                    .next()
                    .ok_or(DENIED)?
                    .trim_end_matches('/')
                    .to_owned()
            } else {
                raw.to_owned()
            };
            (ed, route)
        }
        Susu => return Err(UNSUPPORTED.into()),
    };
    let pasted_key = |route: &str| -> ResultOf<String> {
        let route = route.trim_end_matches('/');
        if !route.contains('/') || route.contains("//") || route.len() > 280 {
            return Err(DENIED.into());
        }
        ed.work(route)
    };
    let mut key = pasted_key(&route)?;
    let path = if C::MODE == Qtoon {
        format!("{route}?lang={}", ed.lang)
    } else {
        route
    };
    let doc = ed.doc(&path)?;
    if C::MODE == Qtoon {
        let available = doc
            .select("#episode-list li[data-langs]")?
            .iter()
            .any(|row| {
                row.attr("data-langs")
                    .is_some_and(|langs| langs.split(',').any(|lang| lang.trim() == ed.lang))
            });
        if !available {
            return Err(DENIED.into());
        }
        let canonical = doc.select_first("link[rel=canonical]")?.ok_or(INVALID)?;
        key = pasted_key(&ed.path(&path, &canonical)?)?;
    }
    let details = parse_details::<C>(&key, &ed, &path, &doc)?;
    Ok(BookPage {
        books: vec![BookItem {
            key: details.key,
            title: details.title,
            author: details.author,
            cover_url: details.cover_url,
        }],
        has_next_page: false,
    })
}

impl<C: Config> Reader for Family<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        key.split('/').next().unwrap_or("multi")
    }
    fn filters(&self) -> Vec<FilterDef> {
        let genre = FilterDef::Text {
            id: "genre".into(),
            label: "Genre slug".into(),
        };
        match C::MODE {
            Say => vec![SITE.definition(), SLANG.definition(), genre],
            Qtoon => vec![QLANG.definition(), SORT.definition(), genre],
            Susu => SUSU.iter().map(|v| v.definition()).collect(),
        }
    }
    fn browse(
        &self,
        listing: &str,
        q: &str,
        page: u32,
        fields: &[FilterValue],
    ) -> ResultOf<BookPage> {
        if matches!(C::MODE, Say | Qtoon) && q.contains("://") {
            if page == 0 {
                return Err(INVALID.into());
            }
            if page > 1 {
                return Ok(BookPage {
                    books: vec![],
                    has_next_page: false,
                });
            }
            return pasted::<C>(q, fields);
        }
        let (idx, lang) = match C::MODE {
            Say => (
                usize::from(SITE.selected(fields)? == Some("1")),
                SLANG.selected(fields)?.unwrap_or("en"),
            ),
            Qtoon => (0, QLANG.selected(fields)?.unwrap_or("en")),
            Susu => (0, "multi"),
        };
        let ed = Edition::new::<C>(idx, lang)?;
        let route = ed.route(listing, q, page, fields)?;
        let doc = ed.doc(&route)?;
        let (selector, link, title, cover) = match C::MODE {
            Say => (
                "article.series-card",
                ".series-card-body h2 a",
                ".series-card-body h2 a",
                ".series-card-cover img, a img",
            ),
            Qtoon => ("#genre-media-flow .manga-item", "a", ".mangaName", "img"),
            Susu => ("a[href*='/manga/']:has(h3)", "", "h3", "img"),
        };
        let cards = doc.select(selector)?;
        let mut books = vec![];
        for card in &cards {
            if C::MODE == Qtoon {
                let flag = match lang {
                    "en" => "us",
                    "pt-BR" => "br",
                    _ => lang,
                };
                if card
                    .select_first(&format!(".cover-lang-flags .fi-{flag}"))?
                    .is_none()
                {
                    continue;
                }
            }
            let path = if link.is_empty() {
                ed.path(&route, card)?
            } else {
                ed.path(&route, &card.select_first(link)?.ok_or(INVALID)?)?
            };
            let path = path.split('?').next().ok_or(INVALID)?;
            if C::MODE == Qtoon && path.starts_with("novel/") {
                continue;
            }
            let key = ed.work(path)?;
            let title = card.select_first(title)?.ok_or(INVALID)?.text();
            let cover_url = card
                .select_first(cover)?
                .and_then(|n| ed.link(&route, &n.attr("src")?).ok());
            books.push(BookItem {
                key,
                title,
                author: None,
                cover_url,
            });
        }
        let has_next_page = match C::MODE {
            Say => doc.select_first("nav.pagination > span + a")?.is_some(),
            Qtoon => cards.len() >= 48,
            Susu => doc.select_first("a[rel=next]")?.is_some(),
        };
        Ok(BookPage {
            books,
            has_next_page,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (ed, path, doc) = work::<C>(key)?;
        parse_details::<C>(key, &ed, &path, &doc)
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        Ok(index::<C>(key)?.1.into_iter().map(|v| v.0).collect())
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let (ed, chapters) = index::<C>(key)?;
        let (_, path) = chapters
            .into_iter()
            .find(|v| v.0.key == part)
            .ok_or(DENIED)?;
        let (selector, attr) = match C::MODE {
            Qtoon => ("#rdr-panels img[data-src]", "data-src"),
            Say => (".reader-pages > img", "src"),
            Susu => ("img[alt^=Page]", "src"),
        };
        ed.doc(&path)?
            .select(selector)?
            .iter()
            .map(|img| ed.link(&path, &img.attr(attr).ok_or(INVALID)?))
            .collect()
    }
}
