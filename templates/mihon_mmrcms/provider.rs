//! Keiyoushi MMRCMS.kt with Onma, Utsukushii, Read Comics Online, Scan VF and AnzManga.
use crate::{PROFILE, SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component;

const AUTHOR: &[&str] = &[
    "author(s)",
    "autor(es)",
    "auteur(s)",
    "著作",
    "yazar(lar)",
    "mangaka(lar)",
    "pengarang/penulis",
    "pengarang",
    "penulis",
    "autor",
    "المؤلف",
    "перевод",
    "autor/autorzy",
];
const GENRES: &[&str] = &[
    "categories",
    "categorías",
    "catégories",
    "ジャンル",
    "kategoriler",
    "categorias",
    "kategorie",
    "التصنيفات",
    "жанр",
    "kategori",
    "tagi",
    "género",
];
const STATUS: &[&str] = &[
    "status",
    "statut",
    "estado",
    "状態",
    "durum",
    "الحالة",
    "статус",
];
const DONE: &[&str] = &[
    "complete",
    "مكتملة",
    "complet",
    "completo",
    "zakończone",
    "concluído",
    "finalizado",
];
const ONGOING: &[&str] = &[
    "ongoing",
    "مستمرة",
    "en cours",
    "em lançamento",
    "prace w toku",
    "ativo",
    "em andamento",
    "activo",
    "publicándose",
    "publicandose",
];
const DROPPED: &[&str] = &["dropped"];

pub fn filters() -> Vec<FilterDef> {
    match PROFILE {
        "scanvf" => vec![FilterDef::Select {
            id: "alpha".into(),
            label: "Titre".into(),
            options: std::iter::once("Any".to_string())
                .chain("#ABCDEFGHIJKLMNOPQRSTUVWXYZ".chars().map(|c| c.to_string()))
                .collect(),
        }],
        "readcomicsonline" => vec![
            FilterDef::Text {
                id: "release".into(),
                label: "Year".into(),
            },
            FilterDef::Text {
                id: "author".into(),
                label: "Author".into(),
            },
        ],
        _ => vec![],
    }
}

fn prefix() -> &'static str {
    match PROFILE {
        "scanvf" => "",
        "readcomicsonline" => "comic/",
        _ => "manga/",
    }
}

fn work_key(path: &str) -> &str {
    if PROFILE == "anzmanga" {
        path.trim_end_matches('/')
    } else {
        path
    }
}

pub fn validate(path: &str) -> ResultOf<()> {
    let id = path
        .strip_prefix(prefix())
        .ok_or(DENIED)?
        .trim_end_matches('/');
    if path != work_key(path)
        || id.is_empty()
        || id.len() > 240
        || !id.chars().all(|c| c.is_alphanumeric() || "-_.".contains(c))
        || id.starts_with('.')
    {
        return Err(DENIED.into());
    }
    Ok(())
}

fn local(a: &Node) -> ResultOf<String> {
    let raw = a.attr("href").ok_or(BAD)?;
    let url = image(SITE, &raw)?;
    Ok(url
        .strip_prefix(SITE)
        .and_then(|s| s.strip_prefix('/'))
        .ok_or(DENIED)?
        .into())
}

fn src(img: &Node) -> Option<String> {
    [
        "data-background-image",
        "data-cfsrc",
        "data-lazy-src",
        "data-src",
        "src",
    ]
    .iter()
    .find_map(|k| img.attr(k))
}

fn thumbnail(path: &str, img: Option<Node>) -> Option<String> {
    let raw = img.as_ref().and_then(src);
    let slug = path.trim_end_matches('/').rsplit('/').next()?;
    let fallback = format!("{SITE}/uploads/manga/{slug}/cover/cover_250x350.jpg");
    cover(
        raw.as_deref()
            .filter(|s| !s.ends_with("no-image.png"))
            .or(Some(&fallback)),
    )
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    let comic = PROFILE == "readcomicsonline";
    if let Some(path) = q.strip_prefix(&format!("{SITE}/")) {
        let path = work_key(path);
        validate(path)?;
        if n == 1 {
            let row = details(path)?;
            books.push(BookItem {
                key: row.key,
                title: row.title,
                author: row.author,
                cover_url: row.cover_url,
            });
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    if !comic && !q.is_empty() {
        let result = json(&format!(
            "{SITE}/search?query={}",
            encode_query_component(q)
        ))?;
        let hits = array(&result["suggestions"])?;
        let start = (n as usize - 1) * 24;
        for row in hits.iter().skip(start).take(24) {
            let path = format!("{}{}", prefix(), required(&row["data"])?);
            let path = work_key(&path);
            validate(path)?;
            books.push(book(
                path,
                required(&row["value"])?,
                thumbnail(path, None).as_deref(),
            )?);
        }
        return Ok(BookPage {
            books,
            has_next_page: start + 24 < hits.len(),
        });
    }
    let mut route = match (PROFILE, mode) {
        ("readcomicsonline", "search") => format!(
            "advanced-search?name={}&page={n}",
            encode_query_component(q)
        ),
        ("readcomicsonline", "latest") => format!("comic-list?sort=latest&page={n}"),
        ("readcomicsonline", _) => format!("comic-list?sort=views&page={n}"),
        (_, "latest") => format!("latest-release?page={n}"),
        ("utsukushii", "popular") => format!("manga-list?page={n}"),
        ("scanvf" | "anzmanga", "search") => format!("filterList?page={n}"),
        (_, "search") => return Err(UNSUPPORTED.into()),
        _ => format!("filterList?page={n}&sortBy=views&asc=false"),
    };
    if mode == "search" {
        for f in filters
            .iter()
            .filter(|f| !f.value.is_empty() && f.value != "Any")
        {
            route.push_str(&format!("&{}={}", f.id, encode_query_component(&f.value)));
        }
    }
    let doc = document(&format!("{SITE}/{route}"))?;
    let (rows, anchor, next) = match (PROFILE, mode) {
        ("readcomicsonline", "search") => ("div a", "", "span a[rel=next]"),
        ("readcomicsonline", _) => (
            "div.comic-list-layout .grid > .group",
            "a.block.text-sm.font-semibold",
            "nav a[rel=next]",
        ),
        (_, "latest") => (
            "div.mangalist div.manga-item",
            ".media-heading a, .manga-heading a",
            ".pagination a[rel=next]",
        ),
        ("onma", _) => (
            "div.chapter-container",
            ".media-heading a, .manga-heading a",
            ".pagination a[rel=next]",
        ),
        _ => (
            "div.media",
            ".media-heading a, .manga-heading a",
            ".pagination a[rel=next]",
        ),
    };
    for row in doc.select(rows)? {
        let img = row.select_first("img")?;
        let (path, title) = if anchor.is_empty() {
            if img.is_none() {
                continue;
            }
            let Some(p) = row.select_first("p")? else {
                continue;
            };
            (local(&row)?, p.text())
        } else {
            let a = row.select_first(anchor)?.ok_or(BAD)?;
            (local(&a)?, a.text())
        };
        let path = work_key(&path);
        validate(path)?;
        books.push(book(path, &title, thumbnail(path, img).as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select_first(next)?.is_some(),
    })
}

fn title(doc: &Node) -> ResultOf<String> {
    let selector = match PROFILE {
        "onma" => ".panel-heading",
        "readcomicsonline" => "h1.text-2xl",
        _ => ".listmanga-header, .widget-title",
    };
    Ok(doc.select_first(selector)?.ok_or(BAD)?.text())
}

fn status(text: &str) -> Option<String> {
    let value = text.trim().to_lowercase();
    [
        (DONE, "Completed"),
        (ONGOING, "Ongoing"),
        (DROPPED, "Dropped"),
    ]
    .iter()
    .find_map(|(options, label)| options.contains(&value.as_str()).then(|| label.to_string()))
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let comic = PROFILE == "readcomicsonline";
    let cover = if comic {
        "img.w-full.rounded-xl"
    } else {
        ".row img.img-responsive"
    };
    let mut details = BookDetails {
        key,
        title: title(&doc)?,
        cover_url: thumbnail(path, doc.select_first(cover)?),
        description: doc.select_first(".row .well")?.map(|el| el.text()),
        status: None,
        author: None,
        genres: vec![],
    };
    if comic {
        details.status = doc
            .select_first("div.flex.flex-wrap.gap-2 span.rounded-full")?
            .and_then(|el| status(&el.text()));
        for section in doc.select("div")? {
            if section
                .select_first(":scope > div > h3")?
                .is_some_and(|el| el.text().contains("Synopsis"))
            {
                details.description = section
                    .select_first(":scope > div > p")?
                    .map(|el| el.text());
            }
            if section
                .select_first(":scope > span")?
                .is_some_and(|el| el.text().contains("Author:"))
            {
                details.author = section.select_first(":scope > a")?.map(|el| el.text());
            }
        }
        for line in doc.select("dl div")? {
            if line.text().contains("Genres:") {
                details.genres = line.select("a")?.iter().map(Node::text).collect();
            }
        }
    } else {
        let mut label = String::new();
        for row in doc.select(".row .dl-horizontal dt, .row .dl-horizontal dd, .panel-body h3")? {
            let text = row.text();
            let value = row.select_first("div.text")?;
            if row.outer_html().starts_with("<dt") {
                label = text.to_lowercase();
                continue;
            }
            if value.is_some() {
                label = text.split(':').next().unwrap_or_default().to_lowercase();
            }
            let name = label.trim_end_matches(':').trim();
            let el = value.as_ref().unwrap_or(&row);
            if AUTHOR.contains(&name) {
                details.author = Some(el.text());
            } else if GENRES.contains(&name) {
                details.genres = el.select("a")?.iter().map(Node::text).collect();
            } else if STATUS.contains(&name) {
                details.status = status(&el.text());
            }
        }
    }
    Ok(details)
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        let name = title(&doc)?;
        let (selector, replacement) = match PROFILE {
            "readcomicsonline" => (".overflow-hidden.border-ink-600 > a", ""),
            "scanvf" => ("ul.chapters > li:not(.btn) .chapter-title-rtl", "Chapitre"),
            "anzmanga" => ("ul.chapters > li:not(.btn) .chapter-title-rtl", "Capítulo"),
            _ => ("ul.chapters > li:not(.btn) .chapter-title-rtl", "Chapter"),
        };
        for row in doc.select(selector)? {
            let (id, label) = if PROFILE == "readcomicsonline" {
                (
                    local(&row)?,
                    row.select_first(".text-brand-400")?
                        .map(|el| el.text())
                        .unwrap_or_else(|| row.text()),
                )
            } else {
                (local(&row.select_first("a")?.ok_or(BAD)?)?, row.text())
            };
            if PROFILE == "anzmanga"
                && (!id.starts_with(&format!("{path}/"))
                    || path.len() + id.len() + "/episode/".len() > 256
                    || local_path(&format!("/{id}"))? != id)
            {
                return Err(DENIED.into());
            }
            let label = label.replacen(&name, replacement, 1);
            let cleaned = match label.split_once(':') {
                Some((a, b)) if a.trim() == b.trim() => a.trim(),
                _ => label.trim(),
            };
            chapters.push(chapter(path, &id, cleaned, None)?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{id}"))?;
    let selector = if PROFILE == "readcomicsonline" {
        "#reader-all img"
    } else {
        "#all > img.img-responsive"
    };
    let mut urls = vec![];
    for img in doc.select(selector)? {
        let url = image(SITE, &src(&img).ok_or(BAD)?)?;
        // AnzManga also lists Drive files. Never substitute another host or
        // return a partial chapter when any page needs a separate grant.
        if PROFILE == "anzmanga" && origin(&url)? != SITE {
            return Err(DENIED.into());
        }
        urls.push(url);
    }
    Ok(Images::Direct(urls))
}
