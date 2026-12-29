use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;

use std::collections::BTreeMap;

const CDN: &str = "https://angel.cdnotakuangel.com";

// OtakuAngel sends a separate devalue table for each deferred route value.
// Follow only the fields used by the reader and bound Promise chains.
struct Route {
    main: Vec<Value>,
    chunks: BTreeMap<u64, Vec<Value>>,
}

#[derive(Clone, Copy)]
struct Entry<'a> {
    route: &'a Route,
    table: &'a [Value],
    data: &'a Value,
}

impl Route {
    fn load(path: &str) -> ResultOf<Self> {
        let text = fetch(&format!("{SITE}/{path}"), true)?;
        let mut lines = text.lines().filter(|s| !s.trim().is_empty());
        let mut doc: Value = serde_json::from_str(lines.next().ok_or(BAD)?).map_err(|_| BAD)?;
        let node = doc["nodes"].as_array_mut().and_then(|list| list.last_mut()).ok_or(BAD)?;
        if node["type"] != "data" { return Err(BAD.into()); }
        let main = std::mem::take(node["data"].as_array_mut().ok_or(BAD)?);
        let mut size = main.len();
        let mut chunks = BTreeMap::new();
        for line in lines {
            if chunks.len() >= 256 { return Err(LIMIT.into()); }
            let mut v: Value = serde_json::from_str(line).map_err(|_| BAD)?;
            if v["type"] != "chunk" { continue; }
            let values = std::mem::take(v["data"].as_array_mut().ok_or(BAD)?);
            size = size.saturating_add(values.len());
            if chunks.insert(v["id"].as_u64().ok_or(BAD)?, values).is_some() { return Err(BAD.into()); }
        }
        if size > 65536 { return Err(LIMIT.into()); }
        Ok(Self { main, chunks })
    }

    fn root(&self) -> ResultOf<Entry<'_>> {
        Ok(Entry { route: self, table: &self.main, data: self.main.first().ok_or(BAD)? })
    }
}

impl<'a> Entry<'a> {
    fn resolve(self, index: &Value) -> ResultOf<Self> {
        let mut table = self.table;
        let mut pos = index.as_u64().ok_or(BAD)?;
        for _ in 0..8 {
            let data = table.get(usize::try_from(pos).map_err(|_| BAD)?).ok_or(BAD)?;
            if data[0] != "Promise" { return Ok(Self { table, data, ..self }); }
            let key = usize::try_from(data[1].as_u64().ok_or(BAD)?).map_err(|_| BAD)?;
            let id = table.get(key).and_then(Value::as_u64).ok_or(BAD)?;
            table = self.route.chunks.get(&id).ok_or(BAD)?;
            pos = 0;
        }
        Err(LIMIT.into())
    }

    fn get(self, name: &str) -> ResultOf<Self> { self.resolve(&self.data[name]) }

    fn text(self, name: &str) -> Option<&'a str> { self.get(name).ok()?.data.as_str() }

    fn scalar(self, name: &str) -> ResultOf<String> {
        match self.get(name)?.data {
            Value::String(s) => Ok(s.clone()),
            Value::Number(n) => Ok(n.to_string()),
            _ => Err(BAD.into()),
        }
    }

    fn rows(self, name: &str) -> ResultOf<Vec<Self>> {
        let seq = self.get(name)?;
        array(seq.data)?.iter().map(|v| seq.resolve(v)).collect()
    }

    fn genres(self) -> ResultOf<Vec<String>> {
        if self.data.get("categories").is_none() { return Ok(vec![]); }
        self.rows("categories")?.iter().map(|v| required(v.data).map(str::to_owned)).collect()
    }

    fn card(self) -> ResultOf<BookItem> {
        let path = format!("manga/{}", self.scalar("uploadId")?);
        validate(&path)?;
        let src = self.text("coverUrl").map(|s| format!("{CDN}/{s}"));
        book(&path, self.text("title").ok_or(BAD)?, src.as_deref())
    }
}

pub fn filters() -> Vec<FilterDef> {
    [("kategori", "Etiketler"), ("durum", "Durum"), ("yil", "Yayın Yılı")].map(|(id, label)| {
        FilterDef::Text { id: id.into(), label: format!("{label} (+|−)") }
    }).into_iter().collect()
}

pub fn validate(path: &str) -> ResultOf<()> {
    decimal(path.strip_prefix("manga/").ok_or(DENIED)?).map(|_| ())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/manga/")).or_else(|| q.strip_prefix("https://www.otakuangel.com/manga/")) {
        let path = format!("manga/{}", raw.split(['/', '-', '?', '#']).next().ok_or(BAD)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let (url, key, more) = match mode {
        "popular" => (format!("populer/__data.json?sayfa={n}"), "mangas", "hasNext"),
        "latest" => (format!("__data.json?chaptersPage={n}"), "chapters", "hasMoreChapters"),
        _ => {
            let mut url = format!("kesfet/__data.json?sayfa={n}");
            if !q.trim().is_empty() { url.push_str(&format!("&ara={}", encode(q.trim()))); }
            for name in ["kategori", "durum", "yil"] {
                let value = filter_text(filters, name);
                if !value.is_empty() { url.push_str(&format!("&{name}={}", encode(value))); }
            }
            (url, "chapters", "hasNext")
        }
    };
    let data = Route::load(&url)?;
    let root = data.root()?;
    let mut books = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for entry in root.rows(key)? {
        let row = if mode == "latest" { entry.get("manga")? } else { entry };
        if row.genres()?.iter().any(|s| s == "Light Novel") { continue; }
        let item = row.card()?;
        if seen.insert(item.key.clone()) { books.push(item); }
    }
    Ok(BookPage { books, has_next_page: root.get("pagination")?.get(more)?.data.as_bool().ok_or(BAD)? })
}

fn series(path: &str) -> ResultOf<Route> {
    let data = Route::load(&format!("{path}/__data.json"))?;
    let row = data.root()?.get("manga")?;
    if row.card()?.key != format!("{SITE}/{path}") || row.genres()?.iter().any(|s| s == "Light Novel") {
        return Err(DENIED.into());
    }
    Ok(data)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let data = series(path)?;
    let row = data.root()?.get("manga")?;
    let item = row.card()?;
    Ok(BookDetails {
        key: item.key, title: item.title, cover_url: item.cover_url, genres: row.genres()?,
        author: row.text("writerIllustrator").map(str::to_owned), status: row.text("uploadstatus").map(str::to_owned),
        description: row.text("description").map(str::to_owned),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let data = series(path)?;
    let mut chapters = vec![];
    let mut dates = vec![];
    for ch in data.root()?.get("lazy")?.rows("chapters")? {
        let number = ch.scalar("chapterNumber")?;
        let base = format!("{number}-{}", ch.text("chapterSlug").ok_or(BAD)?);
        work_path(&base, "")?;
        let mut name = format!("Bölüm {number}");
        if let Some(title) = ch.text("chapterTitle").filter(|s| !s.is_empty()) { name.push_str(&format!(": {title}")); }
        for (idx, version) in ch.rows("versions")?.into_iter().enumerate() {
            let id = version.text("_id").ok_or(BAD)?;
            work_path(id, "")?;
            let route = if idx == 0 { base.clone() } else { format!("{base}?version={id}") };
            dates.push(ch.text("createdAt").unwrap_or_default().to_owned());
        chapters.push(chapter(path, &route, &name, number.parse().ok())?);
            if chapters.len() > 4096 { return Err(LIMIT.into()); }
        }
    }
    upload_dates(&mut chapters, &dates);
    Ok(ChapterPage { chapters, has_next_page: false })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let (slug, version) = id.split_once("?version=").map_or((id, None), |(slug, id)| (slug, Some(id)));
    let suffix = version.map(|v| format!("?version={}", encode(v))).unwrap_or_default();
    let data = Route::load(&format!("{path}/{slug}/__data.json{suffix}"))?;
    let versions = data.root()?.get("chapter")?.rows("versions")?;
    let choice = versions.into_iter().find(|v| version.is_none() || v.text("_id") == version).ok_or(DENIED)?;
    let mut urls = vec![];
    for row in choice.rows("imageUrls")? {
        let src = image(CDN, required(row.data)?)?;
        if origin(&src)? != CDN { return Err(DENIED.into()); }
        urls.push(src);
    }
    Ok(Images::Direct(urls))
}
