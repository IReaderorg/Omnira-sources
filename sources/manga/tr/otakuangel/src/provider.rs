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
        let node = doc["nodes"]
            .as_array_mut()
            .and_then(|list| list.last_mut())
            .ok_or(BAD)?;
        if node["type"] != "data" {
            return Err(BAD.into());
        }
        let main = std::mem::take(node["data"].as_array_mut().ok_or(BAD)?);
        let mut size = main.len();
        let mut chunks = BTreeMap::new();
        for line in lines {
            if chunks.len() >= 256 {
                return Err(LIMIT.into());
            }
            let mut v: Value = serde_json::from_str(line).map_err(|_| BAD)?;
            if v["type"] != "chunk" {
                continue;
            }
            let values = std::mem::take(v["data"].as_array_mut().ok_or(BAD)?);
            size = size.saturating_add(values.len());
            if chunks
                .insert(v["id"].as_u64().ok_or(BAD)?, values)
                .is_some()
            {
                return Err(BAD.into());
            }
        }
        if size > 65536 {
            return Err(LIMIT.into());
        }
        Ok(Self { main, chunks })
    }

    fn root(&self) -> ResultOf<Entry<'_>> {
        Ok(Entry {
            route: self,
            table: &self.main,
            data: self.main.first().ok_or(BAD)?,
        })
    }
}

impl<'a> Entry<'a> {
    fn resolve(self, index: &Value) -> ResultOf<Self> {
        let mut table = self.table;
        let mut pos = index.as_u64().ok_or(BAD)?;
        for _ in 0..8 {
            let data = table
                .get(usize::try_from(pos).map_err(|_| BAD)?)
                .ok_or(BAD)?;
            if data[0] != "Promise" {
                return Ok(Self {
                    table,
                    data,
                    ..self
                });
            }
            let key = usize::try_from(data[1].as_u64().ok_or(BAD)?).map_err(|_| BAD)?;
            let id = table.get(key).and_then(Value::as_u64).ok_or(BAD)?;
            table = self.route.chunks.get(&id).ok_or(BAD)?;
            pos = 0;
        }
        Err(LIMIT.into())
    }

    fn get(self, name: &str) -> ResultOf<Self> {
        self.resolve(&self.data[name])
    }

    fn text(self, name: &str) -> Option<&'a str> {
        self.get(name).ok()?.data.as_str()
    }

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
        if self.data.get("categories").is_none() {
            return Ok(vec![]);
        }
        self.rows("categories")?
            .iter()
            .map(|v| required(v.data).map(str::to_owned))
            .collect()
    }

    fn card(self) -> ResultOf<BookItem> {
        let path = format!("manga/{}", self.scalar("uploadId")?);
        validate(&path)?;
        let src = self.text("coverUrl").map(|s| format!("{CDN}/{s}"));
        book(&path, self.text("title").ok_or(BAD)?, src.as_deref())
    }
}

pub fn filters() -> Vec<FilterDef> {
    [
        ("kategori", "Etiketler"),
        ("durum", "Durum"),
        ("yil", "Yayın Yılı"),
    ]
    .map(|(id, label)| FilterDef::Text {
        id: id.into(),
        label: format!("{label} (+|−)"),
    })
    .into_iter()
    .collect()
}

pub fn validate(path: &str) -> ResultOf<()> {
    decimal(path.strip_prefix("manga/").ok_or(DENIED)?).map(|_| ())
}

fn list_link(query: &str, n: u32) -> ResultOf<Option<(String, &'static str)>> {
    let Some(link) = query
        .strip_prefix(&format!("{SITE}/"))
        .or_else(|| query.strip_prefix("https://www.otakuangel.com/"))
    else {
        return Ok(None);
    };
    let link = link.split('#').next().ok_or(BAD)?;
    let (route, params) = link.split_once('?').unwrap_or((link, ""));
    let key = match route {
        "kesfet" => "chapters",
        "populer" => "mangas",
        _ => return Err(UNSUPPORTED.into()),
    };
    let mut url = format!("{route}/__data.json?sayfa={n}");
    for input in params.split('&').filter(|s| !s.is_empty()) {
        let (name, raw) = input.split_once('=').ok_or(BAD)?;
        match name {
            "sayfa" => continue,
            "ara" | "kategori" | "durum" | "yil" => {
                let value = decode_query_value(raw)?;
                url.push_str(&format!("&{name}={}", encode(value.as_ref())));
            }
            _ => return Err(UNSUPPORTED.into()),
        }
    }
    Ok(Some((url, key)))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q
        .strip_prefix(&format!("{SITE}/manga/"))
        .or_else(|| q.strip_prefix("https://www.otakuangel.com/manga/"))
    {
        let path = format!(
            "manga/{}",
            raw.split(['/', '-', '?', '#']).next().ok_or(BAD)?
        );
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let (url, key, more) = if let Some((url, key)) = list_link(q, n)? {
        (url, key, "hasNext")
    } else {
        match mode {
            "popular" => (
                format!("populer/__data.json?sayfa={n}"),
                "mangas",
                "hasNext",
            ),
            "latest" => (
                format!("__data.json?chaptersPage={n}"),
                "chapters",
                "hasMoreChapters",
            ),
            _ => {
                let mut url = format!("kesfet/__data.json?sayfa={n}");
                if !q.trim().is_empty() {
                    url.push_str(&format!("&ara={}", encode(q.trim())));
                }
                for name in ["kategori", "durum", "yil"] {
                    let value = filter_text(filters, name);
                    if !value.is_empty() {
                        url.push_str(&format!("&{name}={}", encode(value)));
                    }
                }
                (url, "chapters", "hasNext")
            }
        }
    };
    let data = Route::load(&url)?;
    let root = data.root()?;
    let mut books = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for entry in root.rows(key)? {
        let row = if mode == "latest" {
            entry.get("manga")?
        } else {
            entry
        };
        if row.genres()?.iter().any(|s| s == "Light Novel") {
            continue;
        }
        let item = row.card()?;
        if seen.insert(item.key.clone()) {
            books.push(item);
        }
    }
    Ok(BookPage {
        books,
        has_next_page: root
            .get("pagination")?
            .get(more)?
            .data
            .as_bool()
            .ok_or(BAD)?,
    })
}

fn series(path: &str) -> ResultOf<Route> {
    let data = Route::load(&format!("{path}/__data.json"))?;
    let row = data.root()?.get("manga")?;
    if row.card()?.key != format!("{SITE}/{path}")
        || row.genres()?.iter().any(|s| s == "Light Novel")
    {
        return Err(DENIED.into());
    }
    Ok(data)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let data = series(path)?;
    let row = data.root()?.get("manga")?;
    let item = row.card()?;
    Ok(BookDetails {
        key: item.key,
        title: item.title,
        cover_url: item.cover_url,
        genres: row.genres()?,
        author: row.text("writerIllustrator").map(str::to_owned),
        status: row.text("uploadstatus").map(str::to_owned),
        description: row.text("description").map(str::to_owned),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<Index> {
    let data = series(path)?;
    let mut publication = Publication::titled(&data.root()?.get("manga")?.card()?.title);
    let mut versions = serde_json::Map::new();
    let mut chapters = vec![];
    let mut dates = vec![];
    for ch in data.root()?.get("lazy")?.rows("chapters")? {
        let number = ch.scalar("chapterNumber")?;
        let base = format!("{number}-{}", ch.text("chapterSlug").ok_or(BAD)?);
        work_path(&base, "")?;
        let mut name = format!("Bölüm {number}");
        if let Some(title) = ch.text("chapterTitle").filter(|s| !s.is_empty()) {
            name.push_str(&format!(": {title}"));
        }
        for (idx, version) in ch.rows("versions")?.into_iter().enumerate() {
            let id = version.text("_id").ok_or(BAD)?;
            work_path(id, "")?;
            let route = if idx == 0 {
                base.clone()
            } else {
                format!("{base}?version={id}")
            };
            dates.push(ch.text("createdAt").unwrap_or_default().to_owned());
            let item = chapter(path, &route, &name, number.parse().ok())?;
            publication.credit(
                &item,
                version
                    .get("user")
                    .ok()
                    .and_then(|user| user.text("username")),
            );
            if versions.insert(route, Value::from(id)).is_some() {
                return Err(BAD.into());
            }
            chapters.push(item);
            if chapters.len() > 4096 {
                return Err(LIMIT.into());
            }
        }
    }
    upload_dates(&mut chapters, &dates);
    publication.current_index = Some(Value::Object(versions));
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}

pub fn images(selected: &Selection<'_>, id: &str) -> ResultOf<Images> {
    let path: &str = selected;
    let current = selected
        .index()?
        .get(id)
        .and_then(Value::as_str)
        .ok_or(DENIED)?;
    let (slug, version) = id
        .split_once("?version=")
        .map_or((id, None), |(slug, id)| (slug, Some(id)));
    let suffix = version
        .map(|v| format!("?version={}", encode(v)))
        .unwrap_or_default();
    let data = Route::load(&format!("{path}/{slug}/__data.json{suffix}"))?;
    let reader = data.root()?;
    // This guest has no authenticated session. Embedded version records
    // cannot authorize a protected chapter.
    if reader.get("requiresAuth")?.data.as_bool() != Some(false) {
        return Err(DENIED.into());
    }
    let versions = reader.get("chapter")?.rows("versions")?;
    if version.is_none() && versions.first().and_then(|v| v.text("_id")) != Some(current) {
        return Err(DENIED.into());
    }
    let mut matches = versions
        .into_iter()
        .filter(|v| v.text("_id") == Some(current));
    let choice = matches.next().ok_or(DENIED)?;
    if matches.next().is_some() {
        return Err(DENIED.into());
    }
    let mut urls = vec![];
    for row in choice.rows("imageUrls")? {
        let src = image(CDN, required(row.data)?)?;
        if origin(&src)? != CDN {
            return Err(DENIED.into());
        }
        urls.push(src);
    }
    Ok(Images::Direct(urls))
}
