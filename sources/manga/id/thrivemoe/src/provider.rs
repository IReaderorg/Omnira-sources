use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Genre",
    options: &[
        ("Semua", ""),
        ("Action", "action"),
        ("Adventure", "adventure"),
        ("Boys' Love", "boys-love"),
        ("Comedy", "comedy"),
        ("Crime", "crime"),
        ("Drama", "drama"),
        ("Fantasy", "fantasy"),
        ("Girls' Love", "girls-love"),
        ("Historical", "historical"),
        ("Horror", "horror"),
        ("Isekai", "isekai"),
        ("Mecha", "mecha"),
        ("Medical", "medical"),
        ("Mystery", "mystery"),
        ("Psychological", "psychological"),
        ("Romance", "romance"),
        ("Sci-Fi", "sci-fi"),
        ("Slice of Life", "slice-of-life"),
        ("Sports", "sports"),
        ("Superhero", "superhero"),
        ("Thriller", "thriller"),
        ("Tragedy", "tragedy"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![GENRE.definition()]
}

const CDN: &str = "https://cdn.thrive.moe";

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "title/")
}

fn poster(value: &Value) -> Option<String> {
    let url = value.as_str()?;
    let path = url
        .strip_prefix(origin(url).ok()?)?
        .split(['?', '#'])
        .next()?;
    cover(Some(&format!("{CDN}{path}.512.jpg")))
}

fn read(id: &str) -> ResultOf<Value> {
    work_path(id, "")?;
    let doc = document(&format!("{SITE}/read/{id}"))?;
    crate::next::props(&doc, |v| v["manga_id"].is_string() && v["image"].is_array())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/")) {
        let (prefix, tail) = raw.split_once('/').ok_or(DENIED)?;
        let id = tail.split(['/', '?', '#']).next().ok_or(DENIED)?;
        let path = match prefix {
            "title" => format!("title/{id}"),
            "read" => format!("title/{}", required(&read(id)?["manga_id"])?),
            _ => return Err(UNSUPPORTED.into()),
        };
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let (data, has_next_page) = if !q.is_empty() {
        let mut result = chapter_json(
            &format!("{SITE}/api/search?q={}", encode(q)),
            &format!("{SITE}/search"),
        )?;
        (result["res"].take(), false)
    } else if let Some(genre) = GENRE.selected(filters)?.filter(|s| !s.is_empty()) {
        let suffix = if n > 1 {
            format!("?page={n}")
        } else {
            String::new()
        };
        let doc = document(&format!("{SITE}/genre/{genre}{suffix}"))?;
        let mut v = crate::next::props(&doc, |v| v["data"].is_array() && v["maxPage"].is_number())?;
        let more = v["page"].as_u64().ok_or(BAD)? < v["maxPage"].as_u64().ok_or(BAD)?;
        (v["data"].take(), more)
    } else {
        let doc = document(&format!("{SITE}/"))?;
        let mut v = crate::next::props(&doc, |v| {
            v["terpopuler"].is_array() && v["terbaru"].is_array()
        })?;
        (
            v[if mode == "latest" {
                "terbaru"
            } else {
                "terpopuler"
            }]
            .take(),
            false,
        )
    };
    let mut books = vec![];
    for row in array(&data)? {
        let path = format!(
            "title/{}",
            required(&row["id"]).or_else(|_| required(&row["manga_id"]))?
        );
        validate(&path)?;
        books.push(book(
            &path,
            required(&row["title"])?,
            poster(&row["cover"]).as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page,
    })
}

fn detail(path: &str) -> ResultOf<Value> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let row = crate::next::props(&doc, |r| r["id"].is_string() && r["chapterlist"].is_array())?;
    if row["id"] != path.strip_prefix("title/").ok_or(DENIED)? {
        return Err(DENIED.into());
    }
    Ok(row)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = detail(path)?;
    let strings = |key: &str| -> Vec<String> {
        row[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect()
    };
    let mut people = strings("author");
    people.extend(strings("artist"));
    let kind = match row["language"].as_str() {
        Some("ja") => Some("Manga"),
        Some("ko") => Some("Manhwa"),
        Some("zh" | "zh-hk") => Some("Manhua"),
        _ => None,
    };
    let mut genres: Vec<_> = kind
        .into_iter()
        .chain(row["demographic"].as_str())
        .map(str::to_owned)
        .collect();
    genres.extend(strings("tags"));
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.into(),
        genres,
        author: (!people.is_empty()).then(|| people.join(", ")),
        status: row["status"].as_str().map(str::to_owned),
        description: row["desc_ID"]
            .as_str()
            .filter(|s| !s.is_empty())
            .or(row["desc"]["en"].as_str())
            .map(str::to_owned),
        cover_url: poster(&row["image"]),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<Index> {
    let data = detail(path)?;
    let mut publication = Publication {
        title: data["title"].as_str().map(str::to_owned),
        ..Publication::default()
    };
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in array(&data["chapterlist"])? {
        let id = required(&row["chapter_id"])?;
        work_path(id, "")?;
        let number = row["chapter_number"].as_str().filter(|s| !s.is_empty());
        let mut name = number.map(|s| format!("Chapter {s}")).unwrap_or_default();
        if let Some(title) = row["chapter_title"].as_str().filter(|s| !s.is_empty()) {
            if !name.is_empty() {
                name.push_str(" - ");
            }
            name.push_str(title);
        }
        if name.is_empty() {
            name = "Oneshot".into();
        }
        let item = chapter(path, id, &name, number.and_then(|s| s.parse().ok()))?;
        publication.credit(&item, row["scanlator"].as_str());
        dates.push(row["created_at"].as_str().unwrap_or_default().to_owned());
        chapters.push(item);
    }
    upload_dates(&mut chapters, &dates);
    Ok(Index {
        publication,
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let row = read(id)?;
    if row["manga_id"] != path.strip_prefix("title/").ok_or(DENIED)? {
        return Err(DENIED.into());
    }
    let mut urls = vec![];
    for page in array(&row["image"])? {
        let s = required(page)?;
        if s.starts_with("https://") {
            let host = origin(s)?;
            if matches!(
                host,
                "https://uploads.mangadex.org" | "https://cmdxd98sb0x3yprd.mangadex.network"
            ) {
                urls.push(format!("{CDN}{}", &s[host.len()..]));
            } else {
                urls.push(s.to_owned());
            }
        } else {
            let prefix = required(&row["prefix"])?;
            work_path(prefix, "")?;
            work_path(s, "")?;
            urls.push(format!("{CDN}/data/{}/{}", encode(prefix), encode(s)));
        }
    }
    Ok(Images::Direct(urls))
}
