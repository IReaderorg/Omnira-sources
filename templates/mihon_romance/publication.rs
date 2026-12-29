//! Keiyoushi HentaiIta, HentaiZone, HManga. See guest roots for attribution.
//! Anonymous, mature-only archive reads. Apply site exclusions even to direct keys.
use crate::{reader::*, shared::*, CONFIG, MODULE, SITE, MATURE};

pub struct Restrictions {
    pub categories: &'static str,
    pub tags: &'static str,
    pub classes: &'static [&'static str],
}

pub fn filters() -> Vec<FilterDef> {
    option_fields(&[("categories[terms]","Categorie / Categorías"),("categories_exclude","Escludi / Excluir")])
}

pub fn validate(path: &str) -> ResultOf<()> {
    if !MATURE { return Err(DENIED.into()); }
    clean(path).map(|_|())
}

fn safe(row: &Value) -> ResultOf<bool> {
    let title = Node::parse(required(&row["title"]["rendered"])?)?.text().to_lowercase();
    let blocked = ["loli","shota","shotta","preteen","underage","minorenn","minori","bambin","child","toddler","kodomo","elementari"];
    if title.contains("pre-teen") || title.split(|c:char|!c.is_alphanumeric()).any(|s|blocked.iter().any(|v|s.starts_with(*v))) {
        return Ok(false);
    }
    if MODULE == "hmanga" { return Ok(true); }
    let classes:Vec<_> = match &row["class_list"] {
        Value::Array(v) => v.iter().collect(),
        Value::Object(v) => v.values().collect(),
        _ => return Ok(false),
    };
    Ok(!classes.is_empty() && classes.into_iter().all(|v|v.as_str().is_some_and(|c|
        !CONFIG.classes.contains(&c) && c != "category-premium")))
}

fn fields(detail: bool) -> String {
    let link = if MODULE=="hentaiita" { "link," } else { "" };
    let suffix = if detail { "content,_links.wp:featuredmedia,_links.wp:term,_embedded" } else { "_links.wp:featuredmedia,_embedded" };
    format!("id,slug,{link}title,date_gmt,class_list,{suffix}")
}

fn post(slug: &str) -> ResultOf<Value> {
    validate(slug)?;
    let keys = if MODULE == "hmanga" { "slug,title,date_gmt,_links,_embedded".into() } else { fields(true) };
    let url = format!("{SITE}/wp-json/wp/v2/posts?slug={slug}&_embed=wp:featuredmedia,wp:term&_fields={keys}");
    let rows = xhr_json(&url)?;
    let item = array(&rows)?.first().ok_or(BAD)?;
    if item["slug"] != slug || !safe(item)? { return Err(DENIED.into()); }
    Ok(item.clone())
}

fn title(item: &Value) -> ResultOf<String> { Ok(Node::parse(required(&item["title"]["rendered"])?)?.text()) }
fn poster(item: &Value) -> Option<&str> { item["_embedded"]["wp:featuredmedia"][0]["source_url"].as_str() }

fn gate(url:&mut String, f:&[FilterValue], mode:&str) -> ResultOf<()> {
    let mut include = vec![];
    let mut exclude = vec![];
    if MODULE=="hentaizone" { include.push("342"); }
    if MODULE=="hentaiita" && mode=="popular" { include.push("498"); }
    if !CONFIG.categories.is_empty() { exclude.push(CONFIG.categories); }
    for v in filter_text(f,"categories[terms]").split(',').filter(|v|!v.is_empty()) { include.push(decimal(v.trim())?); }
    for v in filter_text(f,"categories_exclude").split(',').filter(|v|!v.is_empty()) { exclude.push(decimal(v.trim())?); }
    if !include.is_empty() {
        parameter(url,"categories[terms]",&include.join(","));
        parameter(url,"categories[operator]","AND");
    }
    if !exclude.is_empty() { parameter(url,"categories_exclude",&exclude.join(",")); }
    if !CONFIG.tags.is_empty() { parameter(url,"tags_exclude",CONFIG.tags); }
    Ok(())
}

pub fn catalog(mode:&str,q:&str,n:u32,f:&[FilterValue]) -> ResultOf<BookPage> {
    if !MATURE { return Err(DENIED.into()); }
    let mut url = format!("{SITE}/wp-json/wp/v2/posts?page={n}&per_page=24");
    let mut next = None;
    if mode=="popular" && MODULE=="hmanga" {
        url = format!("{SITE}/wp-json/wordpress-popular-posts/v1/popular-posts?range=last7days&limit=24&offset={}",(n-1)*24);
    } else if mode=="popular" && MODULE=="hentaizone" {
        let mut archive = format!("{SITE}/?category_name=hentai-manga&orderby=comment_count&order=desc");
        if n>1 { parameter(&mut archive,"paged",&n.to_string()); }
        let doc = page(&archive)?;
        let mut ids = vec![];
        for card in doc.select("article.elementor-post, article.type-post")? {
            let classes = card.attr("class").ok_or(BAD)?;
            if let Some(id) = classes.split_whitespace().find_map(|s|s.strip_prefix("post-")) {
                ids.push(decimal(id)?.to_owned());
            }
        }
        if ids.is_empty() { return Ok(BookPage { books:vec![],has_next_page:false }); }
        next = Some(ids.len()>=12);
        url = format!("{SITE}/wp-json/wp/v2/posts?include={}&orderby=include&per_page={}&_embed=wp:featuredmedia&_fields={}",ids.join(","),ids.len(),fields(false));
    } else {
        gate(&mut url,f,mode)?;
        if !q.is_empty() { parameter(&mut url,"search",q); }
        if MODULE=="hmanga" {
            if !q.is_empty() { parameter(&mut url,"orderby","relevance"); }
            url.push_str("&_fields=slug,title,_links,_embedded&_embed=wp:featuredmedia");
        } else {
            url.push_str(&format!("&orderby=date&order=desc&_embed=wp:featuredmedia&_fields={}",fields(false)));
        }
    }
    let result = xhr_json(&url)?;
    let rows = array(&result)?;
    let mut books = vec![];
    for item in rows {
        if safe(item)? {
            let slug = required(&item["slug"])?;
            validate(slug)?;
            books.push(book(slug,&title(item)?,poster(item))?);
        }
    }
    Ok(BookPage { books,has_next_page:next.unwrap_or(rows.len()==24) })
}

pub fn details(path:&str) -> ResultOf<BookDetails> {
    let item = post(path)?;
    let mut genres = vec![];
    for group in item["_embedded"]["wp:term"].as_array().into_iter().flatten() {
        for term in array(group)? {
            if let Some(label) = string(&term["name"]) && !genres.contains(&label) { genres.push(label); }
        }
    }
    Ok(BookDetails { key:format!("{SITE}/{path}"),title:title(&item)?, author:None,
        description:None, cover_url:cover(poster(&item)), genres,status:None })
}

pub fn chapters(path:&str,n:u32) -> ResultOf<ChapterPage> {
    if n!=1 { return Err(BAD.into()); }
    let item = post(path)?;
    let mut chapters = vec![];
    if MODULE=="hentaizone" {
        let doc = page(&format!("{SITE}/{path}/"))?;
        for link in doc.select("ul.hzc-list a[href]")? {
            if !shown(&link)? { continue; }
            let slug = href(&link)?;
            chapters.push(chapter(path,clean(slug.trim_matches('/'))?,&link.text(),None)?);
        }
    }
    if chapters.is_empty() {
        chapters.push(chapter(path,path,if MODULE=="hmanga" {"Capítulo"} else {"Capitolo unico"},None)?);
        times(&mut chapters,&[string(&item["date_gmt"]).unwrap_or_default()],None)?;
    }
    Ok(ChapterPage { chapters,has_next_page:false })
}

pub fn images(_: &str,id:&str) -> ResultOf<Images> {
    let entry = post(id)?;
    if MODULE == "hmanga" {
        let data = xhr_json(&format!("{SITE}/wp-json/wp/v2/posts?slug={id}&_fields=slug,title,content"))?;
        let item = array(&data)?.first().ok_or(BAD)?;
        if item["slug"] != id || !safe(item)? { return Err(DENIED.into()); }
        let doc = public(Node::parse(required(&item["content"]["rendered"])?)?)?;
        for script in doc.select("script")? {
            let text = script.text();
            if let Some((_,tail)) = text.split_once("pages=") {
                let raw = serde_json::Deserializer::from_str(tail).into_iter::<Vec<String>>().next().ok_or(BAD)?.map_err(|_|BAD)?;
                return direct(raw);
            }
        }
        return Err(BAD.into());
    }
    let url = if MODULE=="hentaiita" {
        format!("{SITE}/{}",route(SITE,required(&entry["link"])?)?)
    } else { format!("{SITE}/{id}/") };
    let doc = page(&url)?;
    if doc.select_first("a[href*='patreon.com/checkout']")?.is_some() { return Err(DENIED.into()); }
    let mut urls = vec![];
    if MODULE=="hentaizone" {
        for node in doc.select("div.gff-gallery[data-images]")? {
            let gallery: Value = serde_json::from_str(&need(&node,"@data-images")?).map_err(|_|BAD)?;
            for img in array(&gallery)? { urls.push(at(&url,required(&img["src"])?)?); }
        }
    } else {
        for script in doc.select("script.sgb-data")? {
            let gallery:Value = serde_json::from_str(&script.text()).map_err(|_|BAD)?;
            for img in array(&gallery["images"])? { urls.push(at(&url,required(&img["url"])?)?); }
        }
        if urls.is_empty() {
            for img in doc.select("#tab-classic img, .wp-block-image img, .blocks-gallery-item img")? {
                if let Some(src) = select(&img,"@data-src|data-lazy-src|src")?.filter(|s|s.contains("/wp-content/uploads/")) {
                    urls.push(at(&url,&src)?);
                }
            }
        }
    }
    if urls.iter().any(|v|v.contains("/area-premium/")) { return Err(DENIED.into()); }
    direct(urls)
}
