// SPDX-License-Identifier: Apache-2.0
// Keiyoushi MangaThemesia, MangaThemesiaAlt and paid chapter helper.
use super::*;

const IMG: &[&str] = &["data-lazy-src", "data-src", "data-cfsrc", "src"];
const LOCKS: &str = "a[data-bs-target], a[data-coin], .locked-badge, span[data-mrh-locked], .text-gold, .wmcp-paywall-wrapper";
const STATUS: &[&str] = &["All", "ongoing", "completed", "hiatus", "dropped"];
const TYPES: &[&str] = &["All", "Manga", "Manhwa", "Manhua", "Comic"];
const ORDER: &[&str] = &["Default", "title", "titlereverse", "update", "latest", "popular"];

pub fn filters() -> Vec<FilterDef> {
    if SLUG == "mangacan" { return vec![]; }
    let mut defs = vec![
        choice("status", "Status", if SLUG == "manhwadesu" { &STATUS[..4] } else { STATUS }),
        choice("type", "Type", TYPES),
        choice("order", "Order", if SLUG == "comicasura" { &["Default","name_desc","latest","rating"] } else { ORDER }),
        input("genres", "Genre IDs (comma-separated, prefix exclusions with -)"),
    ];
    if !matches!(SLUG, "rokaricomics" | "comicasura") {
        defs.extend([input("author", "Author"), input("yearx", "Year")]);
    }
    if !PROJECT.is_empty() { defs.push(FilterDef::Toggle { id:"project".into(), label:"Projects".into(), default:false }); }
    defs
}

fn url(listing: &str, q: &str, n: u32, f: &[FilterValue]) -> Reply<String> {
    let special = SLUG == "comicasura";
    let dir = if !PROJECT.is_empty() && field(f, "project") == "true" { PROJECT } else { DIRECTORY };
    let mut args = vec![];
    let mut base = format!("{BASE}{dir}/");
    if SLUG == "mangacan" {
        return Ok(if q.is_empty() { format!("{BASE}/") } else {
            format!("{BASE}/cari/{}/{n}.html", encode(&q.split_whitespace().collect::<Vec<_>>().join("-").to_lowercase()))
        });
    }
    if SLUG == "rokaricomics" && !q.is_empty() && f.iter().all(|v| matches!(v.value.as_str(), "" | "All" | "Default")) {
        return Ok(format!("{BASE}/page/{n}/?s={}", encode(q)));
    }
    if SLUG == "sushiscan" && listing == "search" {
        base = format!("{BASE}/page/{n}/");
        args.push(format!("s={}", encode(q)));
    } else {
        if special { base = format!("{BASE}/advanced-search/"); }
        if !q.is_empty() { args.push(format!("{}={}", if special { "name" } else { "title" }, encode(q))); }
        args.push(format!("page={n}"));
    }
    for key in ["author", "yearx", "status", "type", "order"] {
        let val = match (key, listing, special) {
            ("order", "popular", false) => "popular",
            ("order", "latest", false) => "update",
            ("order", "popular", true) => "rating",
            ("order", "latest", true) => "latest",
            _ => field(f, key),
        };
        if matches!(val, "" | "All" | "Default") { continue; }
        let param = if special && key == "order" { "sort" } else { key };
        let val = if special && key == "type" { val.to_lowercase() } else { val.to_string() };
        args.push(format!("{param}={}", encode(&val)));
    }
    let genres: Vec<_> = field(f,"genres").split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
    if special && !genres.is_empty() {
        args.push(format!("genres={}", encode(&genres.join("_"))));
    } else {
        args.extend(genres.iter().map(|g| format!("genre%5B%5D={}", encode(g))));
    }
    Ok(format!("{base}?{}", args.join("&")))
}

fn permanent(key: &str) -> String {
    if !DYNAMIC { return key.to_owned(); }
    let slug = key.trim_end_matches('/').rsplit('/').next().unwrap_or_default();
    let id = slug.split_once('-').filter(|(p,_)| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())).map_or(slug, |(_,s)| s);
    format!("{BASE}{DIRECTORY}/{id}/")
}

fn series(key: &str) -> Reply<Node> {
    if DYNAMIC {
        let base = format!("{BASE}{DIRECTORY}/list-mode/");
        for a in document(&base)?.select("div#content div.soralist ul li a.series")? {
            let Some(href) = a.attr("href") else { continue };
            let Ok(current) = link(&base, &href) else { continue };
            if permanent(&current) == key { return document(&current); }
        }
    }
    document(key)
}

pub fn browse(listing: &str, q: &str, n: u32, f: &[FilterValue]) -> Reply<BookPage> {
    let url = url(listing,q,n,f)?;
    let doc = document(&url)?;
    let mut books = vec![];
    for row in doc.select(CARDS)? {
        if matches!(SLUG,"violetscans"|"moondaisyscans"|"tsundokutraducoes") && row.select_first(".novelabel")?.is_some() { continue; }
        let href = if SLUG == "comicasura" { row.attr("href") } else { row.select_first("a")?.and_then(|a| a.attr("href")) };
        let Some(href) = href else { continue };
        let Ok(key) = link(&url, &href) else { continue };
        let img = row.select_first(if SLUG == "komikstation" { "img.ts-post-image" } else { "img" })?;
        let title = if SLUG == "comicasura" { img.as_ref().and_then(|i| i.attr("title")) }
            else { label(&row, ".bigor .tt, h3 a")?.or(row.select_first("a")?.and_then(|a| a.attr("title"))) };
        if let Some(title) = title {
            books.push(BookItem { title, key: permanent(&key), author:None, cover_url:cover(&url,img.and_then(|i|attr(&i,IMG))) });
        }
    }
    let next = if SLUG == "comicasura" { "a img[alt=Next]" } else { "div.pagination .next, div.hpage .r" };
    Ok(BookPage { books, has_next_page: doc.select_first(next)?.is_some() && !(SLUG == "mangacan" && q.is_empty()) })
}

fn fact(doc: &Node, names: &[&str]) -> Reply<Option<String>> {
    for row in doc.select(".infotable tr, .tsinfo .imptdt, .fmed")? {
        let text = row.text().to_lowercase();
        if names.iter().any(|s| text.trim().starts_with(s)) {
            return label(&row, "td:last-child, i, b + span");
        }
    }
    Ok(None)
}

pub fn details(key: &str) -> Reply<BookDetails> {
    let doc = series(key)?;
    let info = first(&doc, DETAILS)?;
    let title = first(&info, TITLE)?.text();
    let status = match SLUG {
        "lavascans" => label(&info, ".status-badge-lux")?,
        "manhwadesu" => label(&info, ".md-pill-st")?,
        _ => fact(&info, &["status","statut","durum","連載状況","estado","الحالة","حالة العمل","สถานะ","stato","statüsü"])?,
    };
    let author = if SLUG == "manhwadesu" { label(&info, ".md-sh-by strong")? }
        else { fact(&info, &["author","auteur","autor","المؤلف","mangaka","seniman","pengarang","yazar","ผู้แต่ง","นักเขียน"])? };
    Ok(BookDetails {
        key:key.into(), title:title.trim_start_matches("Mangacanblog ").into(), author, status,
        genres:labels(&info, GENRES)?, description:label(&info, SUMMARY)?,
        cover_url:cover(key,info.select_first(POSTER)?.and_then(|n|attr(&n,IMG))),
    })
}

pub fn chapters(key: &str) -> Reply<Vec<ChapterItem>> {
    let doc = series(key)?;
    let mut out = vec![];
    for row in doc.select(CHAPTERS)? {
        if row.attr("class").is_some_and(|c| c.split_whitespace().any(|v| matches!(v,"locked"|"chapter-is-locked")))
            || row.select_first(LOCKS)?.is_some() || (SLUG == "violetscans" && row.select_first("svg")?.is_some()) { continue; }
        if SLUG == "ragescans" && row.select_first(".chbox .eph-num")?.is_none() { continue; }
        let Some(a) = row.select_first("a[href]")? else { continue };
        let Some(href) = a.attr("href") else { continue };
        let Ok(url) = link(key,&href) else { continue };
        let name = label(&row, ".lch a, .chapternum, .ch-num, .text-sm.text-white")?.unwrap_or_else(||a.text());
        let mut item = chapter(url,name)?;
        if let Some(date) = row.select_first(".chapterdate, .ch-date")? {
            item.date_upload = utilities::date(&date.attr("datetime").unwrap_or_else(||date.text())).ok();
        }
        item.number = row.attr("data-num").and_then(|s| s.parse::<f32>().ok()).filter(|v| v.is_finite());
        out.push(item);
    }
    if !matches!(SLUG,"flashmanga"|"singmanga"|"noxsubs") { out.reverse(); }
    Ok(out)
}

fn script_pages(body: &str) -> Reply<Vec<String>> {
    for key in ["images", "imageUrls"] {
        for (at, _) in body.match_indices(key).take(128) {
            let tail = body[at+key.len()..].trim_start_matches(['"', '\'']).trim_start();
            let Some(data) = tail.strip_prefix([':', '=']) else { continue };
            if let Some(Ok(list)) = serde_json::Deserializer::from_str(data).into_iter::<Vec<String>>().next() {
                return Ok(list);
            }
        }
    }
    Err(INVALID.into())
}

pub fn pages(key: &str) -> Reply<Vec<String>> {
    let body = get(key)?;
    let doc = Node::parse(&body)?;
    if doc.select_first("#readerarea .wmcp-paywall-wrapper")?.is_some() { return Err("source.subscription".into()); }
    let mut urls = images(&doc, key, PAGES, IMG)?;
    if urls.is_empty() {
        let script = doc.select_first("script[src^='data:text/javascript;base64,dHNfcmVhZGVyLnJ1bih7']")?;
        let text = if let Some(data) = script.and_then(|s| s.attr("src")) {
            use base64::Engine;
            let (_, encoded) = data.split_once(',').ok_or(INVALID)?;
            let bytes = base64::engine::general_purpose::STANDARD.decode(encoded).map_err(|_| INVALID)?;
            String::from_utf8(bytes).map_err(|_| INVALID)?
        } else { body };
        urls = script_pages(&text)?.iter().map(|s| absolute(key,s)).collect::<Reply<_>>()?;
    }
    if matches!(SLUG,"flashmanga"|"singmanga") {
        for url in &mut urls {
            if let Some(path) = url.strip_prefix("https://flash-manga.com/") {
                *url = format!("https://flash-manga.net/{path}");
            }
        }
    }
    if SLUG == "strayfansub" && urls == [format!("{BASE}/wp-content/uploads/2026/04/WhatsApp-Image-2026-04-16-at-2.10.41-AM-2-266x150.jpeg")] {
        return Err("source.unavailable".into());
    }
    Ok(urls)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plain_reader_json_preserves_page_order() {
        let list = script_pages(r#"ts_reader.run({"sources":[{"images":["/10.png","/2.png"]}]});"#).expect("plain list");
        assert_eq!(list, ["/10.png", "/2.png"]);
        assert!(script_pages("images: [dynamic()]").is_err());
    }
}
