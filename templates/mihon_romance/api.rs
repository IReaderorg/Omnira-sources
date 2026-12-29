//! Anonymous JSON feeds with separately bound chapter indexes.
//! See guest roots for upstream Keiyoushi extension paths (Apache-2.0).
use crate::{reader::*, shared::*, MODULE, SITE, CONFIG};
use std::collections::BTreeSet;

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

pub fn filters() -> Vec<FilterDef> { option_fields(CONFIG.filters) }
pub fn validate(path: &str) -> ResultOf<()> { clean(path).map(|_| ()) }

fn endpoint(route: &str, key: &str, id: &str, n: u32, q: &str) -> String {
    let path = params(route,n,q).replace("{work}",key).replace("{chapter}",id)
        .replace("{offset30}",&((n-1)*30).to_string())
        .replace("{zero}",&(n-1).to_string()).replace("{offset24}",&((n-1)*24).to_string());
    if path.starts_with("https://") { path } else { format!("{SITE}{path}") }
}

fn load(url: &str) -> ResultOf<Value> {
    let data = json(url)?;
    if data["success"] == false { return Err("source.unavailable".into()); }
    Ok(data)
}

fn pointer<'a>(data: &'a Value, path: &str) -> ResultOf<&'a Value> {
    data.pointer(path).ok_or_else(|| BAD.into())
}

fn value(row: &Value, key: &str) -> Option<String> {
    if key.is_empty() { return None; }
    if key == "." { return string(row); }
    key.split('|').find_map(|name| string(row.pointer(&format!("/{name}"))?))
}

fn number(row: &Value, key: &str) -> Option<u64> {
    value(row, key)?.parse().ok()
}

fn art(row: &Value, field: &str) -> Option<String> {
    let mut path = value(row,field)?;
    if MODULE == "ariatoon" { path = format!("https://api.ariatoon.com/uploads/{}",path.trim_start_matches('/')); }
    if MODULE == "toonbr" { path = format!("https://cdn2.toonbr.com/{}",path.trim_start_matches('/')); }
    if MODULE == "arabtoons" { path = format!("{SITE}/storage/covers/lg/{}",clean(&path).ok()?); }
    if MODULE == "eshadow" {
        let mut url = format!("{SITE}/api/img");
        parameter(&mut url, "src", &path);
        path = format!("{url}&w=560&q=80");
    }
    if MODULE == "scanhentaimenu" && !path.starts_with("/covers/") && !path.starts_with("https://") {
        path = image("https://reader.hentai.gifts", path.trim_start_matches('/')).ok()?;
    }
    cover(Some(&path))
}

fn more(data: &Value, n: u32, key: &str) -> bool {
    match key {
        "" => false,
        "size20" => data["data"].as_array().is_some_and(|items| items.len() == 20),
        "total/30" => data["total"].as_u64().is_some_and(|count| count > u64::from(n)*30),
        "total/24" => data["total"].as_u64().is_some_and(|count| count > u64::from(n)*24),
        _ => data.pointer(key).and_then(|v| string(v)?.parse::<u32>().ok()).is_some_and(|last| last > n)
            || data.pointer(key).and_then(Value::as_bool) == Some(true),
    }
}

fn readable(row: &Value) -> bool {
    if MODULE == "insanosscan" && row["is_unlocked"] != true { return false; }
    if MODULE == "mangashiina" && row["is_paid"] != false { return false; }
    if MODULE == "mangatuk" && !row["coinAccess"].is_null() && row["coinAccess"]["locked"] != false { return false; }
    if MODULE == "aralosbd" && row["chapter_released"] != 1 { return false; }
    if MODULE == "bigsolo" && (row["licensed"] == true || row["source"].is_null()) { return false; }
    !["locked","is_locked","isLocked","premium","isPremium","is_premium","paid","is_paid","requiresLogin"]
        .iter().any(|&k| row.get(k).is_some_and(|v| !v.is_null() && v != false && v != 0 && v != "0" && v != "false"))
        && !["free","is_free","isFree","published","is_published","canRead"].iter()
            .any(|&k| row.get(k).is_some_and(|v| v == false || v == 0 || v == "0" || v == "false"))
        && !["price","coin_cost","cost"].iter().any(|&k| value(row,k).is_some_and(|v| v.parse::<f64>().ok()!=Some(0.0)))
}

pub fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    let template = CONFIG.routes[match mode { "popular" => 0, "latest" => 1, _ => 2 }];
    if template.is_empty() { return Err(UNSUPPORTED.into()); }
    if n > 1 && !["{page}","{zero}","{offset24}","{offset30}"].iter().any(|&k| template.contains(k)) {
        return Ok(BookPage { books: vec![], has_next_page: false });
    }
    let mut url = endpoint(template,"","",n,q);
    if MODULE == "ariatoon" && mode == "search" && q.is_empty() {
        let genre = filter_text(f,"_genre");
        url = if genre.is_empty() {
            format!("https://api.ariatoon.com/v1/mangas?page={n}&limit=20")
        } else { format!("https://api.ariatoon.com/v1/mangas/filters/{}?page={n}&limit=20&language=ar",decimal(genre)?) };
    }
    if MODULE == "toonkr" && mode == "search" && q.is_empty() {
        url = format!("{SITE}/api/public/browse?page={n}&sort={}",if filter_text(f,"sort").is_empty() { "popular" } else { clean(filter_text(f,"sort"))? });
    }
    if mode == "search" {
        for entry in f.iter().filter(|v| !v.value.trim().is_empty() && !v.id.starts_with('_')) {
            if MODULE == "toonkr" && (!q.is_empty() || entry.id == "sort") { continue; }
            parameter(&mut url,&entry.id,entry.value.trim());
        }
        if MODULE == "lectortmoonlineunoriginal" && filter_text(f,"order").is_empty() { parameter(&mut url,"order","views"); }
        if MODULE == "scanhentaimenu" && filter_text(f,"sort").is_empty() { parameter(&mut url,"sort","latest"); }
    }
    let data = load(&url)?;
    let [array_path,id,title,poster,last] = CONFIG.catalog;
    let mut items = if MODULE == "toonbr" && mode == "search" {
        array(&data["data"])?.iter().collect()
    } else if MODULE == "bigsolo" && mode == "popular" {
        array(&data["reco"])?.iter().collect::<Vec<_>>()
    } else { array(pointer(&data,array_path)?)?.iter().collect::<Vec<_>>() };
    if MODULE == "bigsolo" && mode != "popular" {
        items.extend(array(&data["os"])?);
        items.sort_by_key(|v| std::cmp::Reverse(number(v,"last_chapter/timestamp")));
    }
    if MODULE == "mangashiina" {
        items.retain(|v| {
            let t = filter_text(f, "_type");
            let g = filter_text(f, "_genre");
            (t.is_empty() || v["tipo"] == t) && (g.is_empty() || list(&v["genres"],"").iter().any(|n| n == g))
        });
        match if mode == "search" { filter_text(f,"_sort") } else { mode } {
            "popular" => items.sort_by_key(|v| std::cmp::Reverse(number(v,"totalViews"))),
            "latest" => items.sort_by_key(|v| std::cmp::Reverse(value(v,"latest_update_at"))),
            "newest" => items.sort_by_key(|v| std::cmp::Reverse(value(v,"published_at"))),
            _ => items.sort_by_key(|v| value(v,"titulo")),
        }
    }
    if MODULE == "platinumlilyscan" {
        if mode == "popular" { items.sort_by_key(|v| std::cmp::Reverse(number(v,"_count/bookmarks"))); }
        else { items.sort_by_key(|v| std::cmp::Reverse(value(v,"updatedAt"))); }
    }
    if matches!(MODULE,"dynasty" | "eshadow") {
        let order = match mode {
            "popular" => "popular",
            "latest" if MODULE == "dynasty" => "newest",
            "latest" => "updated",
            _ => filter_text(f, if MODULE == "eshadow" { "_sort" } else { "sort" }),
        };
        match order {
            "popular" => items.sort_by_key(|v| std::cmp::Reverse(number(v,if MODULE=="eshadow" { "reads" } else { "views" }))),
            "az" | "title" => items.sort_by_key(|v| value(v,title)),
            "newest" => items.sort_by_key(|v| std::cmp::Reverse(value(v,"updated_at"))),
            "rating" => items.sort_by(|a,b| b["rating"].as_f64().partial_cmp(&a["rating"].as_f64()).unwrap_or(std::cmp::Ordering::Equal)),
            _ => {}
        }
    }
    let mut seen = BTreeSet::new();
    let mut books = vec![];
    for row in items {
        if MODULE == "dynasty" && value(row,"type").is_some_and(|v| v.to_lowercase().contains("novel")) { continue; }
        let slug = value(row,id).ok_or(BAD)?;
        validate(&slug)?;
        let label = value(row,title).ok_or(BAD)?;
        if mode == "search" && !template.contains("{query}") && !q.is_empty() &&
            !label.to_lowercase().contains(&q.to_lowercase()) &&
            !value(row,"altTitles").is_some_and(|v| v.to_lowercase().contains(&q.to_lowercase())) { continue; }
        if seen.insert(slug.clone()) { books.push(book(&slug,&label,art(row,poster).as_deref())?); }
    }
    Ok(BookPage { books, has_next_page: more(&data,n,last) })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let [route, object, title, poster, synopsis, author, status, genres, label] = CONFIG.details;
    let response = load(&endpoint(route,path,"",1,""))?;
    let data = if MODULE == "dynasty" && response.get("data").is_none() { &response } else { pointer(&response,object)? };
    let mut authors = Vec::new();
    for name in author.split('|').filter(|v| !v.is_empty()) {
        if let Some(value) = value(data,name) { authors.push(value); }
        else { authors.extend(list(&data[name],"name")); }
    }
    let tags = if MODULE == "platinumlilyscan" {
        data["genres"].as_array().into_iter().flatten().filter_map(|v| string(&v["genre"]["name"])).collect()
    } else { list(&data[genres],label) };
    Ok(BookDetails {
        key: format!("{SITE}/{path}"), title: value(data,title).ok_or(BAD)?, cover_url: art(data,poster),
        description: value(data,synopsis), author: (!authors.is_empty()).then(|| authors.join(", ")),
        status: value(data,status), genres: tags,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let [route, object, id_field, title_field, numeral, date, last] = CONFIG.index;
    if n > 1 && !route.contains("{page}") { return Err("source.removed".into()); }
    let mut work = path.to_owned();
    if MODULE == "arabtoons" {
        let detail = load(&endpoint(CONFIG.details[0],path,"",1,""))?;
        work = scalar(&detail["data"]["mangaDetails"]["id"])?;
        decimal(&work)?;
    }
    let data = load(&endpoint(route,&work,"",n,""))?;
    let rows = pointer(&data,object)?;
    let mut chapters = vec![];
    let mut seen = BTreeSet::new();
    let mut dates = Vec::new();
    let entries: Vec<(Option<String>,&Value)> = if MODULE == "bigsolo" {
        rows.as_object().ok_or(BAD)?.iter().map(|(key,v)| (Some(key.clone()),v)).collect()
    } else { array(rows)?.iter().map(|v| (None,v)).collect() };
    for (item_key, row) in entries {
        if !readable(row) { continue; }
        let Some(mut id) = item_key.or_else(||value(row,id_field)) else { continue; };
        if matches!(MODULE,"animy" | "geasscomics") { id = id.strip_suffix(".0").unwrap_or(&id).to_owned(); }
        clean(&id)?;
        if !seen.insert(id.clone()) { continue; }
        let raw = if MODULE == "bigsolo" { Some(id.clone()) } else { value(row,numeral) };
        let number = raw.as_deref().and_then(|v| v.parse::<f32>().ok());
        let unit = match crate::LANGUAGE { "fr" => "Chapitre", "ar" => "الفصل", _ => "Capítulo" };
        let fallback = raw.map(|v| format!("{unit} {}",v.trim_end_matches(".0"))).unwrap_or_else(|| unit.to_string());
        let title = value(row,title_field).unwrap_or(fallback);
        let mut item = chapter(path,&id,&title,number)?;
        if MODULE == "bigsolo" { item.date_upload = row["timestamp"].as_i64().and_then(|t| t.checked_mul(1000)); }
        chapters.push(item);
        dates.push(value(row,date).unwrap_or_default());
    }
    let has_next_page = more(&data,n,last);
    if chapters.is_empty() && !has_next_page { return Err(DENIED.into()); }
    times(&mut chapters,&dates,None)?;
    if matches!(MODULE,"bigsolo" | "toonbr") { chapters.sort_by(|a,b| a.number.partial_cmp(&b.number).unwrap_or(std::cmp::Ordering::Equal)); }
    else if !CONFIG.ascending { chapters.reverse(); }
    Ok(ChapterPage { chapters, has_next_page })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    clean(id)?;
    let [route, object, field, order] = CONFIG.reader;
    let data = load(&endpoint(route,path,id,1,""))?;
    let pages = if MODULE == "platinumlilyscan" {
        let row = array(&data["chapters"])?.iter().find(|v| string(&v["id"]).as_deref() == Some(id) && readable(v)).ok_or(DENIED)?;
        array(&row["pages"])?
    } else { array(pointer(&data,object)?)? };
    let mut ordered: Vec<_> = pages.iter().collect();
    if !order.is_empty() { ordered.sort_by_key(|v| number(v,order)); }
    let mut urls = vec![];
    for row in ordered {
        let raw = value(row,field).ok_or(BAD)?;
        let src = if MODULE == "ariatoon" {
            image("https://api.ariatoon.com/uploads",raw.trim_start_matches('/'))?
        } else if MODULE == "toonbr" {
            image("https://cdn2.toonbr.com",&raw)?
        } else if MODULE == "arabtoons" {
            let series = clean(required(&data["data"]["mangaDir"])?)?;
            let folder = clean(required(&data["data"]["chapterDir"])?)?;
            format!("{SITE}/storage/mangas/{series}/{folder}/{}",clean(&raw)?)
        } else if MODULE == "scanhentaimenu" && !raw.starts_with("https://") {
            image("https://reader.hentai.gifts",raw.trim_start_matches('/'))?
        } else { image(SITE,&raw)? };
        urls.push(src);
    }
    direct(urls)
}
