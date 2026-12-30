//! Anonymous JSON feeds with separately bound chapter indexes.
//! See guest roots for upstream Keiyoushi extension paths (Apache-2.0).
use crate::{CONFIG, MODULE, SITE, reader::*, shared::*};

inputs!(
    public,
    page,
    public_link,
    link_text,
    query_arg,
    fold_latin,
    latin_slug,
    menu,
    detail_line,
    clean,
    select,
    terms,
    at,
    route,
    shown,
    complete_index,
    times,
    params,
    option_fields,
    parameter,
    string,
    scalar,
    list,
);
include!("next_frames.rs");

use std::collections::BTreeSet;
#[path = "embedded.rs"]
mod embedded;
#[path = "spanish_api.rs"]
mod es;
#[path = "french.rs"]
mod french;
#[path = "lectormangalat.rs"]
mod lat;

pub struct Api {
    pub routes: [&'static str; 3],
    // Array pointer, item key, title, cover, page count pointer
    pub catalog: [&'static str; 5],
    // Route, object pointer, title, cover, synopsis, author, status, genres, genre label
    pub details: [&'static str; 9],
    // Route, array pointer, id, label, number, date, page count pointer
    pub index: [&'static str; 7],
    // Route, array pointer, image field, sequence field
    pub reader: [&'static str; 4],
    pub filters: &'static [(&'static str, &'static str)],
    pub ascending: bool,
}

pub fn filters() -> Vec<FilterDef> {
    if MODULE == "lectormangalat" {
        return lat::filters();
    }
    option_fields(CONFIG.filters)
}
pub fn validate(path: &str) -> ResultOf<()> {
    if MODULE == "shadowmanga"
        && crate::MATURE
        && let Some(id) = path.strip_prefix("ext/")
    {
        return decimal(id).map(|_| ());
    }
    clean(path).map(|_| ())
}

fn endpoint(route: &str, key: &str, id: &str, n: u32, q: &str) -> String {
    let path = params(route, n, q)
        .replace("{work}", key)
        .replace("{chapter}", id)
        .replace("{offset20}", &((n - 1) * 20).to_string())
        .replace("{offset30}", &((n - 1) * 30).to_string())
        .replace("{zero}", &(n - 1).to_string())
        .replace("{offset24}", &((n - 1) * 24).to_string());
    if path.starts_with("https://") {
        path
    } else {
        format!("{SITE}{path}")
    }
}

fn load(url: &str) -> ResultOf<Value> {
    if let Some(data) = embedded::load(url)? {
        return Ok(data);
    }
    if MODULE == "manhastro" {
        let body = fetch(url, true)?;
        let text = body
            .trim_start_matches('\u{feff}')
            .trim_start_matches(")]}'")
            .trim_start_matches(',')
            .trim_start_matches('_');
        return serde_json::from_str(text.trim()).map_err(|_| BAD.into());
    }
    let data = if MODULE == "alkhariqun" {
        let doc = page(url)?;
        let page: Value = serde_json::from_str(&need(&doc, "#app@data-page")?).map_err(|_| BAD)?;
        page["props"].clone()
    } else {
        json(url)?
    };
    if data["success"] == false {
        return Err("source.unavailable".into());
    }
    Ok(data)
}

fn pointer<'a>(data: &'a Value, path: &str) -> ResultOf<&'a Value> {
    data.pointer(path).ok_or_else(|| BAD.into())
}

fn value(row: &Value, key: &str) -> Option<String> {
    if key.is_empty() {
        return None;
    }
    if key == "." {
        return string(row);
    }
    key.split('|')
        .find_map(|name| string(row.pointer(&format!("/{name}"))?))
}

fn number(row: &Value, key: &str) -> Option<u64> {
    value(row, key)?.parse().ok()
}

fn swat(url: &str) -> ResultOf<String> {
    let path = url.strip_prefix(origin(url)?).ok_or(BAD)?;
    image("https://appswat.com", path)
}

fn art(row: &Value, field: &str) -> Option<String> {
    if matches!(MODULE, "ortegascans" | "poseidonscans") {
        return cover(Some(&format!(
            "{SITE}/api/covers/{}.webp",
            clean(row["slug"].as_str()?).ok()?
        )));
    }
    if MODULE == "dropescan" {
        let banners = row["Banners"].as_array()?;
        let primary = banners
            .iter()
            .find(|v| v["isPrimary"] == true)
            .or_else(|| banners.first())?;
        let path = value(primary, "Variants/high/source|SourceHigh|Source")?;
        return cover(Some(&image("https://bucket-1.dropescan.com", &path).ok()?));
    }
    let mut path = value(row, field)?;
    if MODULE == "astralmanga" {
        path = format!(
            "https://cdn.astral-manga.fr/{}",
            path.trim_start_matches("s3:").trim_start_matches('/')
        );
    }
    if MODULE == "manhastro" && !path.starts_with("http") {
        path = format!("https://{path}");
    }
    if MODULE == "leituramanga" {
        path = image(crate::ORIGINS[2], &path).ok()?;
    }
    if MODULE == "plumacomics" && field == "coverPath" {
        path = format!("{SITE}/api/cover/{}", path.trim_matches('/'));
    }
    if MODULE == "yomumangas" {
        path = path.replacen("b2://", "https://b2.yomumangas.com/", 1);
    }
    if MODULE == "zonatmoto" && !path.starts_with("https://") {
        path = format!("{SITE}/wp-content/uploads/{}", path.trim_start_matches('/'));
    }
    if MODULE == "yuriisland" {
        path = format!("{SITE}/api/media/{}", clean(&path).ok()?);
    }
    if MODULE == "saikaiscan" {
        path = image(crate::ORIGINS[2], &path).ok()?;
    }
    if MODULE == "mangaswat" {
        path = swat(&path).ok()?;
    }
    if MODULE == "ariatoon" {
        path = format!(
            "https://api.ariatoon.com/uploads/{}",
            path.trim_start_matches('/')
        );
    }
    if MODULE == "toonbr" {
        path = format!("https://cdn2.toonbr.com/{}", path.trim_start_matches('/'));
    }
    if MODULE == "arabtoons" {
        path = format!("{SITE}/storage/covers/lg/{}", clean(&path).ok()?);
    }
    if MODULE == "eshadow" {
        let mut url = format!("{SITE}/api/img");
        parameter(&mut url, "src", &path);
        path = format!("{url}&w=560&q=80");
    }
    if MODULE == "scanhentaimenu" && !path.starts_with("/covers/") && !path.starts_with("https://")
    {
        path = image("https://reader.hentai.gifts", path.trim_start_matches('/')).ok()?;
    }
    cover(Some(&path))
}

fn more(data: &Value, n: u32, key: &str) -> bool {
    match key {
        "" => false,
        "yomu" => {
            if data["medias"].is_array() {
                n < 20
            } else {
                number(data, "pages").is_some_and(|pages| pages > u64::from(n))
            }
        }
        "drope" => {
            number(data, "data/meta/LastPage").is_some_and(|pages| pages > u64::from(n))
                || number(data, "meta/total").is_some_and(|total| {
                    let offset = number(data, "meta/offset").unwrap_or((u64::from(n) - 1) * 20);
                    let count = data["data"].as_array().map_or(0, Vec::len) as u64;
                    count > 0 && offset.saturating_add(count) < total
                })
        }
        "aniverse" => {
            data["hasNextPage"] == true
                || number(data, "total").is_some_and(|total| total > 40 * u64::from(n))
        }
        "astral" => number(data, "total").is_some_and(|total| total > 12 * u64::from(n)),
        "poseidon" => data["data"].as_array().is_some_and(|v| v.len() == 16),
        "minus" => number(data, "totalObras").is_some_and(|total| total > u64::from(n) * 50),
        "next" => string(&data["next"]).is_some(),
        "size20" => data["data"]
            .as_array()
            .is_some_and(|items| items.len() == 20),
        "total/30" => data["total"]
            .as_u64()
            .is_some_and(|count| count > u64::from(n) * 30),
        "taimu" => data["has_more"]
            .as_bool()
            .unwrap_or_else(|| number(data, "total").is_some_and(|v| v > u64::from(n) * 24)),
        "mangastop" => data["paginacao"]["tem_proxima"]
            .as_bool()
            .unwrap_or_else(|| {
                number(data, "total_paginas|obras/total_paginas").is_some_and(|v| v > n.into())
            }),
        "total/24" => data["total"]
            .as_u64()
            .is_some_and(|count| count > u64::from(n) * 24),
        _ => {
            data.pointer(key)
                .and_then(|v| string(v)?.parse::<u32>().ok())
                .is_some_and(|last| last > n)
                || data.pointer(key).and_then(Value::as_bool) == Some(true)
        }
    }
}

pub(crate) fn readable(row: &Value) -> bool {
    if matches!(MODULE, "poseidonscans" | "aniverse") && !row["premiumUntil"].is_null() {
        return false;
    }
    if MODULE == "rimuscans"
        && !row["type"]
            .as_str()
            .is_some_and(|s| s.eq_ignore_ascii_case("NORMAL"))
    {
        return false;
    }
    if MODULE == "plumacomics" && row["isVipOnly"] != false {
        return false;
    }
    if MODULE == "minuscreators" && row["bloqueado"] != false {
        return false;
    }
    if MODULE == "iimanga" && row["isLocked"] != false {
        return false;
    }
    if MODULE == "saikaiscan" && row.get("is_active").is_some_and(|v| v != 1) {
        return false;
    }
    if MODULE == "insanosscan" && row["is_unlocked"] != true {
        return false;
    }
    if MODULE == "mangashiina" && row["is_paid"] != false {
        return false;
    }
    if MODULE == "mangatuk" && !row["coinAccess"].is_null() && row["coinAccess"]["locked"] != false
    {
        return false;
    }
    if MODULE == "aralosbd" && row["chapter_released"] != 1 {
        return false;
    }
    if MODULE == "bigsolo" && (row["licensed"] == true || row["source"].is_null()) {
        return false;
    }
    ![
        "locked",
        "is_locked",
        "isLocked",
        "premium",
        "isPremium",
        "is_premium",
        "paid",
        "is_paid",
        "requiresLogin",
    ]
    .iter()
    .any(|&k| {
        row.get(k)
            .is_some_and(|v| !v.is_null() && v != false && v != 0 && v != "0" && v != "false")
    }) && ![
        "free",
        "is_free",
        "isFree",
        "published",
        "is_published",
        "canRead",
    ]
    .iter()
    .any(|&k| {
        row.get(k)
            .is_some_and(|v| v == false || v == 0 || v == "0" || v == "false")
    }) && !["price", "coin_cost", "cost"]
        .iter()
        .any(|&k| value(row, k).is_some_and(|v| v.parse::<f64>().ok() != Some(0.0)))
}

fn manga_ar_category(slug: &str) -> Option<&'static str> {
    Some(match slug {
        "action" => "أكشن",
        "adventure" => "مغامرة",
        "comedy" => "كوميديا",
        "drama" => "دراما",
        "fantasy" => "فانتازيا",
        "romance" => "رومانسي",
        "horror" => "رعب",
        "mystery" => "غموض",
        "martial-arts" => "فنون قتالية",
        "school-life" => "حياة مدرسية",
        "supernatural" => "خارق للطبيعة",
        "historical" => "تاريخي",
        "sports" => "رياضة",
        "thriller" => "إثارة",
        "isekai" => "إيسيكاي",
        "reincarnation" => "تناسخ",
        "magic" => "سحر",
        "slice-of-life" => "شريحة من الحياة",
        "sci-fi" => "خيال علمي",
        "psychological" => "نفسي",
        _ => return None,
    })
}

fn linked_catalog(input: &str, n: u32) -> ResultOf<BookPage> {
    let aliases: &[&str] = match MODULE {
        "zonatmoto" => &["www.zonatmo.to", "otakuteca.net", "www.otakuteca.net"],
        "minuscreators" => &["www.minuscreators.com"],
        "mangaar" => &["www.mangaar.com"],
        "eshadow" => &["www.shadowss.net"],
        "egotoons" => &["www.egotoons.com"],
        _ => &[],
    };
    let tail = public_link(input, aliases)?;
    let segments: Vec<_> = tail
        .split('?')
        .next()
        .ok_or(BAD)?
        .trim_end_matches('/')
        .split('/')
        .collect();
    if MODULE == "minuscreators" && matches!(segments.first(), Some(&"perfil" | &"categorias")) {
        return es::minus_link(tail, &segments, n);
    }
    if let ("mangaar", ["category", name]) = (MODULE, segments.as_slice()) {
        let Some(value) = manga_ar_category(name) else {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        };
        let mut url = format!("{SITE}/api/public/manga?page={n}&page_size=36");
        parameter(&mut url, "genre", value);
        let data = load(&url)?;
        let mut books = vec![];
        for row in array(&data["manga"])? {
            let id = scalar(&row["id"])?;
            books.push(book(
                decimal(&id)?,
                required(&row["title"])?,
                art(row, "cover_url").as_deref(),
            )?);
        }
        return Ok(BookPage {
            books,
            has_next_page: data["has_more"] == true,
        });
    }
    if n > 1 {
        return Ok(BookPage {
            books: vec![],
            has_next_page: false,
        });
    }
    let book = match (MODULE, segments.as_slice()) {
        ("colorcitoscan", ["ver", slug, ..])
        | ("fokascans", [_, slug, ..])
        | ("zonatmoto", ["manga", slug, ..])
        | ("lectortmoonlineunoriginal", ["manga", slug]) => details(clean(slug)?)?,
        ("insanosscan", [_, id, ..])
        | ("minuscreators", ["obra", id, ..])
        | ("shadowmanga", ["serie", "local", id, ..]) => details(decimal(id)?)?,
        ("shadowmanga", ["adultos", "manga", "o", id, ..]) if crate::MATURE => {
            details(&format!("ext/{}", decimal(id)?))?
        }
        ("manhwaweb", [.., slug]) => details(clean(slug)?)?,
        ("mangashiina", ["manga", segment, ..]) => details(&es::mukai(segment)?)?,
        ("megabanana", [segment]) => es::banana_post(segment, tail)?,
        ("lectortmoonlineunoriginal", [id]) => {
            let row = load(&endpoint(CONFIG.reader[0], "", clean(id)?, 1, ""))?;
            details(clean(required(&row["data"]["manga"]["slug"])?)?)?
        }
        ("alkhariqun", ["comics" | "share", slug, ..])
        | ("arabtoons" | "rocksmanga" | "iimanga", ["manga", slug, ..]) => details(clean(slug)?)?,
        ("mangaswat", ["series", id, ..]) => details(decimal(id)?)?,
        ("mangaswat", ["chapter", id, ..]) => {
            let row = load(&endpoint(CONFIG.reader[0], "", decimal(id)?, 1, ""))?;
            let parent = scalar(&row["serie"]["id"])?;
            details(decimal(&parent)?)?
        }
        ("mangatuk", ["series" | "manga", slug, ..]) => {
            let row = load(&format!(
                "https://api.mangatuk.com/api/catalog/series/by-slug/{}",
                clean(slug)?
            ))?;
            if row["slug"].as_str() != Some(*slug) {
                return Err(BAD.into());
            }
            describe_api(clean(required(&row["id"])?)?, &row)?
        }
        ("mangaar", ["manga", part, ..]) => details(decimal(part.split('-').next().ok_or(BAD)?)?)?,
        ("punkrecords", ["manga", part, ..])
        | ("eshadow", ["manga" | "read", part, ..])
        | ("sssscanlator", ["obra" | "ler", part, ..]) => details(clean(part)?)?,
        ("brscans", ["manga", id, ..]) | ("egotoons", ["obra" | "manga", id, ..]) => {
            details(decimal(id)?)?
        }
        ("banchanscan", ["webtoon", slug, ..]) => {
            let data = load(&endpoint(CONFIG.routes[0], "", "", 1, ""))?;
            let row = array(&data["webtoons"])?
                .iter()
                .find(|v| v["title"].as_str().is_some_and(|s| latin_slug(s) == *slug))
                .ok_or("source.removed")?;
            let id = clean(required(&row["id"])?)?;
            if !array(&data["publishedWebtoonIds"])?
                .iter()
                .any(|v| v.as_str() == Some(id))
            {
                return Err(DENIED.into());
            }
            return Ok(BookPage {
                books: vec![book(
                    id,
                    required(&row["title"])?,
                    art(row, "cover_url").as_deref(),
                )?],
                has_next_page: false,
            });
        }
        _ => return Err(DENIED.into()),
    };
    Ok(one_book(book))
}

fn banchan_metadata(raw: &str) -> Option<Value> {
    if raw.len() > 2048 {
        return None;
    }
    let mut bytes = raw.bytes();
    let mut json = Vec::new();
    while let Some(byte) = bytes.next() {
        json.push(match byte {
            b'+' => b' ',
            b'%' => {
                let hi = char::from(bytes.next()?).to_digit(16)?;
                let lo = char::from(bytes.next()?).to_digit(16)?;
                (hi * 16 + lo) as u8
            }
            other => other,
        });
    }
    serde_json::from_slice(&json).ok()
}

fn banchan_title(row: &Value, multi: bool) -> ResultOf<String> {
    let number = required(&row["chapter_number"])?;
    let season = row["season"].as_str().unwrap_or("").trim();
    let cleaned = row["chapter_title"]
        .as_str()
        .unwrap_or("")
        .replace('\u{2063}', "");
    let (human, raw) = cleaned.split_once("banchan:").unwrap_or((&cleaned, ""));
    let meta = banchan_metadata(raw).unwrap_or(Value::Null);
    if meta["kind"] == "side_story"
        && let Some(n) = meta["sideStoryNumber"].as_i64()
    {
        return Ok(format!("Side Story {n}"));
    }
    let mut title = if multi && !season.is_empty() {
        format!("Saison {season} · ")
    } else {
        String::new()
    };
    title.push_str(&format!("Chapitre {number}"));
    if !human.trim().is_empty() && human != number {
        title.push_str(&format!(" : {human}"));
    }
    match meta["kind"].as_str() {
        Some("bonus") => title.push_str(" · Chapitre bonus"),
        Some("faq") => title.push_str(" · FAQ"),
        _ => {}
    }
    match meta["ending"].as_str() {
        Some("main_story") => title.push_str(" · Fin de l'histoire principale"),
        Some("full_story") => title.push_str(" · Fin de l'histoire"),
        Some("season_end") => {
            title.push_str(" · Fin de la saison");
            if !season.is_empty() {
                title.push_str(&format!(" {season}"));
            }
        }
        _ => {}
    }
    Ok(title)
}

pub fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    if MODULE == "lectormangalat" {
        // LectorMangaLat sends sort only for an explicitly selected order.
        if mode == "search" && filter_text(f, "sort").is_empty() {
            let mut filters: Vec<_> = f.iter().filter(|v| v.id != "sort").cloned().collect();
            filters.push(FilterValue {
                id: "sort".into(),
                value: "Actualización".into(),
            });
            return lat::catalog(mode, q, n, &filters);
        }
        return lat::catalog(mode, q, n, f);
    }
    if MODULE == "cerisescans" && mode == "search" && q.starts_with("https://") {
        let fragment = q
            .strip_prefix(SITE)
            .and_then(|v| v.strip_prefix("/#/"))
            .ok_or(DENIED)?;
        let slug = fragment
            .strip_prefix("comic/")
            .or_else(|| fragment.strip_prefix("obra/"))
            .ok_or(DENIED)?;
        let slug = clean(slug)?;
        if n != 1 {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        // Both numeric IDs and slugs are valid fragment targets. The API's
        // canonical slug is the key for subsequent chapter requests.
        let item = load(&endpoint(CONFIG.details[0], slug, "", 1, ""))?;
        let canonical = clean(required(&item["slug"])?)?;
        if canonical != slug && value(&item, "id").as_deref() != Some(slug) {
            return Err(DENIED.into());
        }
        return Ok(one_book(describe_api(canonical, &item)?));
    }
    if mode == "search"
        && q.starts_with("https://")
        && matches!(
            MODULE,
            "mangaar"
                | "banchanscan"
                | "punkrecords"
                | "brscans"
                | "egotoons"
                | "sssscanlator"
                | "eshadow"
                | "alkhariqun"
                | "arabtoons"
                | "mangaswat"
                | "mangatuk"
                | "iimanga"
                | "rocksmanga"
                | "colorcitoscan"
                | "fokascans"
                | "insanosscan"
                | "lectortmoonlineunoriginal"
                | "mangashiina"
                | "manhwaweb"
                | "megabanana"
                | "minuscreators"
                | "shadowmanga"
                | "zonatmoto"
        )
    {
        return linked_catalog(q, n);
    }
    if MODULE == "megabanana" && mode != "latest" {
        return es::banana_list(q, n, f);
    }
    let template = CONFIG.routes[match mode {
        "popular" => 0,
        "latest" => 1,
        _ => 2,
    }];
    if template.is_empty() {
        return Err(UNSUPPORTED.into());
    }
    if n > 1
        && !matches!(
            MODULE,
            "banchanscan"
                | "hentaizonebeta"
                | "toonkr"
                | "spicyscan"
                | "lycantoons"
                | "mangaflix"
                | "mangasoriginesfr"
                | "bdplus"
        )
        && !["{page}", "{zero}", "{offset20}", "{offset24}", "{offset30}"]
            .iter()
            .any(|&k| template.contains(k))
    {
        return Ok(BookPage {
            books: vec![],
            has_next_page: false,
        });
    }
    let mut url = endpoint(template, "", "", n, q);
    if mode == "search" {
        if q.is_empty()
            && matches!(
                MODULE,
                "dynasty" | "cerisescans" | "dropescan" | "geasscomics"
            )
        {
            // These APIs distinguish an absent query from a blank parameter.
            let (base, _) = url.rsplit_once('&').ok_or(BAD)?;
            url = base.to_owned();
        }
        if MODULE == "egotoons" {
            let (base, _) = url.rsplit_once('&').ok_or(BAD)?;
            url = base.to_owned();
            let sort = filter_text(f, "ordenarPor");
            parameter(
                &mut url,
                "ordenarPor",
                if sort.is_empty() { "recentes" } else { sort },
            );
            if !q.is_empty() {
                parameter(&mut url, "busca", q);
            }
        } else if MODULE == "geasscomics" {
            let sort = filter_text(f, "sortBy");
            let direction = filter_text(f, "sortDir");
            parameter(
                &mut url,
                "sortBy",
                if sort.is_empty() { "recent" } else { sort },
            );
            parameter(
                &mut url,
                "sortDir",
                if direction.is_empty() {
                    "desc"
                } else {
                    direction
                },
            );
        }
    }
    if MODULE == "mangaflix" && mode == "search" && q.is_empty() {
        let genre = clean(filter_text(f, "_genre"))?;
        url = format!(
            "https://api.mangaflix.net/v1/genres/{genre}/mangas/?offset={}&limit=20&include_adult=true",
            (n - 1) * 20
        );
    }
    if MODULE == "spicyscan" && mode == "search" {
        if q.is_empty() {
            url = format!("https://back.spicyseries.com/filtrar?page={n}&limit=12&loading=true");
            if filter_text(f, "orderBy").is_empty() {
                parameter(&mut url, "orderBy", "3");
            }
            if filter_text(f, "sort").is_empty() {
                parameter(&mut url, "sort", "desc");
            }
        } else if n > 1 {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
    }
    if MODULE == "mangastop" && mode == "search" && q.is_empty() {
        let slug = filter_text(f, "_genero");
        url = if slug.is_empty() {
            endpoint(CONFIG.routes[0], "", "", n, "")
        } else {
            format!(
                "{SITE}/wp-json/mangastop/v1/genero?pagina={n}&por_pagina=24&slug={}",
                clean(slug)?
            )
        };
    }
    if MODULE == "banchanscan" {
        return banchan(&url, n, mode, q, f);
    }
    if MODULE == "hentaizonebeta" && mode == "search" {
        if !q.is_empty() {
            parameter(&mut url, "search", q);
        } else if filter_text(f, "orderby").is_empty() {
            parameter(&mut url, "orderby", "latest");
        }
    }
    if MODULE == "ariatoon" && mode == "search" && q.is_empty() {
        let genre = filter_text(f, "_genre");
        url = if genre.is_empty() {
            format!("https://api.ariatoon.com/v1/mangas?page={n}&limit=20")
        } else {
            format!(
                "https://api.ariatoon.com/v1/mangas/filters/{}?page={n}&limit=20&language=ar",
                decimal(genre)?
            )
        };
    }
    if MODULE == "toonkr" && mode == "search" && q.is_empty() {
        url = format!(
            "{SITE}/api/public/browse?page={n}&sort={}",
            if filter_text(f, "sort").is_empty() {
                "popular"
            } else {
                clean(filter_text(f, "sort"))?
            }
        );
    }
    if mode == "search" {
        for entry in f
            .iter()
            .filter(|v| !v.value.trim().is_empty() && !v.id.starts_with('_'))
        {
            if matches!(MODULE, "mangastop" | "spicyscan") && !q.is_empty() {
                continue;
            }
            if (MODULE == "dynasty" && !q.is_empty() && entry.id == "genre")
                || (MODULE == "egotoons" && entry.id == "ordenarPor")
                || (MODULE == "geasscomics" && matches!(entry.id.as_str(), "sortBy" | "sortDir"))
            {
                continue;
            }
            if MODULE == "toonkr" && (!q.is_empty() || entry.id == "sort") {
                continue;
            }
            if MODULE == "zonatmoto" {
                for raw in entry.value.split(',') {
                    parameter(&mut url, &entry.id, es::zona_option(&entry.id, raw.trim())?);
                }
                continue;
            }
            if entry.id.ends_with("[]") {
                for v in entry.value.split(',') {
                    parameter(&mut url, &entry.id, v.trim());
                }
            } else {
                parameter(&mut url, &entry.id, entry.value.trim());
            }
        }
        if MODULE == "lectortmoonlineunoriginal" && filter_text(f, "order").is_empty() {
            parameter(&mut url, "order", "views");
        }
        if MODULE == "scanhentaimenu" && filter_text(f, "sort").is_empty() {
            parameter(&mut url, "sort", "latest");
        }
    }
    if matches!(MODULE, "bdplus" | "mangasoriginesfr") {
        return french::catalog(mode, q, n, f);
    }
    if MODULE == "astralmanga" && mode == "latest" || MODULE == "poseidonscans" && mode == "search"
    {
        return french::cards(&url);
    }
    if MODULE == "rocksmanga" {
        if filter_text(f, "sort") == "alphabetical" {
            parameter(&mut url, "direction", "asc");
        }
        return embedded::rocks(&url);
    }
    let mut data = if MODULE == "poseidonscans" && mode == "popular" {
        let items = payload(&page(&url)?, &["/0/id", "/0/title", "/0/slug"])?;
        serde_json::json!({"data":items})
    } else if MODULE == "rimuscans" && mode == "latest" {
        let mut entries = payload(&page(&url)?, &["/0/chapters", "/0/slug", "/0/cover"])?;
        entries
            .as_array_mut()
            .ok_or(BAD)?
            .sort_by_key(|v| std::cmp::Reverse(value(v, "chapters/0/releaseDate")));
        serde_json::json!({"series":entries})
    } else if MODULE == "lycantoons" && mode == "search" {
        let tags: Vec<_> = filter_text(f, "_tags")
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        post_json(
            "/api/series",
            serde_json::json!({
                "limit":20,"page":n,"search":q,"seriesType":filter_text(f,"_type"),"status":filter_text(f,"_status"),"tags":tags
            }),
        )?
    } else {
        load(&url)?
    };
    if MODULE == "hentaizonebeta" {
        if n > 8 {
            return Err(LIMIT.into());
        }
        for _ in 1..n {
            let cursor = required(&data["next_cursor"])?;
            let mut page = url.clone();
            parameter(&mut page, "cursor", cursor);
            data = load(&page)?;
        }
    }
    let [array_path, id, title, poster, last] = CONFIG.catalog;
    let mut items = if MODULE == "shadowmanga" && mode == "popular" {
        let mut rows = vec![];
        for group in array(&data)? {
            rows.extend(array(&group["series"])?.iter());
        }
        rows
    } else if MODULE == "shadowmanga" && mode == "latest" {
        array(&data["items"])?.iter().map(|v| &v["serie"]).collect()
    } else if MODULE == "aniverse" && mode == "latest" {
        array(&data["items"])?.iter().collect()
    } else if MODULE == "mangaflix" && mode == "popular" {
        let section = array(&data["data"])?
            .iter()
            .find(|v| v["key"] == "most-read")
            .ok_or(BAD)?;
        array(&section["items"])?.iter().collect()
    } else if MODULE == "mangaflix" && mode == "search" && !q.is_empty() {
        array(&data["data"]["works"])?.iter().collect()
    } else if MODULE == "yomumangas" && mode == "latest" {
        array(&data["medias"])?.iter().collect()
    } else if MODULE == "dropescan" && mode == "latest" {
        array(&data["data"]["data"])?.iter().collect()
    } else if MODULE == "minuscreators" && mode == "latest" {
        array(&data["items"])?.iter().collect()
    } else if MODULE == "spicyscan" && !q.is_empty() {
        array(&data)?.iter().collect()
    } else if MODULE == "manhwaweb" && mode == "popular" {
        let mut list: Vec<_> = array(&data["top"]["manhwas_esp"])?
            .iter()
            .chain(array(&data["top"]["manhwas_raw"])?)
            .collect();
        list.sort_by_key(|v| std::cmp::Reverse(number(v, "numero")));
        list
    } else if MODULE == "manhwaweb" && mode == "latest" {
        let mut list = Vec::new();
        for field in ["manhwas_esp", "manhwas_raw", "_manhwas"] {
            list.extend(array(&data["manhwas"][field])?.iter());
        }
        list.sort_by_key(|v| std::cmp::Reverse(number(v, "create")));
        list
    } else if MODULE == "lycantoons" && mode == "search" {
        array(&data["series"])?.iter().collect()
    } else if MODULE == "iimanga" && mode == "latest" {
        array(&data["updates"])?
            .iter()
            .map(|v| &v["manga"])
            .collect()
    } else if MODULE == "brscans" && mode != "latest" {
        array(&data)?.iter().collect()
    } else if MODULE == "mangastop" && mode == "search" && !q.is_empty() {
        array(&data["obras"]["lista"])?.iter().collect()
    } else if MODULE == "mangaar" && mode == "popular" {
        array(&data["popular"])?
            .iter()
            .chain(array(&data["trending"])?)
            .collect()
    } else if MODULE == "mangaar" && mode == "latest" {
        array(&data["chapters"])?.iter().collect()
    } else if MODULE == "toonbr" && mode == "search" {
        array(&data["data"])?.iter().collect()
    } else if MODULE == "bigsolo" && mode == "popular" {
        array(&data["reco"])?.iter().collect::<Vec<_>>()
    } else {
        array(pointer(&data, array_path)?)?
            .iter()
            .collect::<Vec<_>>()
    };
    if MODULE == "bigsolo" && mode != "popular" {
        items.extend(array(&data["os"])?);
        items.sort_by_key(|v| std::cmp::Reverse(number(v, "last_chapter/timestamp")));
    }
    if MODULE == "yuriisland" {
        let genres = filter_text(f, "_genre");
        let status = filter_text(f, "_status");
        items.retain(|v| {
            (genres.is_empty() || list(&v["genres"], "").iter().any(|g| g == genres))
                && (status.is_empty() || v["status"] == status)
        });
        match if mode == "search" {
            filter_text(f, "_sort")
        } else {
            mode
        } {
            "latest" => items.sort_by_key(|v| std::cmp::Reverse(value(v, "updated"))),
            "title" => items.sort_by_key(|v| value(v, "title")),
            _ => items.sort_by_key(|v| std::cmp::Reverse(number(v, "views"))),
        }
    }
    if MODULE == "colorcitoscan" {
        let genres = filter_text(f, "_genres");
        let state = filter_text(f, "_state");
        items.retain(|v| {
            let names: Vec<_> = v["genders"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|g| g["gender"]["name"].as_str())
                .collect();
            (state.is_empty() || value(v, "state_id").as_deref() == Some(state))
                && genres
                    .split(',')
                    .map(str::trim)
                    .all(|s| s.is_empty() || names.contains(&s))
        });
        match if mode == "search" {
            filter_text(f, "_sort")
        } else {
            mode
        } {
            "latest" => items.sort_by_key(|v| std::cmp::Reverse(value(v, "actualizacionCap"))),
            "title" => items.sort_by_key(|v| value(v, "name")),
            _ => items.sort_by_key(|v| std::cmp::Reverse(number(v, "trending/visitas"))),
        }
    }
    if MODULE == "mangashiina" {
        items.retain(|v| {
            let t = filter_text(f, "_type");
            let g = filter_text(f, "_genre");
            (t.is_empty() || v["tipo"] == t)
                && (g.is_empty() || list(&v["genres"], "").iter().any(|n| n == g))
        });
        match if mode == "search" {
            filter_text(f, "_sort")
        } else {
            mode
        } {
            "popular" => items.sort_by_key(|v| std::cmp::Reverse(number(v, "totalViews"))),
            "latest" => items.sort_by_key(|v| std::cmp::Reverse(value(v, "latest_update_at"))),
            "newest" => items.sort_by_key(|v| std::cmp::Reverse(value(v, "published_at"))),
            _ => items.sort_by_key(|v| value(v, "titulo")),
        }
    }
    if MODULE == "platinumlilyscan" {
        if mode == "popular" {
            items.sort_by_key(|v| std::cmp::Reverse(number(v, "_count/bookmarks")));
        } else {
            items.sort_by_key(|v| std::cmp::Reverse(value(v, "updatedAt")));
        }
    }
    if matches!(MODULE, "dynasty" | "eshadow") {
        let order = match mode {
            "popular" => "popular",
            "latest" if MODULE == "dynasty" => "newest",
            "latest" => "updated",
            _ => filter_text(f, if MODULE == "eshadow" { "_sort" } else { "sort" }),
        };
        match order {
            "popular" => items.sort_by_key(|v| {
                std::cmp::Reverse(number(
                    v,
                    if MODULE == "eshadow" {
                        "reads"
                    } else {
                        "views"
                    },
                ))
            }),
            "az" | "title" => items.sort_by_key(|v| value(v, title)),
            "newest" => items.sort_by_key(|v| std::cmp::Reverse(value(v, "updated_at"))),
            "rating" => items.sort_by(|a, b| {
                b["rating"]
                    .as_f64()
                    .partial_cmp(&a["rating"].as_f64())
                    .unwrap_or(std::cmp::Ordering::Equal)
            }),
            _ => {}
        }
    }
    if MODULE == "shadowmanga" && mode == "search" {
        let excluded = filter_text(f, "_exclude");
        items.retain(|v| {
            !list(&v["generos"], "")
                .iter()
                .any(|g| excluded.split(',').any(|x| x.trim() == g))
        });
        items.sort_by_key(|v| string(&v["titulo"]));
    }
    let mut seen = BTreeSet::new();
    let mut books = vec![];
    for row in items {
        if MODULE == "fokascans" && !matches!(row["type"].as_str(), Some("manga" | "sbs")) {
            continue;
        }
        if MODULE == "minuscreators"
            && !matches!(row["tipoEntrega"].as_str(), Some("comic" | "manga"))
        {
            continue;
        }
        if MODULE == "dynasty"
            && value(row, "type").is_some_and(|v| v.to_lowercase().contains("novel"))
        {
            continue;
        }
        let mut slug = value(row, id).ok_or(BAD)?;
        if matches!(MODULE, "hentaizonebeta" | "manhwaweb") {
            slug = slug
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .ok_or(BAD)?
                .into();
        }
        validate(&slug)?;
        let label = value(row, title).ok_or(BAD)?;
        if !matches!(MODULE, "hentaizonebeta" | "lycantoons" | "spicyscan")
            && mode == "search"
            && !template.contains("{query}")
            && !q.is_empty()
            && !label.to_lowercase().contains(&q.to_lowercase())
            && !list(&row["altTitles"], "")
                .iter()
                .any(|s| s.to_lowercase().contains(&q.to_lowercase()))
            && !value(row, "original|altTitles")
                .is_some_and(|v| v.to_lowercase().contains(&q.to_lowercase()))
        {
            continue;
        }
        if seen.insert(slug.clone()) {
            books.push(book(&slug, &label, art(row, poster).as_deref())?);
        }
    }
    let has_next_page = (MODULE == "mangaflix"
        && mode == "search"
        && q.is_empty()
        && data["data"].as_array().is_some_and(|v| v.len() == 20)
        || more(&data, n, last)
        || MODULE == "lycantoons" && data["pagination"]["hasNextPage"] == true)
        && (MODULE != "hentaizonebeta" || n < 8 && string(&data["next_cursor"]).is_some());
    Ok(BookPage {
        books,
        has_next_page,
    })
}

fn banchan(url: &str, n: u32, mode: &str, q: &str, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let start = (n as usize - 1) * 20;
    let mut books = vec![];
    if mode == "latest" {
        let data = load(&url.replace("{start}", &start.to_string()))?;
        let list = array(&data)?;
        if list.is_empty() {
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
        let mut ids = vec![];
        for chapter in list {
            let id = clean(required(&chapter["webtoon_id"])?)?;
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        let rows = load(&format!(
            "{SITE}/api/data/webtoons?select=*&id=in.({})",
            ids.join(",")
        ))?;
        for id in ids {
            if let Some(row) = array(&rows)?.iter().find(|v| v["id"] == id) {
                books.push(book(
                    id,
                    required(&row["title"])?,
                    row["cover_url"].as_str(),
                )?);
            }
        }
        return Ok(BookPage {
            books,
            has_next_page: list.len() == 20,
        });
    }
    let data = load(url)?;
    let available: BTreeSet<_> = array(&data["publishedWebtoonIds"])?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let views: std::collections::BTreeMap<_, _> = array(&data["dailyTopViews"])?
        .iter()
        .filter_map(|v| Some((v["webtoon_id"].as_str()?, number(v, "view_count")?)))
        .collect();
    let mut items: Vec<_> = array(&data["webtoons"])?
        .iter()
        .filter(|v| {
            let genres = list(&v["genres"], "");
            v["id"].as_str().is_some_and(|id| available.contains(id))
                && ["title", "alt_title"].iter().any(|&k| {
                    v[k].as_str()
                        .is_some_and(|s| fold_latin(s).contains(&fold_latin(q)))
                })
                && filter_text(filters, "_genres")
                    .split(',')
                    .all(|t| t.trim().is_empty() || genres.iter().any(|s| s == t.trim()))
        })
        .collect();
    if mode == "popular" {
        items.sort_by_key(|v| {
            std::cmp::Reverse((
                views
                    .get(v["id"].as_str().unwrap_or_default())
                    .copied()
                    .unwrap_or(0),
                string(&v["updated_at"]),
            ))
        });
    } else {
        items.sort_by_key(|v| string(&v["title"]));
    }
    for item in items.iter().skip(start).take(20) {
        books.push(book(
            clean(required(&item["id"])?)?,
            required(&item["title"])?,
            item["cover_url"].as_str(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: items.len() > start + 20,
    })
}

fn library_item<'a>(data: &'a Value, path: &str) -> ResultOf<&'a Value> {
    let key = if MODULE == "fokascans" {
        "library"
    } else {
        "works"
    };
    let row = array(&data[key])?
        .iter()
        .find(|v| v["id"] == path)
        .ok_or(BAD)?;
    if MODULE == "fokascans" && !matches!(row["type"].as_str(), Some("manga" | "sbs")) {
        return Err(DENIED.into());
    }
    Ok(row)
}

// When an endpoint echoes an identifier it must describe the requested
// work. List-only DTOs on some deployments omit it.
fn check_work(path: &str, data: &Value) -> ResultOf<()> {
    let field = match MODULE {
        "dynasty" | "brscans" | "insanosscan" => "id",
        "cerisescans" | "geasscomics" => "slug",
        "dropescan" => "ObraId",
        _ => return Ok(()),
    };
    if data.get(field).is_some() && value(data, field).as_deref() != Some(path) {
        return Err(DENIED.into());
    }
    Ok(())
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    if MODULE == "lectormangalat" {
        return lat::details(path);
    }
    if MODULE == "bdplus" {
        return french::details(path);
    }
    if MODULE == "shadowmanga" && path.starts_with("ext/") {
        return describe_api(path, &es::shadow(path)?);
    }
    let [route, object, ..] = CONFIG.details;
    let response = load(&endpoint(route, path, "", 1, ""))?;
    let data = if matches!(MODULE, "fokascans" | "yuriisland") {
        library_item(&response, path)?
    } else if MODULE == "dynasty" && response.get("data").is_none() {
        &response
    } else {
        pointer(&response, object)?
    };
    check_work(path, data)?;
    if MODULE == "megabanana" {
        return es::banana_details(path, data);
    }
    if MODULE == "minuscreators" && !matches!(data["tipoEntrega"].as_str(), Some("comic" | "manga"))
    {
        return Err(DENIED.into());
    }
    describe_api(path, data)
}

fn describe_api(path: &str, data: &Value) -> ResultOf<BookDetails> {
    let [_, _, title, poster, synopsis, author, status, genres, label] = CONFIG.details;
    if MODULE == "taimumangas" && data["adult"] == true && !crate::MATURE {
        return Err(DENIED.into());
    }
    let mut authors = Vec::new();
    for name in author.split('|').filter(|v| !v.is_empty()) {
        if let Some(value) = value(data, name) {
            authors.push(value);
        } else {
            authors.extend(list(&data[name], "name"));
        }
    }
    if MODULE == "rocksmanga" {
        authors.extend(list(&data["artists"], "name"));
    }
    if MODULE == "mangasoriginesfr" {
        authors = list(&data["auteurs"], "");
        authors.extend(list(&data["artistes"], ""));
    }
    if MODULE == "aniverse" {
        authors = list(&data["authors"], "");
        authors.extend(list(&data["artists"], ""));
    }
    if MODULE == "yomumangas" {
        authors = list(&data["authors"], "");
    }
    if MODULE == "dropescan" {
        authors = list(&data["Authors"], "AuthorName");
        authors.extend(list(&data["Artists"], "ArtistName"));
    }
    let mut tags = if MODULE == "iimanga" {
        data["genreLabels"]
            .as_object()
            .into_iter()
            .flat_map(|v| v.values())
            .filter_map(string)
            .collect()
    } else if MODULE == "colorcitoscan" {
        data["genders"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| string(&v["gender"]["name"]))
            .collect()
    } else if MODULE == "platinumlilyscan" {
        data["genres"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| string(&v["genre"]["name"]))
            .collect()
    } else {
        list(&data[genres], label)
    };
    let mut description = value(data, synopsis);
    if MODULE == "mangashiina" {
        if let Some(kind) = value(data, "tipo").filter(|v| !tags.contains(v)) {
            tags.insert(0, kind);
        }
        if let (Some(text), Some(title)) = (&mut description, value(data, "titulo")) {
            *text = text.strip_prefix(&title).unwrap_or(text).trim().to_owned();
        }
    }
    if MODULE == "shadowmanga" {
        tags = value(data, "generos")
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect();
    }
    if MODULE == "zonatmoto" {
        tags = es::zona_genres(data);
    }
    if MODULE == "minuscreators" {
        tags = es::minus_genres(data);
    }
    let other = match MODULE {
        "fokascans" => list(&data["altTitles"], "").join(", "),
        "mangashiina" => value(data, "titulo_original").unwrap_or_default(),
        "manhwaweb" => value(data, "_name").unwrap_or_default(),
        "yuriisland" => value(data, "original").unwrap_or_default(),
        _ => String::new(),
    };
    detail_line(&mut description, "Otros títulos", &other);
    let aliases = match MODULE {
        "iimanga" => list(&data["altNames"], "").join("، "),
        "arabtoons" => value(data, "alternativeTitle").unwrap_or_default(),
        "mangatuk" => value(data, "associatedNames").unwrap_or_default(),
        "mangaswat" => value(data, "alternative")
            .unwrap_or_default()
            .replace('|', "، "),
        "rocksmanga" => {
            let raw = value(data, "alternative_titles").unwrap_or_default();
            if raw.starts_with('[') {
                serde_json::from_str::<Value>(&raw)
                    .ok()
                    .map(|v| list(&v, "title").join("، "))
                    .unwrap_or_default()
            } else {
                raw
            }
        }
        _ => String::new(),
    };
    detail_line(&mut description, "أسماء أخرى", &aliases);
    let state = value(data, status);
    let state = match (MODULE, state.as_deref()) {
        ("zonatmoto", _) => es::zona_status(data),
        ("minuscreators", _) => data["serieConcluida"].as_bool().map(|done| {
            if done {
                "Completed".into()
            } else {
                "Ongoing".into()
            }
        }),
        ("mangaswat", Some("79")) | ("arabtoons", Some("1")) => Some("Ongoing".into()),
        ("mangaswat", Some("80")) | ("arabtoons", Some("2")) => Some("Completed".into()),
        ("mangaswat", Some("81")) | ("arabtoons", Some("4")) => Some("On hiatus".into()),
        ("arabtoons", Some("3")) => Some("Cancelled".into()),
        ("mangaswat" | "arabtoons", _) => None,
        _ => state,
    };
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: value(data, title).ok_or(BAD)?,
        cover_url: art(data, poster),
        description,
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        status: state,
        genres: tags,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if MODULE == "lectormangalat" {
        return lat::index(path, n);
    }
    if MODULE == "zonatmoto" {
        return es::zona_index(path, n);
    }
    if MODULE == "shadowmanga" && path.starts_with("ext/") {
        return es::shadow_index(path, n);
    }
    if matches!(MODULE, "dynasty" | "egotoons") {
        return paginated_chapters(path, n);
    }
    if MODULE == "mangaswat" {
        return complete_index(path, n, index_page);
    }
    index_page(path, n)
}

// Pages arrive newest first. Each parsed batch is already oldest first.
// A page of locked rows must not hide older public chapters.
fn paginated_chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if n != 1 {
        return Err("source.removed".into());
    }
    let mut batches = Vec::new();
    let mut keys = BTreeSet::new();
    for page in 1..=8 {
        let mut batch = index_page(path, page)?;
        batch.chapters.retain(|row| keys.insert(row.key.clone()));
        if keys.len() > 4096 {
            return Err(LIMIT.into());
        }
        batches.push(batch.chapters);
        if !batch.has_next_page {
            if keys.is_empty() {
                return Err(DENIED.into());
            }
            return Ok(ChapterPage {
                chapters: batches.into_iter().rev().flatten().collect(),
                has_next_page: false,
            });
        }
    }
    Err(LIMIT.into())
}

fn index_page(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if MODULE == "bdplus" {
        return french::volumes(path, n);
    }
    let [route, object, id_field, title_field, numeral, date, last] = CONFIG.index;
    if n > 1 && !route.contains("{page}") {
        return Err("source.removed".into());
    }
    let mut work = path.to_owned();
    if MODULE == "leituramanga" {
        let detail = load(&endpoint(CONFIG.details[0], path, "", 1, ""))?;
        work = clean(required(&detail["_id"])?)?.to_string();
    }
    if MODULE == "arabtoons" {
        let detail = load(&endpoint(CONFIG.details[0], path, "", 1, ""))?;
        work = scalar(&detail["data"]["mangaDetails"]["id"])?;
        decimal(&work)?;
    }
    let data = load(&endpoint(route, &work, "", n, ""))?;
    if matches!(MODULE, "brscans" | "cerisescans") {
        check_work(path, &data)?;
    } else if MODULE == "geasscomics" {
        check_work(path, &data["data"])?;
    }
    let rows = if MODULE == "fokascans" {
        &library_item(&data, path)?["chapters"]
    } else {
        pointer(&data, object)?
    };
    let mut chapters = vec![];
    let mut seen = BTreeSet::new();
    let mut dates = Vec::new();
    let mut entries: Vec<(Option<String>, &Value)> = if MODULE == "bigsolo" {
        rows.as_object()
            .ok_or(BAD)?
            .iter()
            .map(|(key, v)| (Some(key.clone()), v))
            .collect()
    } else {
        array(rows)?.iter().map(|v| (None, v)).collect()
    };
    let mut published_ids = BTreeSet::new();
    let multi_season = MODULE == "banchanscan"
        && entries
            .iter()
            .filter_map(|(_, v)| v["season"].as_str().filter(|name| !name.trim().is_empty()))
            .collect::<BTreeSet<_>>()
            .len()
            > 1;
    if MODULE == "banchanscan" {
        entries.sort_by(|(_, a), (_, b)| {
            let key = |v: &Value| {
                (
                    number(v, "season").unwrap_or(0),
                    value(v, "chapter_number")
                        .and_then(|s| s.parse::<f64>().ok())
                        .unwrap_or(-1.),
                )
            };
            key(b)
                .partial_cmp(&key(a))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    }
    for (item_key, row) in entries {
        if MODULE == "insanosscan" && value(row, "series_id").as_deref() != Some(path) {
            continue;
        }
        if !readable(row) {
            continue;
        }
        if MODULE == "yuriisland" && row["workId"] != path {
            continue;
        }
        if MODULE == "manhwaweb" {
            let label = scalar(&row["chapter"])?;
            let label = label.strip_suffix(".0").unwrap_or(&label);
            for version in array(&row["versions"])? {
                if !readable(version) {
                    continue;
                }
                let Some(created) = version["create"].as_i64() else {
                    continue;
                };
                let raw = required(&version["link"])?.replace(required(&data["_id"])?, path);
                let id = clean(raw.trim_end_matches('/').rsplit('/').next().ok_or(BAD)?)?;
                if !seen.insert(id.to_string()) {
                    continue;
                }
                let groups = list(&version["joint"], "name").join(", ");
                let mut title = format!("Capítulo {label}");
                if !groups.is_empty() {
                    title.push_str(" - ");
                    title.push_str(&groups);
                }
                let mut entry = chapter(path, id, &title, label.parse().ok())?;
                entry.date_upload = Some(created);
                chapters.push(entry);
            }
            continue;
        }
        let Some(mut id) = item_key.or_else(|| value(row, id_field)) else {
            continue;
        };
        if matches!(
            MODULE,
            "animy"
                | "geasscomics"
                | "sssscanlator"
                | "iimanga"
                | "ortegascans"
                | "leituramanga"
                | "rimuscans"
                | "poseidonscans"
        ) {
            id = id.strip_suffix(".0").unwrap_or(&id).to_owned();
        }
        if MODULE == "sssscanlator" {
            let published = clean(required(&row["id"])?)?;
            if !published_ids.insert(published.to_owned()) {
                continue;
            }
            // Preserve the first chapter key used by the prior draft.
            // Upstream identifies repeated numbers by a distinct episode ID.
            if seen.contains(&id) {
                id.push_str("__");
                id.push_str(published);
            }
        }
        if MODULE == "egotoons" && row["numero_key"].is_null() {
            id = id
                .strip_suffix(".00")
                .or_else(|| id.strip_suffix(".0"))
                .unwrap_or(&id)
                .to_string();
        }
        if MODULE == "iimanga"
            && let Some(team) = value(row, "team/slug")
        {
            id.push_str("__");
            id.push_str(clean(&team)?);
        }
        clean(&id)?;
        if !seen.insert(id.clone()) {
            continue;
        }
        let raw = if MODULE == "bigsolo" {
            Some(id.clone())
        } else {
            value(row, numeral)
        };
        let number = raw.as_deref().and_then(|v| v.parse::<f32>().ok());
        let unit = match crate::LANGUAGE {
            "fr" => "Chapitre",
            "ar" => "الفصل",
            _ => "Capítulo",
        };
        let fallback = raw
            .map(|v| format!("{unit} {}", v.trim_end_matches(".0")))
            .unwrap_or_else(|| unit.to_string());
        let title = match MODULE {
            "banchanscan" => banchan_title(row, multi_season)?,
            "fokascans" if library_item(&data, path)?["type"] == "manga" => {
                let mut label = value(row, numeral)
                    .map_or_else(|| "Capítulo".to_owned(), |n| format!("Cap. {n}"));
                if let Some(name) = value(row, title_field) {
                    label.push_str(": ");
                    label.push_str(&name);
                }
                label
            }
            "dropescan" => match value(row, title_field) {
                Some(title) if title != fallback => format!("{fallback} - {title}"),
                _ => fallback,
            },
            "dynasty" => {
                let subtitle = value(row, title_field).filter(|s| s != "null");
                match (number, subtitle) {
                    (Some(n), Some(s)) => format!("Capítulo {n} - {s}"),
                    (Some(n), None) => format!("Capítulo {n}"),
                    (None, Some(s)) => s,
                    _ => "Capítulo".into(),
                }
            }
            "eshadow" => {
                let num = scalar(&row["number"])?;
                let num = num.strip_suffix(".0").unwrap_or(&num);
                let english = row["language"] == "en";
                let mut label = if english {
                    format!("Chapter {num}")
                } else {
                    format!("الفصل {num}")
                };
                if let Some(subtitle) =
                    value(row, title_field).filter(|v| *v != format!("Chapter {num}"))
                {
                    label.push_str(" - ");
                    label.push_str(&subtitle);
                }
                if english {
                    label.push_str(" · EN");
                }
                label
            }
            "mangaar" => {
                let mut name = fallback;
                if let Some(subtitle) =
                    value(row, title_field).filter(|s| !s.trim().is_empty() && *s != name)
                {
                    name.push_str(" - ");
                    name.push_str(&subtitle);
                }
                let badge = match row["badge_type"].as_str() {
                    Some("translated") => "مترجم",
                    Some("arabic") => "عربي",
                    _ => "إنجليزي",
                };
                format!("{name} · {badge}")
            }
            _ => value(row, title_field).unwrap_or(fallback),
        };
        if MODULE == "brscans" {
            for (key, label) in [
                ("translated", "Português"),
                ("original", "Original"),
                ("raw", "Sem texto"),
            ] {
                chapters.push(chapter(
                    path,
                    &format!("{id}.{key}"),
                    &format!("{title} ({label})"),
                    number,
                )?);
                dates.push(value(row, date).unwrap_or_default());
            }
            continue;
        }
        let mut item = chapter(path, &id, &title, number)?;
        if MODULE == "bigsolo" {
            item.date_upload = row["timestamp"].as_i64().and_then(|t| t.checked_mul(1000));
        }
        chapters.push(item);
        dates.push(value(row, date).unwrap_or_default());
    }
    let has_next_page = more(&data, n, last);
    if chapters.is_empty() && !has_next_page && !matches!(MODULE, "dynasty" | "egotoons") {
        return Err(DENIED.into());
    }
    times(&mut chapters, &dates, None)?;
    if matches!(
        MODULE,
        "shadowmanga"
            | "bigsolo"
            | "toonbr"
            | "mangaar"
            | "mangastop"
            | "saikaiscan"
            | "lycantoons"
            | "manhwaweb"
            | "minuscreators"
            | "fokascans"
            | "yuriisland"
            | "mangotoons"
            | "dropescan"
            | "rimuscans"
            | "poseidonscans"
    ) {
        chapters.sort_by(|a, b| {
            a.number
                .partial_cmp(&b.number)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    } else if !CONFIG.ascending {
        chapters.reverse();
    }
    Ok(ChapterPage {
        chapters,
        has_next_page,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    if MODULE == "lectormangalat" {
        return lat::pages(id);
    }
    if MODULE == "bdplus" {
        return french::pages(id);
    }
    clean(id)?;
    let [route, object, field, order] = CONFIG.reader;
    if MODULE == "brscans" {
        let (chapter, variant) = id.rsplit_once('.').ok_or(BAD)?;
        if !matches!(variant, "translated" | "raw" | "original") {
            return Err(DENIED.into());
        }
        let data = load(&endpoint(route, path, clean(chapter)?, 1, ""))?;
        if !readable(&data) {
            return Err(DENIED.into());
        }
        let mut links = vec![];
        for page in array(&data["pages"])? {
            let images = &page["images"];
            if let Some(link) = string(&images[variant]).or_else(|| string(&images["original"])) {
                links.push(image(SITE, &link)?);
            }
        }
        return direct(links);
    }
    if MODULE == "mangaar" {
        let chapters = load(&endpoint(CONFIG.index[0], path, "", 1, ""))?;
        let row = array(&chapters["chapters"])?
            .iter()
            .find(|r| string(&r["id"]).as_deref() == Some(id) && readable(r))
            .ok_or(DENIED)?;
        let mut links = Vec::new();
        if row["badge_type"] != "translated"
            && let Some(proxy) = string(&row["mangadex_chapter_id"])
        {
            let result = load(&format!(
                "{SITE}/api/public/chapter-by-id/{}/pages",
                clean(&proxy)?
            ))?;
            for item in array(&result["pages"])? {
                links.push(image(SITE, required(&item["url"])?)?);
            }
        } else {
            let number = scalar(&row["episode_number"])?;
            let number = clean(number.strip_suffix(".0").unwrap_or(&number))?;
            let result = load(&endpoint(route, path, number, 1, ""))?;
            for item in array(&result["pages"])? {
                links.push(image(SITE, required(item)?)?);
            }
        }
        return direct(links);
    }
    if MODULE == "yomumangas" {
        let info = load(&endpoint(CONFIG.details[0], path, "", 1, ""))?;
        let slug = clean(required(&info["manga"]["slug"])?)?;
        let doc = page(&format!("{SITE}/mangas/{path}/{slug}/{id}"))?;
        let mut links = Vec::new();
        for s in doc.outer_html().split("b2://chapters/").skip(1) {
            let rest = s.split(['"', '\\']).next().ok_or(BAD)?;
            links.push(image(
                "https://b2.yomumangas.com",
                &format!("/chapters/{rest}"),
            )?);
        }
        return direct(links);
    }
    if MODULE == "egotoons" {
        let index = load(&endpoint(route, path, id, 1, ""))?;
        let selected = &index["capitulo"];
        let selected_number = value(selected, "numero_key").or_else(|| {
            let raw = value(selected, "numero")?;
            Some(
                raw.strip_suffix(".00")
                    .or_else(|| raw.strip_suffix(".0"))
                    .unwrap_or(&raw)
                    .to_owned(),
            )
        });
        if !readable(selected)
            || selected_number
                .as_deref()
                .is_some_and(|number| number != id)
        {
            return Err(DENIED.into());
        }
        let chapter = scalar(&selected["id"])?;
        decimal(&chapter)?;
        let mut offset = 0;
        let mut links = std::collections::BTreeMap::new();
        for _ in 0..8 {
            let part = load(&format!(
                "https://api.egotoons.com/api/leitor/capitulos/{chapter}/manifest?offset={offset}&limit=24"
            ))?;
            for page in array(&part["pages"])? {
                let position = number(page, "index").ok_or(BAD)?;
                let url = image("https://api.egotoons.com", required(&page["url"])?)?;
                if links.get(&position).is_some_and(|known| known != &url) {
                    return Err(BAD.into());
                }
                links.insert(position, url);
            }
            let Some(next) = number(&part, "nextOffset") else {
                return direct(links.into_values().collect());
            };
            if next <= offset {
                return Err(BAD.into());
            }
            offset = next;
        }
        return Err(LIMIT.into());
    }
    let data = if MODULE == "shadowmanga" && path.starts_with("ext/") && crate::MATURE {
        load(&format!("{SITE}/api/series-locales/{path}/paginas"))?
    } else if MODULE == "sssscanlator" {
        let label = id.split_once("__").map_or(id, |(number, _)| number);
        load(&endpoint(route, path, clean(label)?, 1, ""))?
    } else if MODULE == "lycantoons" {
        let doc = page(&format!("{SITE}/series/{path}/{id}"))?;
        let key = payload(&doc, &["/capituloId"])?;
        load(&endpoint(
            route,
            path,
            decimal(&scalar(&key["capituloId"])?)?,
            1,
            "",
        ))?
    } else if MODULE == "iimanga" {
        let (number, team) = id.split_once("__").unwrap_or((id, ""));
        let mut link = endpoint(route, path, number, 1, "");
        if !team.is_empty() {
            parameter(&mut link, "team", team);
        }
        load(&link)?
    } else {
        load(&endpoint(route, path, id, 1, ""))?
    };
    if MODULE == "eshadow"
        && (!readable(&data["chapter"])
            || value(&data["chapter"], "id")
                .as_deref()
                .is_some_and(|other| other != id))
    {
        return Err(DENIED.into());
    }
    if MODULE == "lectortmoonlineunoriginal" && data["data"]["manga"]["slug"].as_str() != Some(path)
    {
        return Err(BAD.into());
    }
    if MODULE == "megabanana" && string(&data["currentChapter"]).as_deref() != Some(id) {
        return Err("source.removed".into());
    }
    if MODULE == "minuscreators" {
        let current = &data["obra"]["capituloActual"];
        if current["bloqueado"] != false
            || string(&current["numeroCapitulo"]).as_deref() != Some(id)
        {
            return Err(DENIED.into());
        }
        let mut links = vec![];
        if let Some(cover) = value(current, "portadaLectura|miniatura").or_else(|| {
            if id == "1" {
                string(&data["obra"]["portada"])
            } else {
                None
            }
        }) {
            links.push(image(SITE, &cover)?);
        }
        for item in array(&data["obra"]["paginas"])? {
            let link = image(SITE, required(&item["imagen"])?)?;
            if links.last() != Some(&link) {
                links.push(link);
            }
        }
        return direct(links);
    }
    if MODULE == "spicyscan" {
        let links: Vec<String> =
            serde_json::from_str(required(&data["pageches"]["urlImg"])?).map_err(|_| BAD)?;
        return direct(links);
    }
    let pages = if MODULE == "fokascans" || MODULE == "yuriisland" {
        let list = if MODULE == "fokascans" {
            &library_item(&data, path)?["chapters"]
        } else {
            &data["chapters"]
        };
        let chapter = array(list)?
            .iter()
            .find(|v| {
                v["id"] == id && (MODULE == "fokascans" || v["workId"] == path) && readable(v)
            })
            .ok_or(DENIED)?;
        array(&chapter["pages"])?
    } else if MODULE == "platinumlilyscan" {
        let row = array(&data["chapters"])?
            .iter()
            .find(|v| string(&v["id"]).as_deref() == Some(id) && readable(v))
            .ok_or(DENIED)?;
        array(&row["pages"])?
    } else {
        array(pointer(&data, object)?)?
    };
    let mut ordered: Vec<_> = pages.iter().collect();
    if !order.is_empty() {
        ordered.sort_by_key(|v| number(v, order));
    }
    let mut urls = vec![];
    for row in ordered {
        let raw = value(row, field).ok_or(BAD)?;
        if MODULE == "manhwaweb" && !raw.starts_with("https://") {
            continue;
        }
        let src = if MODULE == "manhastro" {
            let entry = &data["data"]["chapter"];
            let base = required(&entry["baseUrl"])?;
            origin(base)?;
            format!(
                "{}/{}/{}",
                base.trim_end_matches('/'),
                clean(required(&entry["hash"])?)?,
                clean(&raw)?
            )
        } else if MODULE == "leituramanga" {
            image(crate::ORIGINS[2], &raw)?
        } else if MODULE == "dropescan" {
            image("https://bucket-1.dropescan.com", &raw)?
        } else if MODULE == "yuriisland" {
            format!("{SITE}/api/media/{}", clean(&raw)?)
        } else if MODULE == "zonatmoto" {
            let folder = required(&data["data"]["chapter"]["jit"])?.trim_matches('/');
            for part in folder.split('/') {
                clean(part)?;
            }
            format!("https://cdn.zonatmo.to/manga/{folder}/{}", clean(&raw)?)
        } else if MODULE == "mangotoons" && raw.starts_with('/') {
            image("https://cdn.mangotoons.com", &raw)?
        } else if MODULE == "saikaiscan" {
            image(crate::ORIGINS[2], &raw)?
        } else if MODULE == "alkhariqun" {
            image(SITE, &format!("/storage/{raw}"))?
        } else if MODULE == "mangaswat" {
            swat(&raw)?
        } else if MODULE == "ariatoon" {
            image(
                "https://api.ariatoon.com/uploads",
                raw.trim_start_matches('/'),
            )?
        } else if MODULE == "toonbr" {
            image("https://cdn2.toonbr.com", &raw)?
        } else if MODULE == "arabtoons" {
            let series = clean(required(&data["data"]["mangaDir"])?)?;
            let folder = clean(required(&data["data"]["chapterDir"])?)?;
            format!("{SITE}/storage/mangas/{series}/{folder}/{}", clean(&raw)?)
        } else if MODULE == "scanhentaimenu" && !raw.starts_with("https://") {
            image("https://reader.hentai.gifts", raw.trim_start_matches('/'))?
        } else {
            image(SITE, &raw)?
        };
        urls.push(src);
    }
    direct(urls)
}
