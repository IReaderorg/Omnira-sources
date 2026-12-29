//! Read inline public React server data without running page scripts.
//! Only already materialized JSON values are supported, never component or server calls.
use super::*;

fn find(v: &Value, keys: &[&str], depth: usize, budget: &mut usize) -> Option<Value> {
    if depth > 40 || *budget == 0 { return None; }
    *budget -= 1;
    if keys.iter().all(|key| v.pointer(key).is_some()) { return Some(v.clone()); }
    match v {
        Value::Array(values) => values.iter().find_map(|x| find(x,keys,depth+1,budget)),
        Value::Object(fields) => fields.values().find_map(|x| find(x,keys,depth+1,budget)),
        _ => None,
    }
}

pub(super) fn payload(doc: &Node, keys: &[&str]) -> ResultOf<Value> {
    let mut wire = String::new();
    let mut budget = 48_000;
    for script in doc.select("script")? {
        let text = script.text();
        if script.attr("id").as_deref() == Some("__NEXT_DATA__") {
            if let Ok(root) = serde_json::from_str::<Value>(&text)
                && let Some(value) = find(&root,keys,0,&mut budget) { return Ok(value); }
        }
        for rest in text.split("self.__next_f.push(").skip(1) {
            let Some(Ok(frame)) = serde_json::Deserializer::from_str(rest).into_iter::<Value>().next() else { continue; };
            if frame[0] != 1 { continue; }
            let Some(fragment) = frame[1].as_str() else { continue; };
            if wire.len() + fragment.len() > 3 * 1024 * 1024 { return Err(LIMIT.into()); }
            wire.push_str(fragment);
        }
    }
    for row in wire.lines() {
        let Some((_,data)) = row.split_once(':') else { continue; };
        if !data.starts_with(['{','[']) { continue; }
        if let Ok(root) = serde_json::from_str::<Value>(data)
            && let Some(value) = find(&root,keys,0,&mut budget) { return Ok(value); }
    }
    Err("source.unavailable".into())
}

pub(super) fn load(url: &str) -> ResultOf<Option<Value>> {
    let Some(path) = url.strip_prefix(SITE) else { return Ok(None); };
    let data = match MODULE {
        "dropescan" if path.starts_with("/obras/") => payload(&page(url)?,&["/ObraId","/Chapters"])?,
        "leituramanga" if path.starts_with("/manga/") => {
            if path.contains("/chapter/") {
                let body = payload(&page(url)?,&["/chapter/images"])?;
                if !readable(&body["chapter"]) { return Err(DENIED.into()); }
                body
            } else {
                let body = payload(&page(url)?,&["/_id","/alternativeTitles"])?;
                if body["contentType"] == "novel" { return Err(DENIED.into()); }
                body
            }
        }
        "plumacomics" if path.starts_with("/title/") => {
            let doc = page(url)?;
            let mut data = payload(&doc,&["/chapters"])?;
            data["title"] = Value::String(need(&doc,"h1")?);
            data["cover"] = serde_json::json!(select(&doc,"img.object-cover@src")?);
            data["description"] = serde_json::json!(field(&doc,"div p.text-neutral-300.text-sm")?);
            data["genres"] = serde_json::json!(terms(&doc,"a[href*='?genre=']")?);
            data
        }
        "iimanga" if path.starts_with("/manga/") => payload(&page(url)?,&["/slug","/title","/chapters"])?,
        "colorcitoscan" if path.starts_with("/ver/") => {
            let data = payload(&page(url)?,&["/pages","/isLocked"])?;
            if data["isLocked"] != false { return Err(DENIED.into()); }
            serde_json::from_str(required(&data["pages"]["urlImg"])?).map_err(|_|BAD)?
        }
        "lycantoons" if path.starts_with("/series/") => {
            let segments: Vec<_> = path.trim_matches('/').split('/').collect();
            let doc = page(url)?;
            if segments.len() == 2 { payload(&doc,&["/slug","/title","/genre"])? }
            else { payload(&doc,&["/capitulos"])? }
        }
        "ortegascans" if path.starts_with("/serie/") => {
            if path.contains("/chapter/") { payload(&page(url)?,&["/images/0/index","/images/0/url"])? }
            else { payload(&page(url)?,&["/manga/chapters","/manga/title"])? }
        }
        "rocksmanga" if path.starts_with("/manga/") => {
            let doc = page(url)?;
            if path.contains("/chapter/") {
                let entry = payload(&doc,&["/chapter/pages","/manga"])?;
                if !readable(&entry["chapter"]) { return Err(DENIED.into()); }
                entry
            } else {
                let mut entry = payload(&doc,&["/readHref","/manga/title"])?;
                let mut series = payload(&doc,&["/mangaSlug","/chapters"])?;
                if series["mangaSlug"].as_str() != path.strip_prefix("/manga/") { return Err(BAD.into()); }
                let chapters = series["chapters"].as_array_mut().ok_or(BAD)?;
                chapters.sort_by_key(|v|std::cmp::Reverse(number(v,"id")));
                entry["chapters"] = series["chapters"].take();
                entry
            }
        }
        _ => return Ok(None),
    };
    Ok(Some(data))
}

pub(super) fn rocks(url: &str) -> ResultOf<BookPage> {
    let doc = page(url)?;
    let mut books = vec![];
    let mut seen = BTreeSet::new();
    for item in doc.select(".catalog-grid-compact .unit, main .unit")? {
        let path = route(url,&need(&item,".info > a[href]@href")?)?;
        let Some(slug) = path.strip_prefix("manga/").and_then(|s| s.split('/').next()) else { continue; };
        if !seen.insert(slug.to_owned()) { continue; }
        let poster = select(&item,"img@src")?;
        books.push(book(clean(slug)?,&need(&item,".info > a[href]")?,poster.as_deref())?);
    }
    Ok(BookPage { books,has_next_page:doc.select_first("li.page-item > a.page-link[rel=next]")?.is_some() })
}
