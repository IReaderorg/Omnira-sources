//! Static HTML readers. Each extension supplies its own routes and layout.
//! Apache-2.0, adapted from the Keiyoushi sources credited at the guest root.
use crate::{CONFIG, MODULE, SITE, reader::*, shared::*};

inputs!(
    public,
    page,
    public_link,
    link_text,
    query_arg,
    fold_latin,
    menu,
    detail_line,
    spanish_rating,
    clean,
    select,
    terms,
    at,
    route,
    shown,
    complete_index,
    times,
    gallery,
    params,
    option_fields,
    parameter,
    string,
    scalar,
    list,
);
include!("next_frames.rs");

use std::collections::BTreeSet;

#[path = "fenix.rs"]
mod fenix;
#[path = "islands.rs"]
mod islands;
#[path = "lectorxd.rs"]
mod lectorxd;
#[path = "leermangaesp.rs"]
mod leer;
#[path = "mhscans.rs"]
mod mhscans;
#[path = "mixed.rs"]
mod mixed;
#[path = "zona_org.rs"]
mod zona;

pub struct Layout {
    pub routes: [&'static str; 3],
    pub cards: [&'static str; 4],
    pub next: &'static str,
    pub prefix: &'static str,
    pub info: [&'static str; 6],
    pub chapters: [&'static str; 4],
    pub images: [&'static str; 2],
    pub filters: &'static [(&'static str, &'static str)],
    pub ascending: bool,
}

pub fn filters() -> Vec<FilterDef> {
    if MODULE == "zonatmoorgunoriginal" {
        return zona::filters();
    }
    if MODULE == "leermangaesp" {
        return leer::filters();
    }
    if MODULE == "lectorxd" {
        return lectorxd::filters();
    }
    if MODULE == "fenixproject" {
        return fenix::filters();
    }
    if MODULE == "mhscans" {
        return mhscans::filters();
    }
    option_fields(CONFIG.filters)
}

fn query_site() -> bool {
    matches!(
        MODULE,
        "yureiscan"
            | "duskoryvile"
            | "orckumangas"
            | "ragnascans"
            | "superecchi"
            | "shiraiscans"
            | "pelateam"
            | "lectorxd"
    )
}

fn reference(base: &str, raw: &str) -> ResultOf<String> {
    let raw = raw.split('#').next().ok_or(BAD)?;
    let mut path = route(base, raw)?;
    if query_site()
        && let Some((_, query)) = raw.split_once('?')
    {
        for pair in query.split('&') {
            let (name, value) = pair.split_once('=').ok_or(DENIED)?;
            clean(name)?;
            if MODULE == "superecchi" {
                clean(&value.replace('*', "-"))?;
            } else {
                clean(value)?;
            }
        }
        path.push('?');
        path.push_str(query);
    }
    Ok(path)
}

pub fn validate(path: &str) -> ResultOf<()> {
    if MODULE == "zonatmoorgunoriginal" && path.starts_with("biblioteca?") {
        return zona::identity(path).map(|_| ());
    }
    if MODULE == "leermangaesp" {
        leer::work(path)?;
    }
    if MODULE == "lectorxd" {
        lectorxd::series(path)?;
    }
    if path.contains("/episode/")
        || !path.starts_with(CONFIG.prefix)
        || path == CONFIG.prefix
        || reference(SITE, &format!("{SITE}/{path}"))? != path
    {
        return Err(DENIED.into());
    }
    Ok(())
}

fn form(url: &mut String, f: &[FilterValue]) -> ResultOf<()> {
    for input in f.iter().filter(|v| !v.value.trim().is_empty()) {
        if MODULE == "omniscientscan" || input.id.starts_with('_') {
            continue;
        }
        if MODULE == "montetai" && input.id == "options" {
            let doc = page(&format!("{SITE}/obras/"))?;
            let selects = doc.select("form.mtv-filters select")?;
            for pair in input.value.split(',') {
                let (field, value) = pair.trim().split_once('=').ok_or(BAD)?;
                let node = selects
                    .iter()
                    .find(|s| s.attr("name").as_deref() == Some(field))
                    .ok_or(BAD)?;
                let opt = node
                    .select("option")?
                    .into_iter()
                    .find(|v| v.text().trim() == value || v.attr("value").as_deref() == Some(value))
                    .ok_or(BAD)?;
                parameter(url, field, &opt.attr("value").ok_or(BAD)?);
            }
        } else if input.id.ends_with("[]")
            || MODULE == "astratoons" && matches!(input.id.as_str(), "status" | "genero")
        {
            for token in input.value.split(',') {
                parameter(url, &input.id, token.trim());
            }
        } else {
            parameter(url, &input.id, input.value.trim());
        }
    }
    Ok(())
}

fn project_parts(doc: &Node) -> ResultOf<Vec<(String, Vec<String>)>> {
    let mut parts = Vec::new();
    for module in doc.select("#project-modules > .project-module:not(.project-module-text)")? {
        let mut links = vec![];
        for img in module.select(".js-lightbox[data-src], img.grid__item-image[data-src]")? {
            let src = image(SITE, &need(&img, "@data-src")?)?;
            if !links.contains(&src) {
                links.push(src);
            }
        }
        if let Some(cover) = links.first() {
            let id = select(&module, "@data-id")?.unwrap_or_else(|| {
                cover
                    .rsplit('/')
                    .next()
                    .unwrap_or_default()
                    .split('.')
                    .next()
                    .unwrap_or_default()
                    .into()
            });
            clean(&id)?;
            parts.push((id, links));
        }
    }
    Ok(parts)
}

fn gallery_payload(doc: &Node, path: &str) -> ResultOf<Value> {
    let item = payload(doc, &["/sourceId", "/id", "/pages", "/title"])?;
    if item["id"] != path.trim_end_matches('/').rsplit('/').next().ok_or(BAD)? {
        return Err(DENIED.into());
    }
    Ok(item)
}

fn suggestions(q: &str) -> ResultOf<BookPage> {
    let mut books = vec![];
    let mut seen = BTreeSet::new();
    if q.is_empty() {
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let mut data = String::new();
    parameter(&mut data, "id", q);
    let result = form_query(
        &format!("{SITE}/ajax_pesquisar.php"),
        data.trim_start_matches('?'),
    )?;
    for option in array(&result)?.iter().take(6) {
        let value = required(option)?;
        let Some((name, kind)) = value.trim_end_matches(')').rsplit_once(" (") else {
            continue;
        };
        let slug = omnira_source_sdk::simple::encode_query_component(
            &name.replace('-', "*").replace(' ', "-"),
        );
        if kind == "capitulo" {
            let path = format!("livro.php?t={slug}-1");
            if seen.insert(path.clone()) {
                books.push(book(&path, name, None)?);
            }
        } else if matches!(kind, "tag" | "serie" | "autor" | "personagem" | "tipo") {
            let url = format!("{SITE}/{kind}.php?{kind}={slug}");
            for item in page(&url)?.select(CONFIG.cards[0])? {
                let path = reference(&url, &need(&item, CONFIG.cards[1])?)?;
                if seen.insert(path.clone()) {
                    books.push(book(
                        &path,
                        &need(&item, CONFIG.cards[2])?,
                        select(&item, CONFIG.cards[3])?.as_deref(),
                    )?);
                }
            }
        }
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

fn linked_title(input: &str, n: u32) -> ResultOf<BookPage> {
    let aliases: &[&str] = match MODULE {
        "yureiscan" => &["www.yurei-scan.fr"],
        "animebbg" => &["www.animebbg.net"],
        "melapelacomics" => &["www.melapelacomics.com"],
        "omniscientscan" => &["www.omniscan.site"],
        "tmohentaiunoriginal" => &["www.tmohentai.app"],
        "zonatmoorgunoriginal" => &["www.zonatmo.org"],
        _ => &[],
    };
    let path = public_link(input, aliases)?;
    let parts: Vec<_> = path
        .split('?')
        .next()
        .ok_or(DENIED)?
        .trim_end_matches('/')
        .split('/')
        .collect();
    let raw = path.split('?').next().ok_or(BAD)?;
    let query = || -> ResultOf<String> {
        let mut values = path
            .split_once('?')
            .into_iter()
            .flat_map(|p| p.1.split('&'))
            .filter_map(|pair| pair.strip_prefix("q="));
        let Some(value) = values.next() else {
            return Ok(String::new());
        };
        if values.next().is_some() {
            return Err(BAD.into());
        }
        if value.is_empty() {
            return Ok(String::new());
        }
        link_text(&value.replace('+', " "))
    };
    match (MODULE, parts.as_slice()) {
        ("lhentaiunoriginal", ["tag" | "artist", name, ..]) => {
            let filter = FilterValue {
                id: format!("_{}", parts[0]),
                value: clean(name)?.to_string(),
            };
            return catalog("search", "", n, &[filter]);
        }
        ("lhentaiunoriginal", ["search"]) => return catalog("search", &query()?, n, &[]),
        ("omniscientscan", ["biblioteca"]) => {
            let choices = ["tipo", "genero", "estado"]
                .into_iter()
                .filter_map(|key| {
                    Some(FilterValue {
                        id: key.into(),
                        value: query_arg(path, key)?.to_owned(),
                    })
                })
                .collect::<Vec<_>>();
            return catalog("search", &query()?, n, &choices);
        }
        ("animebbg", ["genero", name]) => {
            let start = query_arg(path, "page")
                .unwrap_or("1")
                .parse::<u32>()
                .map_err(|_| BAD)?;
            let page_no = start
                .checked_add(n - 1)
                .filter(|&v| v > 0 && v < 100000)
                .ok_or(LIMIT)?;
            let url = format!("{SITE}/genero/{name}?page={page_no}");
            return catalog_cards(
                "search",
                "",
                page_no,
                &[],
                CONFIG.routes[2],
                &url,
                page(&url)?,
            );
        }
        ("melapelacomics", ["category" | "tag", name, ..]) => {
            let suffix = if n > 1 {
                format!("page/{n}/")
            } else {
                String::new()
            };
            let url = format!("{SITE}/{}/{name}/{suffix}", parts[0]);
            return catalog_cards("popular", "", n, &[], CONFIG.routes[0], &url, page(&url)?);
        }
        _ => {}
    }
    if n != 1 {
        return Ok(BookPage {
            books: vec![],
            has_next_page: false,
        });
    }
    let key = match (MODULE, parts.as_slice()) {
        ("animebbg", ["obras", name, ..]) => {
            let (slug, id) = name.split_once('.').ok_or(BAD)?;
            if slug.is_empty() {
                return Err(BAD.into());
            }
            decimal(id)?;
            format!("obras/{name}/")
        }
        ("doujinhentai", ["manga-hentai", slug, ..]) => format!("manga-hentai/{slug}"),
        ("eternalmangas", ["series", slug, ..]) | ("lectorjpg", [_, slug, ..]) => {
            format!("series/{slug}")
        }
        ("hentaimode", [_, id, ..]) | ("lhentaiunoriginal", ["g", id, ..]) => format!("g/{id}"),
        ("mantrazscan", ["manga", _, ..]) if !raw.contains("/capitulo-") => raw.into(),
        ("leercapitulo", ["manga", _, _, ..])
        | ("plottwistnofansub" | "submanhwa", [_, _, ..])
        | ("tmohentaiunoriginal" | "zonatmoorgunoriginal", ["library", _, ..]) => raw.into(),
        ("spnmanga", ["leer", id, slug, ..]) => format!("leer/{id}/{slug}/"),
        ("omniscientscan", ["obra", slug, ..]) => format!("obra/{slug}"),
        ("orckumangas", ["ficha"]) => {
            format!("ficha?id={}", decimal(query_arg(path, "id").ok_or(BAD)?)?)
        }
        ("ragnascans", ["manga.php"] | ["manga", _, ..]) => {
            let target = if raw == "manga.php" {
                format!("manga.php?id={}", query_arg(path, "id").ok_or(BAD)?)
            } else {
                raw.into()
            };
            let doc = page(&format!("{SITE}/{target}"))?;
            let id = need(&doc, "[data-manga-id]@data-manga-id")?;
            format!("manga.php?id={}", clean(&id)?)
        }
        ("comics18", _) => raw.into(),
        ("melapelacomics", [slug]) => format!("{slug}/"),
        ("locorabiazine", [slug, ..]) => {
            let url = format!("{SITE}/{slug}");
            let doc = page(&url)?;
            if doc.select_first(CONFIG.cards[0])?.is_some() {
                return catalog_cards("popular", "", 1, &[], CONFIG.routes[0], &url, doc);
            }
            if project_parts(&doc)?.is_empty() {
                return Err(BAD.into());
            }
            slug.to_string()
        }
        ("duskoryvile", _) => format!(
            "series-page/?series_id={}",
            query_arg(path, "series_id").ok_or(BAD)?
        ),
        ("hentailek", ["manga", name]) if !path.split('?').next().ok_or(BAD)?.ends_with('/') => {
            format!("manga/{name}")
        }
        ("mangatik", [_, name, ..]) => format!("manga/{name}"),
        ("mangabab" | "mangadar", ["manga", name]) if *name != "page" => {
            path.split('?').next().ok_or(BAD)?.to_owned()
        }
        ("mhscans", ["comics", name, ..]) => format!("comics/{name}"),
        ("teamx", ["series", name, ..]) => format!("series/{name}"),
        ("visormangaunoriginal" | "fenixproject", ["manga", name, ..]) => format!("manga/{name}"),
        ("scantradunion", ["manga" | "projets", _, ..]) => {
            path.split('?').next().ok_or(BAD)?.to_owned()
        }
        ("scantradunion", ["read", name, ..] | [name]) => format!("manga/{name}/"),
        ("yureiscan", ["manga.php" | "manga" | "chapter.php" | "chapter"]) => {
            let id = if let Some(id) = query_arg(path, "id") {
                id.to_owned()
            } else {
                let local = reference(SITE, &format!("{SITE}/{path}"))?;
                let doc = page(&format!("{SITE}/{local}"))?;
                let canonical = need(&doc, "meta[property='og:url']@content")?;
                let target = public_link(&canonical, &["www.yurei-scan.fr"])?;
                query_arg(target, "id").ok_or(BAD)?.to_owned()
            };
            format!("manga.php?id={id}")
        }
        _ => return Err(DENIED.into()),
    };
    validate(&key)?;
    Ok(one_book(details(&key)?))
}

fn named_fields(doc: &Node, info: &mut BookDetails) -> ResultOf<()> {
    let mut credits = Vec::new();
    let aliases = match MODULE {
        "animebbg" => terms(doc, ".abbgFicha-heroSub span")?,
        "omniscientscan" => terms(doc, "p.fx-alt")?,
        "eternalmangas" => terms(doc, "p:has(+ h1)")?,
        "leercapitulo" => field(doc, "h1 + p.lc-muted")?
            .unwrap_or_default()
            .split(" · ")
            .map(str::to_owned)
            .collect(),
        "spnmanga" => {
            for pair in doc.select(".meta-block > div")? {
                if matches!(field(&pair, ".k")?.as_deref(), Some("Story" | "Art"))
                    && let Some(name) = field(&pair, "span:not(.k)")?
                {
                    credits.push(name);
                }
            }
            field(doc, ".detail__alt")?
                .unwrap_or_default()
                .split(" · ")
                .map(str::to_owned)
                .collect()
        }
        "submanhwa" => {
            for row in doc.select("dl")? {
                if matches!(
                    field(&row, "dt")?.as_deref(),
                    Some("Autor(es)" | "Artist(s)")
                ) {
                    credits.extend(terms(&row, "dd a")?);
                }
            }
            field(doc, ".sr-info .sr-alt")?
                .unwrap_or_default()
                .split(['|', '/', '•', ',', ';'])
                .map(str::to_owned)
                .collect()
        }
        "zonatmoorgunoriginal" => {
            credits = terms(
                doc,
                ".zt-hd__facts a[href*='filter_by=author'], .zt-hd__facts a[href*='filter_by=artist']",
            )?;
            let mut names: Vec<_> = field(doc, "p.zt-hd__alt")?
                .unwrap_or_default()
                .split("; ")
                .map(str::to_owned)
                .collect();
            names.extend(terms(
                doc,
                "details.zt-hd__alts summary span, details.zt-hd__alts li",
            )?);
            names
        }
        _ => vec![],
    };
    let mut distinct = BTreeSet::new();
    let other = aliases
        .iter()
        .map(|v| v.trim())
        .filter(|v| !v.is_empty() && *v != info.title && distinct.insert(*v))
        .collect::<Vec<_>>();
    detail_line(&mut info.description, "Otros títulos", &other.join(", "));
    match MODULE {
        "leermangaesp" => return leer::describe(doc, info),
        "lectorxd" => return lectorxd::describe(doc, info),
        "fenixproject" => return fenix::describe(doc, info),
        "mhscans" => return mhscans::describe(doc, info),
        "mangadar" => {
            if info.description.is_none() {
                info.description = field(doc, "p.text-neutral-400")?;
            }
            let text = doc.text();
            info.status = if text.contains("مستمر") {
                Some("Ongoing".into())
            } else if text.contains("مكتمل") {
                Some("Completed".into())
            } else {
                None
            };
            for row in doc.select("aside div:has(> span)")? {
                let values = row.select("span")?;
                if let [label, value, ..] = values.as_slice()
                    && (label.text().contains("المؤلف") || label.text().contains("الرسام"))
                {
                    credits.push(value.text().trim().to_string());
                }
            }
        }
        "mangabab" => {
            if info.cover_url.is_none() {
                info.cover_url =
                    cover(select(doc, "meta[property='og:image']@content")?.as_deref());
            }
            for row in doc.select("p")? {
                let label = row.text();
                if label.contains("المؤلف") {
                    credits.extend(field(&row, "span[class]")?);
                }
                if label.contains("الحالة")
                    && let Some(status) = field(&row, "span[class]")?
                {
                    info.status = if status.contains("مستمر") {
                        Some("Ongoing".into())
                    } else if status.contains("مكتمل") || status.contains("النهاية") {
                        Some("Completed".into())
                    } else if status.contains("متوقف") {
                        Some("Hiatus".into())
                    } else {
                        None
                    };
                }
            }
        }
        "teamx" => {
            for row in doc.select(".full-list-info")? {
                let Some(label) = field(&row, "small:first-child")? else {
                    continue;
                };
                let Some(value) = field(&row, "small:first-child + small")? else {
                    continue;
                };
                if label.contains("الحالة") {
                    info.status = match value.as_str() {
                        "مستمرة" => Some("Ongoing".into()),
                        "مكتمل" => Some("Completed".into()),
                        "قادم قريبًا" => Some("Upcoming".into()),
                        "متوقف" => Some("Hiatus".into()),
                        _ => None,
                    };
                } else if label.contains("الرسام") && value != "غير معروف" {
                    credits.push(value);
                }
            }
        }
        "yureiscan" => {
            if info.genres.iter().any(|v| v == "Adulte") && !crate::MATURE {
                return Err(DENIED.into());
            }
            for row in doc.select(".manga-info-list li")? {
                let Some(label) = field(&row, "strong")? else {
                    continue;
                };
                let text = row.text();
                let value = text.trim().strip_prefix(&label).unwrap_or("").trim();
                match label.trim_end_matches(':').trim() {
                    "Auteur" | "Artiste" if value != "Inconnu" => credits.push(value.to_owned()),
                    "Statut" => {
                        info.status = match value.to_lowercase().as_str() {
                            "en cours" => Some("Ongoing".into()),
                            "terminé" => Some("Completed".into()),
                            "abandonné" => Some("Dropped".into()),
                            "en pause" => Some("Hiatus".into()),
                            _ => None,
                        }
                    }
                    _ => {}
                }
            }
        }
        "visormangaunoriginal" => {
            if let Some(desc) = &info.description {
                info.description = Some(omnira_source_sdk::host::utilities::entities(desc)?);
            }
            info.genres = terms(doc, ".genres-manga-content .genre-entrada")?;
            if let Some(label) = field(doc, ".front-page-image .type-manga")? {
                info.genres.insert(0, label);
            }
        }
        _ => {}
    }
    let mut seen = BTreeSet::new();
    credits.retain(|v| !v.is_empty() && seen.insert(v.clone()));
    if !credits.is_empty() {
        info.author = Some(credits.join(", "));
    }
    Ok(())
}

pub fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    if mode == "search"
        && q.starts_with("https://")
        && matches!(
            MODULE,
            "mangabab"
                | "mangadar"
                | "teamx"
                | "visormangaunoriginal"
                | "scantradunion"
                | "yureiscan"
                | "fenixproject"
                | "mhscans"
                | "duskoryvile"
                | "hentailek"
                | "mangatik"
                | "animebbg"
                | "comics18"
                | "doujinhentai"
                | "eternalmangas"
                | "hentaimode"
                | "lectorjpg"
                | "leercapitulo"
                | "lhentaiunoriginal"
                | "locorabiazine"
                | "mantrazscan"
                | "melapelacomics"
                | "omniscientscan"
                | "orckumangas"
                | "plottwistnofansub"
                | "ragnascans"
                | "spnmanga"
                | "submanhwa"
                | "tmohentaiunoriginal"
                | "zonatmoorgunoriginal"
        )
    {
        return linked_title(q, n);
    }
    if MODULE == "zonatmoorgunoriginal" {
        if mode == "latest" {
            return zona::latest(n);
        }
        return zona::library(q, n, if mode == "popular" { &[] } else { f });
    }
    if MODULE == "lectorxd" {
        return lectorxd::catalog(mode, q, n, f);
    }
    if matches!(MODULE, "leermangaesp" | "lectorjpg") {
        return mixed::catalog(mode, q, n, f);
    }
    let tpl = CONFIG.routes[match mode {
        "popular" => 0,
        "latest" => 1,
        _ => 2,
    }];
    if tpl.is_empty() {
        return Err(UNSUPPORTED.into());
    }
    if n != 1
        && !tpl.contains("{page")
        && !matches!(
            MODULE,
            "dassouscan"
                | "montetai"
                | "hentaifusion"
                | "teamx"
                | "mangabab"
                | "hentaifantasy"
                | "mundohentai"
                | "shiraiscans"
                | "lhentaiunoriginal"
        )
    {
        return Ok(BookPage {
            books: vec![],
            has_next_page: false,
        });
    }
    let mut url =
        format!("{SITE}{}", params(tpl, n, q)).replace("{offset15}", &((n - 1) * 15).to_string());
    if MODULE == "mangakawaii" && mode == "search" && q.is_empty() {
        url = format!("{SITE}/mangas?page={n}");
    }
    if MODULE == "animebbg" && mode == "search" && filter_text(f, "order").is_empty() {
        parameter(&mut url, "order", "follows");
    }
    if MODULE == "plottwistnofansub" && mode == "search" && q.is_empty() {
        url = format!(
            "{SITE}{}",
            params("/biblioteca3/{paged}?m_orderby=views3", n, q)
        );
    }
    if MODULE == "muitohentai" && mode != "search" && n == 1 {
        url = format!("{SITE}/mangas/");
    }
    if MODULE == "lhentaiunoriginal" {
        let mut path = match mode {
            "popular" => "popular",
            "latest" => "new",
            _ => "browse",
        }
        .to_string();
        if mode == "search" {
            if !q.is_empty() {
                path = "search".into();
            } else {
                let tag = filter_text(f, "_tag");
                let artist = filter_text(f, "_artist");
                let category = filter_text(f, "_kind");
                if !tag.is_empty() {
                    path = format!("tag/{}", clean(tag)?);
                } else if !artist.is_empty() {
                    path = format!("artist/{}", clean(artist)?);
                } else if matches!(
                    category,
                    "manga" | "doujinshi" | "western" | "image-set" | "game-cg" | "artist-cg"
                ) {
                    path = category.into();
                }
            }
        }
        url = format!("{SITE}/{path}");
        if n > 1 {
            url.push_str(&format!("/page/{n}"));
        }
        if path == "search" {
            parameter(&mut url, "q", q);
            parameter(&mut url, "lang", "es");
        }
    }
    if MODULE == "shiraiscans" && mode != "latest" && filter_text(f, "genero").is_empty() {
        parameter(&mut url, "genero", "todos");
    }
    if mode == "search" {
        let category = filter_text(f, "_category");
        if !category.is_empty() && (q.is_empty() || MODULE == "brasilhentai") {
            let slug = clean(category)?;
            let paging = params("{paged}", n, "");
            url = match MODULE {
                "horahentai" => format!("{SITE}/category/{slug}/{paging}"),
                "hqdesexo" if n == 1 => format!("{SITE}/categoria/{slug}/"),
                "hqdesexo" => format!("{SITE}/categoria/{slug}/{n}/"),
                "brasilhentai" => format!("{SITE}/category/{slug}/page/{n}/"),
                "hentaiyaoi" | "superhq" | "hentaifusion" => {
                    format!("{SITE}/category/{slug}/{paging}")
                }
                _ => return Err(BAD.into()),
            };
        }
        if MODULE == "hentaifusion" && n > 1 && category.is_empty() {
            parameter(&mut url, "paged", &n.to_string());
        }
        if matches!(MODULE, "horahentai" | "mundohentai") && q.is_empty() {
            let tag = filter_text(f, "_tag");
            let paging = params("{paged}", n, "");
            if !tag.is_empty() {
                url = format!("{SITE}/tag/{}/{paging}", clean(tag)?);
            } else if category.is_empty() {
                url = format!("{SITE}{}", params(CONFIG.routes[0], n, q));
            }
        }
        if MODULE == "hqdesexo" && q.is_empty() && category.is_empty() {
            url = if n == 1 {
                format!("{SITE}/")
            } else {
                format!("{SITE}/{n}/")
            };
        }
        if MODULE == "hentaicomics" && q.is_empty() {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        if MODULE == "fenixproject" && q.is_empty() {
            url = fenix::listing(f, n)?;
        }
        if MODULE == "exhentainetbr" && q.is_empty() && !filter_text(f, "letra").is_empty() {
            url = format!("{SITE}/lista-de-mangas");
        }
        if MODULE == "pointzerotoons" && filter_text(f, "order").is_empty() {
            parameter(&mut url, "order", "popular");
        }
        if MODULE == "montetai" && !q.is_empty() {
            parameter(&mut url, "s", q);
        }
        if MODULE == "spnmanga" && filter_text(f, "sort").is_empty() {
            parameter(&mut url, "sort", "popular");
        }
        if MODULE == "superecchi" {
            return suggestions(q);
        }
        if MODULE == "locorabiazine" {
            let gallery = filter_text(f, "_gallery");
            if matches!(
                gallery,
                "work" | "completas" | "viernes-a-capa-y-espada" | "manga"
            ) {
                url = format!("{SITE}/{gallery}");
            }
        }
        if MODULE == "hentaimode" && q.chars().count() < 3 {
            return Err(BAD.into());
        }
        if MODULE == "visormangaunoriginal" && q.is_empty() {
            let genre = filter_text(f, "_genre");
            url = if genre.is_empty() {
                format!("{SITE}/biblioteca?page={n}")
            } else {
                format!("{SITE}/genero/{}?page={n}", clean(genre)?)
            };
        }
        if MODULE == "mangadar" && !q.is_empty() {
            let mut request = format!("{SITE}/wp-admin/admin-ajax.php?action=mangaverse_search");
            parameter(&mut request, "q", q);
            let result = xhr_json(&request)?;
            if result["success"] != true {
                return Err(BAD.into());
            }
            let mut books = vec![];
            for item in array(&result["data"])? {
                let path = route(&request, required(&item["url"])?)?;
                validate(&path)?;
                books.push(book(
                    &path,
                    required(&item["title"])?,
                    item["cover"].as_str(),
                )?);
            }
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
        if MODULE == "hentaikai" {
            let kind = filter_text(f, "_type");
            url = if kind.is_empty() {
                SITE.to_string()
            } else {
                format!("{SITE}/{}", clean(kind)?)
            };
            if !q.is_empty() {
                parameter(&mut url, "s", q);
            }
        }
        if MODULE == "teamx" && q.is_empty() {
            url = format!("{SITE}/series");
        }
        if MODULE == "hentailek" && q.is_empty() {
            url = format!("{SITE}/library?page={n}");
            if filter_text(f, "sort").is_empty() {
                parameter(&mut url, "sort", "latest");
            }
        }
        if MODULE == "mhscans" {
            url = mhscans::search(q, n, f)?;
        } else if MODULE != "fenixproject"
            && (q.is_empty() || !matches!(MODULE, "teamx" | "hentailek"))
        {
            form(&mut url, f)?;
        }
    }
    if MODULE == "montetai" {
        parameter(&mut url, "mt_page", &n.to_string());
    }
    if matches!(MODULE, "teamx" | "mangabab") && n > 1 {
        parameter(&mut url, "page", &n.to_string());
    }
    if MODULE == "dassouscan" && n > 1 {
        parameter(&mut url, "page", &n.to_string());
    }
    if MODULE == "hentaifusion" || MODULE == "superhq" {
        if let Some((path, query)) = url.split_once('?') {
            if path.ends_with('/') && path.contains("/page/") {
                url = format!("{}?{query}", path.trim_end_matches('/'));
            }
        } else if url.ends_with('/') && url.contains("/page/") {
            url.pop();
        }
    }
    if MODULE == "enchiladascan" {
        let data = json(&url)?;
        let mut books = vec![];
        for item in array(&data["items"])? {
            let name = required(&item["title"])?;
            if !name.to_lowercase().contains(&q.to_lowercase()) {
                continue;
            }
            let path = route(&url, required(&item["post_url"])?)?;
            let art = string(&item["portada"]).map(|v| format!("{SITE}{v}"));
            books.push(book(&path, name, art.as_deref())?);
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    if MODULE == "revistasequadrinhos" {
        let (before, after) = url.split_once('?').unwrap_or((&url, ""));
        let mut route = before.trim_end_matches('/').to_string();
        if !after.is_empty() {
            route.push('?');
            route.push_str(after);
        }
        url = route;
    }
    if MODULE == "hqdesexo" && mode == "latest" && n == 1 {
        url = format!("{SITE}/");
    }
    if MODULE == "mundohentai" && n > 1 && url.ends_with('/') {
        url.pop();
    }
    if MODULE == "horahentai"
        && mode == "search"
        && q.is_empty()
        && filter_text(f, "_tag").is_empty()
        && filter_text(f, "_category").is_empty()
    {
        url = format!("{SITE}/{}", params("{paged}", n, q));
    }
    if MODULE == "quadrinhosdesexo"
        || MODULE == "lapkzone" && mode != "popular"
        || MODULE == "pandasuki" && mode != "latest"
    {
        return posts(url, q, f, n);
    }
    let doc = if MODULE == "hentaifantasy" && mode == "search" {
        let tags = filter_text(f, "_tags");
        let mut body = String::new();
        if tags.is_empty() {
            if q.chars().count() < 3 {
                return Err(BAD.into());
            }
            parameter(&mut body, "search", q);
        } else {
            url = format!("{SITE}/search_tags");
            for pair in tags.split(',') {
                let (id, slug) = pair.trim().split_once('=').ok_or(BAD)?;
                parameter(&mut body, "tag[]", decimal(id)?);
                if !tags.contains(',') {
                    url = format!("{SITE}/tag/{}/{n}", clean(slug)?);
                }
            }
        }
        public(form_document(&url, body.trim_start_matches('?'))?)?
    } else {
        page(&url)?
    };
    catalog_cards(mode, q, n, f, tpl, &url, doc)
}

fn catalog_cards(
    mode: &str,
    q: &str,
    n: u32,
    f: &[FilterValue],
    tpl: &str,
    url: &str,
    doc: Node,
) -> ResultOf<BookPage> {
    let [mut rows, mut link, mut title, mut cover_rule] = CONFIG.cards;
    if MODULE == "submanhwa" && mode != "popular" {
        [rows, link, title, cover_rule] = if mode == "latest" {
            ["a.up-card", "@href", "div.up-title", "img@data-src|src"]
        } else {
            ["a.lib-card", "@href", ".lib-title", "img@src"]
        };
    }
    if MODULE == "muitohentai" && mode == "latest" {
        [rows, link, title, cover_rule] = [
            "ul.lancamento-cap2 > li",
            "a@href",
            "h2",
            "div.capaMangaHentai img@src",
        ];
    }
    if MODULE == "shiraiscans" && mode == "latest" {
        [rows, link, title, cover_rule] = [
            "section.atualizacoes .manga-card, section#secao-atualizacoes .manga-card",
            "@onclick",
            ".manga-title",
            ".manga-cover@src",
        ];
    }
    if MODULE == "leercapitulo" && mode == "popular" {
        [rows, link, title, cover_rule] = [
            ".lc-slide",
            "a.lc-slide-name@href",
            "a.lc-slide-name",
            "img@src",
        ];
    }
    if MODULE == "leercapitulo" && mode == "latest" {
        [rows, link, title, cover_rule] = [
            "article.lc-release",
            "a.lc-release-title@href",
            "a.lc-release-title",
            "img@src",
        ];
    }
    if MODULE == "visormangaunoriginal" && mode == "latest" {
        rows = ".last-chapters-content .image-post > a[href*='/leer/']";
    }
    if MODULE == "orckumangas" && mode == "latest" {
        rows = "#latestGrid div.reveal a[href*='ficha?id=']";
        title = "span.line-clamp-2";
    }
    if MODULE == "yureiscan" && mode == "latest" {
        rows = "a.sortie-item";
        title = ".sortie-title";
    }
    if MODULE == "bakai" && mode == "latest" {
        [rows, link, title, cover_rule] = [
            "article.ipsCmsEntries__item",
            ".ipsCmsEntries__header h2 > a@href",
            ".ipsCmsEntries__header h2 > a",
            ".ipsCmsEntries__thumb img@src",
        ];
    }
    if MODULE == "bakai" && mode == "search" {
        [rows, link, title, cover_rule] = [
            "li.ipsStreamItem",
            ".ipsStreamItem__title a@href",
            ".ipsStreamItem__title a",
            ".ipsStreamItem__content-thumb img@src",
        ];
    }
    if MODULE == "scantradunion" && mode == "latest" {
        [rows, link, title, cover_rule] = [
            ".dernieresmaj .colonne",
            "a.text-truncate@href",
            "a.text-truncate",
            "img.attachment-thumbnail@src",
        ];
    }
    if MODULE == "scantradunion" && mode == "search" {
        [rows, link, title, cover_rule] = [
            "article.post-outer",
            "a.index-post-header-a@href",
            "a.index-post-header-a",
            "img.wp-post-image@src",
        ];
    }
    if MODULE == "hentaifantasy" && doc.select_first("article.element")?.is_none() {
        [rows, link, title, cover_rule] = [
            "div.group",
            "div.title > a@href",
            "div.title > a@title",
            "img.preview@src",
        ];
    }
    if MODULE == "teamx" && mode == "latest" {
        [rows, link, title, cover_rule] = [
            "div.last-chapter div.box",
            "div.info a@href",
            "div.info a h3",
            "div.imgu img@src",
        ];
    }
    if MODULE == "teamx" && mode == "search" && !q.is_empty() {
        [rows, link, title, cover_rule] = ["div.tx-grid a.tx-card", "@href", "h3", "img@src"];
    }
    if MODULE == "arabshentai" && mode == "search" {
        [rows, link, title, cover_rule] = [
            ".search-page .result-item article",
            ".details .title a@href",
            ".details .title",
            ".image .thumbnail a img@src",
        ];
    }
    if MODULE == "furyosquad" && mode == "latest" {
        rows = "table.table-striped tr";
        link = "span.fs-comic-title a@href";
        cover_rule = "img.fs-chap-img@src";
    }
    if MODULE == "eternalmangas" && mode == "popular" {
        rows = "a.em-popular-card";
    }
    if MODULE == "hentaidatia" && mode == "popular" {
        let mut found = None;
        for block in doc.select(".lista")? {
            if field(&block, "h2")?.is_some_and(|v| v.contains("Populares")) {
                found = Some(block);
                break;
            }
        }
        let block = found.ok_or(BAD)?;
        let mut books = vec![];
        for card in block.select(".thumb-conteudo > a[href]")? {
            let path = href(&card)?;
            let art = select(&card, cover_rule)?;
            books.push(book(&path, &need(&card, title)?, art.as_deref())?);
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    if MODULE == "exhentainetbr" && mode == "search" && filter_text(f, "letra").is_empty() {
        rows = ".post article.itemP";
    }
    let mut nodes = doc.select(rows)?;
    let row_count = nodes.len();
    if MODULE == "chaostrad" && mode == "latest" {
        nodes.sort_by_key(|v| {
            std::cmp::Reverse(
                v.attr("data-date")
                    .and_then(|v| v.parse::<i64>().ok())
                    .unwrap_or(0),
            )
        });
    }
    if MODULE == "omniscientscan" {
        let order = match mode {
            "popular" => "visits",
            "latest" => "recent",
            _ => filter_text(f, "_sort"),
        };
        let metric =
            |v: &Node, key: &str| v.attr(key).and_then(|n| n.parse::<i64>().ok()).unwrap_or(0);
        match order {
            "az" | "za" => {
                nodes.sort_by_key(|v| v.attr("data-title").unwrap_or_default().to_lowercase());
                if order == "za" {
                    nodes.reverse();
                }
            }
            _ => nodes.sort_by_key(|v| {
                std::cmp::Reverse((
                    metric(
                        v,
                        match order {
                            "visits" => "data-visits",
                            "chapters" => "data-caps",
                            _ => "data-ts",
                        },
                    ),
                    metric(v, "data-ts"),
                ))
            }),
        }
        nodes.retain(|v| {
            f.iter().all(|entry| match entry.id.as_str() {
                "_sort" => true,
                _ if entry.value.is_empty() => true,
                "genero" => v
                    .attr("data-genres")
                    .is_some_and(|s| s.contains(&format!("|{}|", entry.value))),
                key => v.attr(&format!("data-{key}")).as_ref() == Some(&entry.value),
            })
        });
    }
    let mut seen = BTreeSet::new();
    let mut books = Vec::new();
    for node in nodes {
        if !shown(&node)? {
            continue;
        }
        if MODULE == "hentaikai" && node.select_first("div.box-info-serie")?.is_none() {
            continue;
        }
        if MODULE == "bakai"
            && mode == "search"
            && node
                .select_first(".ipsStreamItem__header[data-ips-hook=itemHeader]")?
                .is_none()
        {
            continue;
        }
        if MODULE == "mundohentai" && node.text().contains("Tufos") {
            continue;
        }
        let Some(href) = select(&node, link)? else {
            continue;
        };
        if MODULE == "arabshentai" && node.select_first(".tvshows")?.is_some() {
            continue;
        }
        if MODULE == "eternalmangas"
            && field(&node, ".em-series-type-badge")?.as_deref() == Some("Novela")
        {
            continue;
        }
        if MODULE == "mhscans"
            && field(&node, "div.comic-cover ~ span")?.is_some_and(|v| v.contains("Novel"))
        {
            continue;
        }
        if MODULE == "bryaoi" && node.text().contains("(Novel)") {
            continue;
        }
        let title = match select(&node, title)? {
            Some(name) => name,
            None if MODULE == "mangakawaii" => need(&node, "img@alt")?,
            None if MODULE == "plottwistnofansub" => need(&node, "figcaption")?,
            None if MODULE == "hentaifusion" => need(&node, "span.thumb-titulo")?,
            None if MODULE == "hentaicomics" => need(&node, "h2.link")?,
            None if MODULE == "mangadar" => match select(&node, "h3, h4, .font-semibold")? {
                Some(s) => s,
                None => continue,
            },
            None if MODULE == "hentaikai" => need(&node, "img@alt")?,
            None if MODULE == "ikuhentai" => need(&node, "div.item-thumb > a, div.tab-thumb > a")?,
            None if MODULE == "mangabab" => need(&node, "img@alt")?,
            None if MODULE == "fenixproject" => need(&node, "img@alt")?,
            None => continue,
        };
        if mode == "search"
            && !tpl.contains("{query}")
            && !matches!(MODULE, "montetai" | "hentaifusion" | "hentaifantasy")
            && !title.to_lowercase().contains(&q.to_lowercase())
        {
            continue;
        }
        let href = if MODULE == "shiraiscans" {
            let Some((_, tail)) = href.split_once("href='") else {
                continue;
            };
            format!(
                "/{}",
                tail.split_once("'").ok_or(BAD)?.0.trim_start_matches('/')
            )
        } else {
            href
        };
        let mut path = match reference(url, &href) {
            Err(_)
                if matches!(
                    MODULE,
                    "hentaidatia" | "hentaiyaoi" | "superhentai" | "superhq"
                ) =>
            {
                continue;
            }
            result => result?,
        };
        if MODULE == "visormangaunoriginal" && mode == "latest" {
            let slug = path.trim_end_matches('/').rsplit('/').next().ok_or(BAD)?;
            let Some((slug, number)) = slug.rsplit_once('-') else {
                continue;
            };
            if number.parse::<f64>().is_err() {
                continue;
            }
            path = format!("manga/{slug}");
        }
        if MODULE == "yureiscan" || MODULE == "duskoryvile" {
            let field = if MODULE == "yureiscan" {
                "id="
            } else {
                "series_id="
            };
            let Some(key) = path
                .split_once('?')
                .and_then(|(_, s)| s.split('&').find_map(|v| v.strip_prefix(field)))
            else {
                continue;
            };
            path = format!("{}{key}", CONFIG.prefix);
        }
        if MODULE == "astratoons" {
            let mut segments = path.trim_end_matches('/').split('/');
            let first = segments.next().ok_or(BAD)?;
            path = format!(
                "{}/",
                if first == "manga" {
                    segments.next().ok_or(BAD)?
                } else {
                    first
                }
            );
        }
        if matches!(MODULE, "hentailek" | "mangadar")
            && path.trim_end_matches('/').split('/').count() != 2
        {
            continue;
        }
        if !path.starts_with(CONFIG.prefix) || !seen.insert(path.clone()) {
            continue;
        }
        validate(&path)?;
        let art = select(&node, cover_rule)?.and_then(|v| {
            if MODULE == "scantradunion" && mode == "popular" {
                let link = v.split_once("background:url('")?.1.split_once("'")?.0;
                at(url, link).ok()
            } else {
                at(url, &v).ok()
            }
        });
        if MODULE == "pelateam" && !title.to_lowercase().contains(&q.trim().to_lowercase()) {
            continue;
        }
        books.push(book(&path, &title, art.as_deref())?);
    }
    let has_next_page = match MODULE {
        "mangakawaii" => doc
            .select(CONFIG.next)?
            .iter()
            .filter_map(|item| item.attr("href"))
            .any(|v| {
                v.split(['?', '&', '#'])
                    .any(|part| part == format!("page={}", n + 1))
            }),
        "muitohentai" => {
            mode != "search"
                && field(&doc, "#paginacao a:last-child")?.is_some_and(|s| s.contains('»'))
        }
        "shiraiscans" => mode != "latest" && row_count == 15,
        "leercapitulo" if mode != "search" => false,
        "visormangaunoriginal" | "orckumangas" if mode == "latest" => false,
        "ragnascans" => doc
            .select(".mod-pg-btn")?
            .iter()
            .any(|v| v.text().contains("Sig")),
        "bakai" if mode == "popular" => false,
        "hentaikai" if mode == "search" => false,
        "hentaikai" => {
            let kind = if mode == "popular" {
                "mangas-hentai"
            } else {
                "hentais"
            };
            doc.select_first(&format!("a[href*='/{kind}/page/{}/']", n + 1))?
                .is_some()
        }
        "hentaifantasy" => doc
            .select("div.next > a.gbutton")?
            .iter()
            .any(|a| a.text().contains('»')),
        "mangabab" => doc
            .select("a[href*='page=']")?
            .iter()
            .any(|a| a.text().trim() == "›"),
        "teamx" if mode == "search" && !q.is_empty() => doc
            .select_first(".tx-pager > a.tx-pager-btn:last-child")?
            .is_some(),
        "arabshentai" if mode == "search" => {
            doc.select_first(".pagination span.current + a")?.is_some()
        }
        "hentaifusion" => doc
            .select("a")?
            .iter()
            .any(|a| a.text().contains("Próxima página")),
        "blitztoons" => doc
            .select("nav.pager a")?
            .iter()
            .any(|a| a.text().contains("Próxima")),
        "hentaicomics" if mode == "popular" => false,
        "mangatik" => doc
            .select("a.btn[href^='?page=']")?
            .iter()
            .any(|a| a.text().contains("التالي")),
        "dassouscan" => doc
            .select("a.dsc-cat__pager-btn[href]")?
            .iter()
            .any(|a| a.text().contains("Suivant")),
        _ if CONFIG.next.is_empty() => false,
        _ => doc
            .select_first(&CONFIG.next.replace("{next}", &(n + 1).to_string()))?
            .is_some(),
    };
    Ok(BookPage {
        books,
        has_next_page,
    })
}

fn posts(mut url: String, q: &str, filters: &[FilterValue], n: u32) -> ResultOf<BookPage> {
    let panda = MODULE == "pandasuki";
    let count = if panda { 20 } else { 40 };
    let mut pinned = BTreeSet::new();
    if MODULE == "lapkzone" && n == 1 {
        let sticky = xhr_json(&format!(
            "{SITE}/wp-json/wp/v2/posts?page=1&per_page=40&sticky=true&_fields=slug,title,yoast_head_json.og_image"
        ))?;
        for row in array(&sticky)? {
            pinned.insert(scalar(&row["slug"])?);
        }
    }
    if panda {
        if filter_text(filters, "orderby").is_empty() {
            parameter(&mut url, "orderby", "post_views");
        }
        parameter(
            &mut url,
            "order",
            if filter_text(filters, "orderby") == "title" {
                "asc"
            } else {
                "desc"
            },
        );
        if !filter_text(filters, "genero[terms]").is_empty() {
            parameter(&mut url, "genero[operator]", "AND");
        }
        url.push_str(
            "&_embed=wp:featuredmedia&_fields=slug,title,_links.wp:featuredmedia,_embedded",
        );
    } else {
        if !q.is_empty() {
            parameter(&mut url, "orderby", "relevance");
        } else if MODULE == "quadrinhosdesexo" {
            parameter(&mut url, "orderby", "modified");
        }
        if !filter_text(filters, "categories[terms]").is_empty() {
            parameter(&mut url, "categories[operator]", "AND");
        }
        url.push_str(if MODULE == "lapkzone" {
            "&_fields=slug,title,yoast_head_json.og_image"
        } else {
            "&_fields=slug,link,title,yoast_head_json.og_image"
        });
    }
    if !q.is_empty() {
        parameter(&mut url, "search", q);
    }
    let data = xhr_json(&url)?;
    let entries = array(&data)?;
    let mut books = vec![];
    for row in entries {
        let slug = clean(required(&row["slug"])?)?;
        if pinned.contains(slug) {
            continue;
        }
        if MODULE == "quadrinhosdesexo" && route(SITE, required(&row["link"])?).is_err() {
            continue;
        }
        let path = format!("{}{slug}/", CONFIG.prefix);
        let art = if panda {
            &row["_embedded"]["wp:featuredmedia"][0]["source_url"]
        } else {
            &row["yoast_head_json"]["og_image"][0]["url"]
        };
        let title = Node::parse(required(&row["title"]["rendered"])?)?.text();
        books.push(book(&path, &title, art.as_str())?);
    }
    Ok(BookPage {
        books,
        has_next_page: entries.len() == count,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let url = format!("{SITE}/{path}");
    let doc = if MODULE == "zonatmoorgunoriginal" && path.starts_with("biblioteca?") {
        zona::document_for(path)?
    } else {
        page(&url)?
    };
    if MODULE == "comics18" && doc.select_first(".entry-content p > img")?.is_none() {
        return Err(BAD.into());
    }
    if MODULE == "melapelacomics" && doc.select_first(".c-blog-post")?.is_none() {
        return Err(BAD.into());
    }
    let [title, poster, description, author, status, genre] = CONFIG.info;
    if MODULE == "lhentaiunoriginal" {
        let data = gallery_payload(&doc, path)?;
        return Ok(BookDetails {
            key: url,
            title: scalar(&data["title"])?,
            author: string(&data["author"]).filter(|s| s != "Artista desconocido"),
            cover_url: cover(data["coverUrl"].as_str()),
            genres: list(&data["genres"], ""),
            status: string(&data["status"]),
            description: field(&doc, ".detail-alternate")?,
        });
    }
    if MODULE == "mangatik" {
        let data: Value = serde_json::from_str(&need(&doc, "script[type='application/ld+json']")?)
            .map_err(|_| BAD)?;
        let status = terms(&doc, "span.badge")?
            .into_iter()
            .find_map(|v| match v.as_str() {
                "مستمر" => Some("Ongoing".into()),
                "مكتمل" => Some("Completed".into()),
                "متوقف" => Some("Hiatus".into()),
                _ => None,
            });
        return Ok(BookDetails {
            key: url,
            title: scalar(&data["name"])?,
            author: string(&data["author"]["name"])
                .filter(|v| !matches!(v.to_lowercase().as_str(), "unknown" | "updating")),
            description: string(&data["description"]),
            status,
            genres: list(&data["genre"], ""),
            cover_url: cover(data["image"]["url"].as_str()),
        });
    }
    let art = if MODULE == "lectorjpg" {
        select(&doc, "div.bg_main.bg-cover@style")?.and_then(|s| {
            let raw = s
                .split_once("url(")?
                .1
                .split_once(')')?
                .0
                .trim()
                .trim_matches(['\'', '"']);
            at(&url, raw).ok()
        })
    } else {
        select(&doc, poster)?.and_then(|s| at(&url, &s).ok())
    };
    let state = select(&doc, status)?;
    let status = match state.as_deref() {
        Some("Em andamento") => Some("Ongoing".into()),
        Some("Concluída") => Some("Completed".into()),
        Some("Cancelada") => Some("Cancelled".into()),
        Some("Em pausa" | "Hiato") => Some("Hiatus".into()),
        _ => state,
    };
    let mut info = BookDetails {
        key: url,
        title: need(&doc, title)?,
        author: select(&doc, author)?,
        cover_url: cover(art.as_deref()),
        description: select(&doc, description)?,
        genres: terms(&doc, genre)?,
        status,
    };
    named_fields(&doc, &mut info)?;
    Ok(info)
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if MODULE == "zonatmoorgunoriginal" && path.starts_with("biblioteca?") {
        if n != 1 {
            return Err("source.removed".into());
        }
        return islands::parts(path, &zona::document_for(path)?);
    }
    if MODULE == "leermangaesp" {
        return leer::index(path, n);
    }
    if matches!(
        MODULE,
        "mhscans" | "submanhwa" | "animebbg" | "orckumangas" | "plottwistnofansub" | "teamx"
    ) {
        return complete_index(path, n, index_page);
    }
    index_page(path, n)
}

fn index_page(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let [row, link, name, date] = CONFIG.chapters;
    let mut url = format!("{SITE}/{path}");
    if n > 1 {
        if !matches!(
            MODULE,
            "mangakawaii"
                | "animebbg"
                | "submanhwa"
                | "plottwistnofansub"
                | "montetai"
                | "mhscans"
                | "teamx"
                | "astratoons"
                | "solarisscans"
                | "orckumangas"
        ) {
            return Err("source.removed".into());
        }
        if matches!(MODULE, "teamx" | "astratoons" | "orckumangas") {
            parameter(&mut url, "page", &n.to_string());
        }
        if MODULE == "montetai" {
            parameter(&mut url, "mt_chapter_page", &n.to_string());
        }
    }
    if MODULE == "mhscans" {
        url = format!("{}/chapters?page={n}", url.trim_end_matches('/'));
    }
    let (doc, response_header) = if MODULE == "ikuhentai" {
        (
            form_document(&format!("{}/ajax/chapters/", url.trim_end_matches('/')), "")?,
            None,
        )
    } else {
        document_header(
            &url,
            if MODULE == "mhscans" {
                "x-pages"
            } else {
                "date"
            },
        )?
    };
    if matches!(MODULE, "lectorxd" | "zonatmoorgunoriginal") {
        return islands::parts(path, &public(doc)?);
    }
    if MODULE == "fenixproject" {
        return fenix::index(path, &public(doc)?, &url);
    }
    let (mut doc, mut solar_next) = mixed::extras(public(doc)?, &url, n)?;
    if MODULE == "solarisscans" {
        if let Some(start) = select(&doc, "[data-next-chapters]@data-next-chapters")?
            .and_then(|v| v.parse::<u32>().ok())
            .filter(|&v| v > 1)
        {
            solar_next = true;
            if n > 1 {
                let work = need(&doc, "[data-work-id]@data-work-id")?;
                let num = start.checked_add(n - 2).ok_or(LIMIT)?;
                let response = json(&format!(
                    "{SITE}/wp-json/solaris/v2/works/{}/chapters/render?q=&order=desc&page={num}",
                    decimal(&work)?
                ))?;
                doc = public(Node::parse(required(&response["html"])?)?)?;
                solar_next = response["pages"]
                    .as_u64()
                    .is_some_and(|pages| pages > u64::from(num));
            }
        } else if n > 1 {
            return Err(BAD.into());
        }
    }
    let mut chapters = Vec::new();
    let mut dates = Vec::new();
    let mut seen = BTreeSet::new();
    if MODULE == "locorabiazine" {
        for (i, (id, _)) in project_parts(&doc)?.into_iter().enumerate() {
            let mut entry = chapter(path, &id, &format!("Parte {}", i + 1), Some((i + 1) as f32))?;
            entry.date_upload = id
                .strip_prefix('m')
                .and_then(|s| s.get(..8))
                .and_then(|v| i64::from_str_radix(v, 16).ok())
                .map(|v| v * 1000);
            chapters.push(entry);
        }
    } else if MODULE == "lhentaiunoriginal" {
        gallery_payload(&doc, path)?;
        chapters.push(chapter(path, path, "Galería", None)?);
    } else if MODULE == "mangadar" {
        for container in doc.select("div[x-data]")? {
            let attr = container.attr("x-data").ok_or(BAD)?;
            let Some((_, tail)) = attr.split_once("rows:") else {
                continue;
            };
            let Some(start) = tail.find('[') else {
                continue;
            };
            let rows = serde_json::Deserializer::from_str(&tail[start..])
                .into_iter::<Value>()
                .next()
                .ok_or(BAD)?
                .map_err(|_| BAD)?;
            for item in array(&rows)? {
                let label = scalar(&item[1])?;
                let path_id = route(&url, required(&item[2])?)?;
                let mut entry = chapter(
                    path,
                    &path_id,
                    &format!("الفصل {label}"),
                    label.parse().ok(),
                )?;
                entry.date_upload = string(&item[3])
                    .and_then(|s| s.parse::<i64>().ok())
                    .and_then(|t| t.checked_mul(1000));
                chapters.push(entry);
            }
            break;
        }
    } else if MODULE == "eternalmangas" {
        let data: Value =
            serde_json::from_str(&need(&doc, "script#em-v2-payload")?).map_err(|_| BAD)?;
        for item in array(&data["content"]["chapters"])? {
            let relative = route(&url, required(&item["url"]["url"])?)?;
            chapters.push(chapter(path, &relative, required(&item["title"])?, None)?);
            dates.push(string(&item["published_at"]).unwrap_or_default());
        }
    } else if matches!(MODULE, "horahentai" | "mundohentai") {
        let hora = MODULE == "horahentai";
        let stamp = select(&doc, date)?.unwrap_or_default();
        let groups = doc.select(row)?;
        if groups.is_empty() {
            need(&doc, CONFIG.info[0])?;
            chapters.push(chapter(path, path, "Capítulo", None)?);
            dates.push(stamp.clone());
        }
        for group in groups {
            let Some(key) = select(&group, link)? else {
                continue;
            };
            let num = decimal(if hora {
                key.strip_prefix("galeria-").ok_or(BAD)?
            } else {
                &key
            })?;
            let mut label = if hora {
                select(&group, ".galeriaTabCapitulo")?.unwrap_or_default()
            } else {
                format!("Capítulo {num}")
            };
            if let Some(extra) = select(&group, name)? {
                if !label.is_empty() {
                    label.push_str(" - ");
                }
                label.push_str(&extra);
            }
            if label.is_empty() {
                label = "Capítulo".into();
            }
            chapters.push(chapter(
                path,
                &format!("galeria-{num}"),
                &label,
                if hora { None } else { num.parse().ok() },
            )?);
            dates.push(stamp.clone());
        }
    } else if row.is_empty() {
        if MODULE == "hqdesexo" && doc.select_first(CONFIG.images[0])?.is_none() {
            return Err("source.unavailable".into());
        }
        let title = match MODULE {
            "hentaicomics" | "hentaifusion" | "hentaikai" => "Oneshot",
            "brasilhentai" | "hentaidatia" | "hentaiyaoi" | "superhentai" => "Capítulo único",
            "zettahq" => "Capítulo Único",
            "superhq" => "Capítulo",
            "comics18" if doc.select_first(".swpm-partial-protection-msg")?.is_some() => {
                "Vista previa (VIP)"
            }
            "comics18" => "Capítulo único",
            "melapelacomics" | "hentaimode" | "hentaiarchive" | "bakai" => "Chapter",
            "revistasequadrinhos" => "Capítulo Único",
            "lapkzone"
                if doc
                    .select_first(".lapk-post-terms a[href*='/tag/tufos/']")?
                    .is_some() =>
            {
                "Prévia"
            }
            "quadrinhosdesexo"
                if doc
                    .select_first(".cn-links a.cat[href*='/category/area-vip/']")?
                    .is_some() =>
            {
                "Prévia"
            }
            "hqdesexo"
                if doc
                    .select_first("article.post a img[src*='continuar']")?
                    .is_some() =>
            {
                "Prévia"
            }
            "lapkzone" | "quadrinhosdesexo" | "hqdesexo" => "Capítulo Único",
            _ => return Err(UNSUPPORTED.into()),
        };
        need(&doc, CONFIG.info[0])?;
        let label = if MODULE == "bakai" {
            need(&doc, "h1")?
        } else {
            title.to_owned()
        };
        let episode = if MODULE == "hentaimode" {
            path.replacen("g/", "leer/", 1)
        } else {
            path.to_string()
        };
        chapters.push(chapter(path, &episode, &label, None)?);
        dates.push(select(&doc, date)?.unwrap_or_default());
    } else {
        let entries = doc.select(row)?;
        let count = entries.len();
        for node in entries {
            if !shown(&node)? {
                continue;
            }
            if MODULE == "ragnascans"
                && (node
                    .attr("class")
                    .is_some_and(|v| v.contains("locked-neon"))
                    || node.select_first(".ph-lock-key")?.is_some())
            {
                continue;
            }
            if MODULE == "solarisscans"
                && node.attr("class").is_some_and(|v| v.contains("is-premium"))
            {
                continue;
            }
            if MODULE == "dassouscan"
                && node
                    .select_first(
                        "a[href*='/inscription/'], .dsc-ch-hl__access--premium, a.is-locked",
                    )?
                    .is_some()
            {
                continue;
            }
            let Some(href) = select(&node, link)? else {
                continue;
            };
            if MODULE == "spectralx" && node.attr("data-trava").is_some() {
                continue;
            }
            if href.starts_with('#') || href.starts_with("javascript:") {
                continue;
            }
            let mut id = if MODULE == "spectralx" {
                format!("reader/{}/{}/", path.trim_end_matches('/'), clean(&href)?)
            } else if matches!(MODULE, "superecchi" | "shiraiscans") {
                reference(SITE, &format!("/{}", href.trim_start_matches('/')))?
            } else {
                reference(&url, &href)?
            };
            if MODULE == "hentailek"
                && (id.trim_end_matches('/').split('/').count() != 3
                    || !id.starts_with("manga/")
                    || !id.contains("/chapter-"))
            {
                continue;
            }
            if MODULE == "montetai" {
                id = id.replacen("obra/", "manga/", 1);
            }
            if !seen.insert(id.clone()) {
                continue;
            }
            let mut title = select(&node, name)?;
            let mut time = select(&node, date)?;
            let mut number = None;
            match MODULE {
                "mangatik" => {
                    let spans = terms(&node, "span")?;
                    let raw = node.attr("data-chapter").ok_or(BAD)?;
                    title = Some(
                        spans
                            .iter()
                            .find(|v| v.starts_with("الفصل"))
                            .cloned()
                            .unwrap_or_else(|| format!("الفصل {raw}")),
                    );
                    time = spans.last().cloned();
                    number = raw.parse().ok();
                }
                "plottwistnofansub" | "animebbg" => {
                    let secondary = if MODULE == "animebbg" {
                        ".abbgChRow-title"
                    } else {
                        ".mn-detail-chapter-extend"
                    };
                    if let Some(text) = field(&node, secondary)? {
                        title = Some(format!("{} - {text}", title.unwrap_or_default()));
                    }
                }
                "visormangaunoriginal" => {
                    if let Some((_, n)) = id.trim_end_matches('/').rsplit_once('-')
                        && n.split('.').count() <= 2
                        && n.split('.')
                            .all(|v| !v.is_empty() && v.bytes().all(|c| c.is_ascii_digit()))
                    {
                        number = n.parse::<f32>().ok().filter(|v| v.is_finite());
                    }
                }
                "spectralx" => number = href.parse().ok(),
                "superecchi" => {
                    let Some((_, suffix)) = href.rsplit_once('-') else {
                        continue;
                    };
                    number = suffix.parse().ok();
                    if number.is_none() {
                        continue;
                    }
                    title = Some(format!("Capítulo {suffix}"));
                    time = field(&doc, ".cg-date.date")?;
                }
                "shiraiscans" => title = title.map(|v| v.replace("NOVO", "").trim().to_string()),
                "tmohentaiunoriginal" => {
                    title = Some(if count == 1 {
                        "Capítulo único".into()
                    } else {
                        format!("Lectura {}", chapters.len() + 1)
                    })
                }
                "solarisscans" if title.is_none() => title = field(&node, ".sw-chapter__number")?,
                "scantradunion" => {
                    if let Some(label) = field(&node, ".chapter-name")? {
                        title = Some(title.map(|s| format!("{s} - {label}")).unwrap_or(label));
                    }
                }
                "teamx" => {
                    let num = node.attr("data-number").ok_or(BAD)?;
                    number = num.parse().ok();
                    let suffix = title.map(|s| format!(" - {s}")).unwrap_or_default();
                    title = Some(format!("الفصل {num}{suffix}\u{200f}"));
                }
                "arabshentai" if href.contains("style=paged") => title = Some("ونشوت".into()),
                "mangabab" if title.is_none() => title = field(&node, "p")?,
                "chaostrad" => {
                    let value = id.trim_end_matches('/').rsplit('/').next().ok_or(BAD)?;
                    number = value.parse().ok();
                    if title.is_none() {
                        title = Some(format!("#{value}"));
                    }
                }
                "mhscans" => number = node.attr("data-chapter-num").and_then(|v| v.parse().ok()),
                "omniscientscan" => number = node.attr("data-number").and_then(|v| v.parse().ok()),
                "mantrazscan" => {
                    let Some((_, suffix)) = id.rsplit_once("capitulo-") else {
                        continue;
                    };
                    let raw = suffix
                        .split(|c: char| !c.is_ascii_digit() && c != '.')
                        .next()
                        .ok_or(BAD)?;
                    number = raw.parse().ok();
                    if number.is_none() {
                        continue;
                    }
                    title = Some(format!("Capítulo {raw}"));
                }
                "doujinhentai" => {
                    if title.is_none() {
                        title = field(&node, "div.flex-1 a")?;
                    }
                    if let Some(extra) = field(&node, "div.flex-1 div.text-sm.font-medium")?
                        && let Some(label) = title.as_mut()
                        && *label != extra
                    {
                        label.push_str(": ");
                        label.push_str(&extra);
                    }
                }
                "bryaoi" => number = node.attr("data-cap").and_then(|v| v.parse().ok()),
                "pointzerotoons" => number = node.attr("data-number").and_then(|v| v.parse().ok()),
                "dassouscan" if title.is_none() => {
                    title = select(&node, "a.dsc-manga-chapter-block__title-link")?
                }
                _ => {}
            }
            chapters.push(chapter(path, &id, &title.ok_or(BAD)?, number)?);
            dates.push(time.unwrap_or_default());
        }
    }
    if MODULE == "chaostrad"
        && chapters.is_empty()
        && doc.select_first("div.page-container[data-src]")?.is_some()
    {
        let value = path.trim_end_matches('/').rsplit('/').next().ok_or(BAD)?;
        chapters.push(chapter(
            path,
            path,
            &format!("#{value}"),
            value.parse().ok(),
        )?);
    }
    if chapters.is_empty() {
        return Err("source.unavailable".into());
    }
    if MODULE == "mhscans" {
        dates = dates.into_iter().map(mhscans::date).collect();
    }
    times(
        &mut chapters,
        &dates,
        if MODULE == "mhscans" {
            None
        } else {
            response_header.as_deref()
        },
    )?;
    if matches!(MODULE, "mantrazscan" | "superecchi") {
        chapters.sort_by(|a, b| {
            a.number
                .partial_cmp(&b.number)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    } else if !CONFIG.ascending {
        chapters.reverse();
    }
    let has_next_page = MODULE == "orckumangas"
        && doc
            .select("nav[aria-label='Páginas de capítulos'] a[href*='page=']")?
            .into_iter()
            .filter_map(|v| {
                v.attr("href")?
                    .split_once("page=")?
                    .1
                    .split('&')
                    .next()?
                    .parse::<u32>()
                    .ok()
            })
            .any(|v| v > n)
        || solar_next
        || MODULE == "astratoons" && doc.select_first(CONFIG.next)?.is_some()
        || MODULE == "teamx"
            && terms(&doc, "ul.pagination a.page-link")?
                .iter()
                .any(|s| s.parse::<u32>().is_ok_and(|v| v > n))
        || MODULE == "mhscans"
            && response_header
                .and_then(|v| v.parse::<u32>().ok())
                .is_some_and(|total| n < total)
        || MODULE == "montetai"
            && field(&doc, "#mtv-chapters .mtv-pagination span")?
                .and_then(|v| v.split_whitespace().last()?.parse::<u32>().ok())
                .is_some_and(|pages| pages > n);
    Ok(ChapterPage {
        chapters,
        has_next_page,
    })
}

pub fn images(_path: &str, id: &str) -> ResultOf<Images> {
    if MODULE == "lectorxd" {
        return lectorxd::images(_path, id);
    }
    if MODULE == "locorabiazine" {
        let doc = page(&format!("{SITE}/{_path}"))?;
        let (_, links) = project_parts(&doc)?
            .into_iter()
            .find(|(k, _)| k == id)
            .ok_or(BAD)?;
        return direct(links);
    }
    if matches!(MODULE, "horahentai" | "mundohentai") {
        let url = format!("{SITE}/{_path}");
        let doc = page(&url)?;
        let selector = if id == _path {
            CONFIG.images[0].to_string()
        } else {
            decimal(id.strip_prefix("galeria-").ok_or(BAD)?)?;
            if MODULE == "horahentai" {
                format!("div.galeriaConteudo#{id} img")
            } else {
                format!("div.listaImagens #{id} img")
            }
        };
        return gallery(&doc, &url, &selector, CONFIG.images[1]);
    }
    let id = if MODULE == "montetai" {
        id.replacen("manga/", "obra/", 1)
    } else {
        id.to_string()
    };
    let url = match MODULE {
        "arabshentai" => format!("{SITE}/{}/", id.trim_end_matches('/')),
        "ikuhentai" => format!("{SITE}/{id}?style=list"),
        _ => format!("{SITE}/{id}"),
    };
    if MODULE == "enchiladascan" {
        let mut pieces = id.trim_end_matches('/').rsplit('/');
        let chapter = clean(pieces.next().ok_or(BAD)?)?;
        let manga = clean(pieces.next().ok_or(BAD)?)?;
        let data = json(&format!(
            "{SITE}/assets/mangas/{manga}/{chapter}/images.json"
        ))?;
        return direct(array(&data)?.iter().map(scalar).collect::<ResultOf<_>>()?);
    }
    let doc = page(&url)?;
    if MODULE == "spectralx" && doc.select_first("[data-portao]")?.is_some() {
        return Err(DENIED.into());
    }
    if MODULE == "lhentaiunoriginal" {
        let item = gallery_payload(&doc, &id)?;
        let source = clean(required(&item["sourceId"])?)?;
        let count = item["pages"].as_u64().filter(|&v| v <= 1024).ok_or(LIMIT)?;
        return direct(
            (1..=count)
                .map(|n| format!("{SITE}/api/media/{source}/{n}.jpg"))
                .collect(),
        );
    }
    if matches!(MODULE, "muitohentai" | "shiraiscans") {
        let marker = if MODULE == "muitohentai" {
            "var arr = "
        } else {
            "const pagesData = "
        };
        for script in doc.select("script")? {
            let text = script.text();
            let Some((_, tail)) = text.split_once(marker) else {
                continue;
            };
            let data: Value =
                serde_json::from_str(tail.split(';').next().ok_or(BAD)?).map_err(|_| BAD)?;
            let mut links = vec![];
            for row in array(&data)? {
                let src = if MODULE == "muitohentai" {
                    required(row)?
                } else {
                    required(&row["url"])?
                };
                links.push(at(&url, src)?);
            }
            return direct(links);
        }
        return Err(BAD.into());
    }
    if MODULE == "ragnascans"
        && doc
            .select_first("#pagesContainer .page-container img[data-verify]")?
            .is_some()
    {
        return Err(DENIED.into());
    }
    if MODULE == "hentaimode" {
        for script in doc.select("script")? {
            let js = script.text();
            if !js.contains("page_image") {
                continue;
            }
            let Some((_, tail)) = js.split_once("pages = [") else {
                continue;
            };
            let mut urls = vec![];
            for pair in tail
                .split_once(']')
                .ok_or(BAD)?
                .0
                .split(',')
                .filter(|s| !s.trim().is_empty())
            {
                let (_, v) = pair.split_once(':').ok_or(BAD)?;
                let (_, v) = v.split_once('"').ok_or(BAD)?;
                let (link, _) = v.split_once('"').ok_or(BAD)?;
                urls.push(at(&url, link)?);
            }
            return direct(urls);
        }
        return Err(BAD.into());
    }
    if MODULE == "hentaifantasy" {
        let mut urls = vec![];
        for region in doc.outer_html().split("\"url\":\"").skip(1) {
            let Some((link, _)) = region.split_once('"') else {
                continue;
            };
            urls.push(at(&url, &link.replace("\\/", "/"))?);
        }
        return direct(urls);
    }
    if MODULE == "mantrazscan" {
        let mut urls = vec![];
        let mut seen = BTreeSet::new();
        let html = doc.outer_html();
        for rest in html.split("https://").skip(1) {
            let raw = rest.split(['"', '\\', ' ']).next().ok_or(BAD)?;
            if !raw.contains("/WP-manga/") {
                continue;
            }
            if !raw.rsplit_once('.').is_some_and(|(_, ext)| {
                matches!(
                    ext.to_ascii_lowercase().as_str(),
                    "png" | "jpg" | "jpeg" | "webp"
                )
            }) {
                continue;
            }
            if seen.insert(raw) {
                urls.push(format!("https://{raw}"));
            }
        }
        return direct(urls);
    }
    if MODULE == "doujinhentai" {
        for script in doc.select("script")? {
            let data = script.text();
            let Some((_, tail)) = data.split_once("const pageUrls") else {
                continue;
            };
            let Some(start) = tail.trim().strip_prefix('=') else {
                continue;
            };
            let parsed = serde_json::Deserializer::from_str(start.trim())
                .into_iter::<Value>()
                .next()
                .ok_or(BAD)?
                .map_err(|_| BAD)?;
            let mut entries = vec![];
            for (n, link) in parsed.as_object().ok_or(BAD)? {
                entries.push((
                    n.parse::<u32>().map_err(|_| BAD)?,
                    at(&url, required(link)?)?,
                ));
            }
            entries.sort_by_key(|v| v.0);
            if !entries.is_empty() {
                return direct(entries.into_iter().map(|(_, link)| link).collect());
            }
        }
        if doc.select_first(CONFIG.images[0])?.is_none() {
            return gallery(&doc, &url, "div.single-page-mode img.manga-image", "src");
        }
    }
    if MODULE == "revistasequadrinhos"
        && doc
            .select_first("div.dgwt-jg-gallery figure.dgwt-jg-item a")?
            .is_some()
    {
        return gallery(
            &doc,
            &url,
            "div.dgwt-jg-gallery figure.dgwt-jg-item a",
            "href",
        );
    }
    if MODULE == "blitztoons" && doc.select_first(".pg-aviso")?.is_some() {
        return Err(DENIED.into());
    }
    if MODULE == "superhq" {
        let entry = doc.select_first(".entry.single")?.ok_or(BAD)?;
        let mut urls = vec![];
        for node in entry.select("img")? {
            if let Some(raw) =
                select(&node, "@data-lazy-src|src")?.filter(|v| v.contains("/galerias/"))
            {
                let page = at(&url, &raw)?;
                if !urls.contains(&page) {
                    urls.push(page);
                }
            }
        }
        if !urls.is_empty() {
            return direct(urls);
        }
        let href = need(&entry, "a[href*='/galerias/']@href")?;
        let next = format!("{SITE}/{}", route(&url, &href)?);
        return gallery(&page(&next)?, &next, "td img", "src");
    }
    if matches!(
        MODULE,
        "hentaidatia" | "lapkzone" | "quadrinhosdesexo" | "pandasuki"
    ) {
        let mut urls = vec![];
        for item in doc.select(CONFIG.images[0])? {
            let candidates = select(&item, "@data-srcset|srcset")?.unwrap_or_default();
            let original = candidates
                .split(',')
                .filter_map(|v| {
                    let mut words = v.split_whitespace();
                    let link = words.next()?;
                    Some((
                        words.next()?.trim_end_matches('w').parse::<u32>().ok()?,
                        link,
                    ))
                })
                .max_by_key(|v| v.0)
                .map(|v| v.1.to_owned());
            let raw = original.or(select(&item, "@data-src|src")?).ok_or(BAD)?;
            urls.push(at(&url, &raw)?);
        }
        return direct(urls);
    }
    if MODULE == "pelateam" {
        let mut links = vec![];
        for script in doc.select(CONFIG.images[0])? {
            for piece in script.text().split(CONFIG.images[1]).skip(1) {
                let Some((index, rest)) = piece.split_once(']') else {
                    continue;
                };
                if decimal(index).is_err() {
                    continue;
                }
                let Some(value) = rest
                    .trim_start()
                    .strip_prefix('=')
                    .and_then(|v| v.trim_start().strip_prefix('\''))
                    .and_then(|v| v.split_once('\''))
                    .map(|v| v.0)
                else {
                    continue;
                };
                links.push(at(&url, value)?);
            }
            if !links.is_empty() {
                break;
            }
        }
        return direct(links);
    }
    if MODULE == "lectorjpg" {
        return mixed::jpg(&doc);
    }
    if MODULE == "plottwistnofansub" && doc.select_first(CONFIG.images[0])?.is_none() {
        let selector = if doc.select_first(".chapter-content img")?.is_some() {
            ".chapter-content img"
        } else {
            "img.attachment-full"
        };
        return gallery(&doc, &url, selector, CONFIG.images[1]);
    }
    gallery(&doc, &url, CONFIG.images[0], CONFIG.images[1])
}
