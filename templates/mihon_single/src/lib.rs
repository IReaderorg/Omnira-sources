//! Language-scoped HTML single chapter catalogs.
//! Keiyoushi extensions-source 79b9d048914d src/all/{sexkomix2,hentai3},
//! Apache-2.0. See the source NOTICE files.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use std::marker::PhantomData;
pub trait Config: Default {
    fn site() -> &'static Site;
    const DIRECTORY: bool;
}
#[derive(Default)]
pub struct Single<C: Config>(PhantomData<C>);
const KOMIX: Select<'static> = Select {
    id: "language",
    label: "Language",
    options: &[
        ("English", "en"),
        ("Spanish", "es"),
        ("Portuguese", "pt"),
        ("German", "de"),
        ("Russian", "ru"),
    ],
};
const LANG: Select<'static> = Select {
    id: "language",
    label: "Language",
    options: &[
        ("All", "all"),
        ("English", "en"),
        ("Japanese", "ja"),
        ("Korean", "ko"),
        ("Chinese", "zh"),
        ("Spanish", "es"),
        ("Portuguese", "pt"),
        ("Indonesian", "id"),
        ("Javanese", "jv"),
        ("Tagalog", "tl"),
        ("Vietnamese", "vi"),
        ("Thai", "th"),
        ("Burmese", "my"),
        ("Turkish", "tr"),
        ("Russian", "ru"),
        ("Ukrainian", "uk"),
        ("Polish", "pl"),
        ("German", "de"),
        ("Italian", "it"),
        ("French", "fr"),
        ("Dutch", "nl"),
        ("Czech", "cs"),
        ("Hungarian", "hu"),
        ("Bulgarian", "bg"),
        ("Icelandic", "is"),
        ("Latin", "la"),
        ("Arabic", "ar"),
        ("Cebuano", "ceb"),
    ],
};
const ORDER: Select<'static> = Select {
    id: "sort",
    label: "Sort by",
    options: &[("Views", "prosmotr"), ("Likes", "like"), ("Date", "date")],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort by",
    options: &[
        ("Recent", ""),
        ("Popular: All Time", "popular"),
        ("Popular: Month", "popular-30d"),
        ("Popular: Week", "popular-7d"),
        ("Popular: Today", "popular-24h"),
    ],
};
const TERMS: &[(&str, &str)] = &[
    ("tag", "Tags"),
    ("male", "Male Tags"),
    ("female", "Female Tags"),
    ("series", "Series"),
    ("character", "Characters"),
    ("artist", "Artists"),
    ("group", "Groups"),
    ("languages", "Languages"),
    ("category", "Categories"),
    ("added", "Uploaded"),
    ("pages", "Pages"),
    ("offset", "Offset results by pages"),
];
fn field<'a>(f: &'a [FilterValue], id: &str) -> Option<&'a str> {
    f.iter()
        .find(|v| v.id == id)
        .map(|v| v.value.trim())
        .filter(|s| !s.is_empty())
}
fn text(id: &str, label: &str) -> FilterDef {
    FilterDef::Text {
        id: id.into(),
        label: label.into(),
    }
}
fn directory(list: &str, lang: &str, q: &str, p: u32, f: &[FilterValue]) -> ResultOf<String> {
    let sort = match list {
        "popular" => "prosmotr",
        "latest" => "date",
        _ => ORDER.selected(f)?.unwrap_or("prosmotr"),
    };
    let (path, query) = if !q.is_empty() {
        ("search", format!("&q={}", enc(q)))
    } else if let Some(v) = field(f, "category") {
        ("categories", format!("&cat={}", enc(v)))
    } else if let Some(v) = field(f, "tag") {
        ("tag_pagex", format!("&t={}", enc(v)))
    } else if let Some(v) = field(f, "studio") {
        ("studios", format!("&cat={}", enc(v)))
    } else if field(f, "best") == Some("true") {
        ("zone", "&go=best".into())
    } else {
        ("home", String::new())
    };
    Ok(format!("{path}/?lang={lang}{query}&sort={sort}&page={p}"))
}
fn doujin(list: &str, lang: &str, q: &str, p: u32, f: &[FilterValue]) -> ResultOf<String> {
    let language = LANG
        .options
        .iter()
        .find(|e| e.1 == lang)
        .ok_or(INVALID)?
        .0
        .to_lowercase();
    if list != "search" {
        let hot = list == "popular";
        if lang == "all" {
            let sort = if hot { "&sort=popular-7d" } else { "" };
            return Ok(format!("search?q=pages%3A>0{sort}&page={p}"));
        }
        let mut path = format!("language/{language}");
        if !hot || p > 1 {
            path.push_str(&format!("/{p}"));
        }
        if hot {
            path.push_str("?sort=popular-7d");
        }
        return Ok(path);
    }
    let mut terms = vec![];
    if !q.is_empty() {
        terms.push(q.replace('♀', "female").replace('♂', "male"));
    }
    if lang != "all" {
        terms.push(format!("language:{language}"));
    }
    for &(id, _) in TERMS {
        if id == "offset" || (id == "languages" && lang != "all") {
            continue;
        }
        let Some(raw) = field(f, id) else { continue };
        for item in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let neg = if item.starts_with('-') { "-" } else { "" };
            let term = item.strip_prefix('-').unwrap_or(item).to_lowercase();
            if term.is_empty() {
                continue;
            }
            terms.push(match id {
                "pages" | "added" => format!("{neg}{id}:{term}"),
                "male" | "female" => format!("{neg}tag:'{term} ({id})'"),
                "languages" => format!("{neg}language:'{term}'"),
                _ => format!("{neg}{id}:'{term}'"),
            });
        }
    }
    if terms.is_empty() {
        terms.push("pages:>0".into());
    }
    let offset = field(f, "offset").and_then(|s| s.parse().ok()).unwrap_or(0);
    Ok(format!(
        "search?q={}&page={}&sort={}",
        enc(&terms.join(" ")),
        p.checked_add(offset).ok_or(LIMIT)?,
        SORT.selected(f)?.unwrap_or("")
    ))
}
fn folder<C: Config>(lang: &str) -> String {
    if !C::DIRECTORY {
        "d/".into()
    } else if lang == "ru" {
        "comicsx/".into()
    } else {
        format!("comicsx_{lang}/")
    }
}
fn path<C: Config>(key: &str) -> ResultOf<&str> {
    let (lang, path) = key.split_once('/').ok_or(DENIED)?;
    let langs = if C::DIRECTORY { KOMIX } else { LANG };
    if !langs.options.iter().any(|v| v.1 == lang)
        || key.contains(['?', ':'])
        || key.contains("/chapter/")
    {
        return Err(DENIED.into());
    }
    safe_path(path)?;
    let slug = path
        .strip_prefix(&folder::<C>(lang))
        .ok_or(DENIED)?
        .trim_end_matches('/');
    if slug.is_empty() || (!C::DIRECTORY && !slug.bytes().all(|b| b.is_ascii_digit())) {
        return Err(DENIED.into());
    }
    Ok(path)
}
fn title<C: Config>(s: String) -> String {
    if C::DIRECTORY {
        for prefix in [
            "porn comic ",
            "comic porno ",
            "porno comic ",
            "порно комикс ",
        ] {
            if s.to_lowercase().starts_with(prefix) {
                return s[prefix.len()..].trim().into();
            }
        }
        return s;
    }
    let mut trimmed = String::new();
    let mut depth = 0usize;
    let mut parens = false;
    for c in s.chars() {
        match c {
            '[' if !parens => depth += 1,
            ']' if depth > 0 => depth -= 1,
            '(' | '{' if depth == 0 => parens = true,
            ')' | '}' if parens => parens = false,
            _ if !parens && depth == 0 => trimmed.push(c),
            _ => {}
        }
    }
    if parens || depth != 0 || trimmed.trim().is_empty() {
        s
    } else {
        trimmed.trim().into()
    }
}
fn image<C: Config>(p: &str, img: Node) -> ResultOf<String> {
    let raw = img
        .attr("data-src")
        .filter(|s| !s.is_empty())
        .or_else(|| img.attr("src"))
        .ok_or(INVALID)?;
    let url = links::absolute(C::site(), p, &raw)?;
    if C::DIRECTORY {
        return Ok(url);
    }
    let (base, file) = url.rsplit_once('/').ok_or(INVALID)?;
    C::site().image(&format!("{base}/{}", file.replace("t.", ".")))
}
fn html<C: Config>(path: &str) -> ResultOf<Node> {
    let doc = Node::parse(&get(&format!("{}/{path}", C::site().base()))?)?;
    if doc
        .select_first("input[value='Login to my account']")?
        .is_some()
    {
        return Err("source.authentication".into());
    }
    Ok(doc)
}
fn tags(doc: &Node, selector: &str) -> ResultOf<Vec<String>> {
    let mut out = vec![];
    for n in doc.select(selector)? {
        let name = n.text().replace("(female)", "♀").replace("(male)", "♂");
        if !out.iter().any(|s: &String| s.eq_ignore_ascii_case(&name)) {
            out.push(name);
        }
    }
    Ok(out)
}
fn allowed(doc: &Node) -> ResultOf<()> {
    if doc.select_first("#caution_box a[href*='/vip/']")?.is_some() {
        return Err("source.subscription".into());
    }
    Ok(())
}
mod reader;
