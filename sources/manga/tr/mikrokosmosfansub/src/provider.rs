use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const TYPE: Select<'static> = Select {
    id: "type",
    label: "Tür",
    options: &[
        ("Tümü", ""),
        ("Manhwa", "Manhwa"),
        ("Webtoon", "Webtoon"),
        ("Manga", "Manga"),
        ("Manhua", "Manhua"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Durum",
    options: &[
        ("Tümü", ""),
        ("Devam Ediyor", "Devam Ediyor"),
        ("Tamamlandı", "Tamamlandı"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![TYPE.definition(), STATUS.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "")
}

fn series() -> ResultOf<Vec<Value>> {
    let data = json(&format!("{SITE}/api/series"))?;
    Ok(array(&data["data"])?
        .iter()
        .filter(|v| v["isDraft"] != true && v["type"] != "Web Novel")
        .cloned()
        .collect())
}

fn entry(path: &str) -> ResultOf<Value> {
    series()?
        .into_iter()
        .find(|row| row["slug"] == path)
        .ok_or_else(|| DENIED.into())
}

pub fn catalog(mode: &str, q: &str, _: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut rows = series()?;
    let kind = TYPE.selected(filters)?.filter(|s| !s.is_empty());
    let status = STATUS.selected(filters)?.filter(|s| !s.is_empty());
    let link = q
        .strip_prefix(&format!("{SITE}/#/"))
        .and_then(|s| s.strip_prefix("seri/").or_else(|| s.strip_prefix("oku/")))
        .and_then(|s| s.split('/').next());
    let query = q.to_lowercase();
    if mode == "popular" {
        rows.sort_by(|a, b| {
            b["rating"]
                .as_f64()
                .unwrap_or_default()
                .total_cmp(&a["rating"].as_f64().unwrap_or_default())
        });
    } else {
        rows.sort_by(|a, b| b["updatedAt"].as_str().cmp(&a["updatedAt"].as_str()));
    }
    let mut books = vec![];
    for row in rows {
        let path = required(&row["slug"])?;
        let title = required(&row["title"])?;
        if let Some(slug) = link {
            if slug != path {
                continue;
            }
        } else if !title.to_lowercase().contains(&query)
            || kind.is_some_and(|s| row["type"] != s)
            || status.is_some_and(|s| row["status"] != s)
        {
            continue;
        }
        validate(path)?;
        books.push(book(path, title, row["coverImage"].as_str())?);
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = entry(path)?;
    let mut genres = vec![required(&row["type"])?.to_owned()];
    for tag in row["genres"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if !genres.iter().any(|g| g.eq_ignore_ascii_case(tag)) {
            genres.push(tag.into());
        }
    }
    let description = if let Some(text) = row["synopsis"].as_str() {
        let doc = Node::parse(text)?;
        Some(field(&doc, "#synopsis")?.unwrap_or_else(|| doc.text()))
    } else {
        None
    };
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.into(),
        genres,
        description,
        author: row["author"].as_str().map(str::to_owned),
        cover_url: cover(row["coverImage"].as_str()),
        status: row["status"].as_str().map(str::to_owned),
    })
}

fn list(path: &str) -> ResultOf<Value> {
    json(&format!("{SITE}/api/series?seriesId={}", encode(path)))
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    entry(path)?;
    let v = list(path)?;
    let mut items: Vec<_> = array(&v["chapters"])?.iter().collect();
    items.sort_by(|a, b| {
        b["number"]
            .as_f64()
            .unwrap_or_default()
            .total_cmp(&a["number"].as_f64().unwrap_or_default())
            .then_with(|| {
                b["publishedDate"]
                    .as_str()
                    .cmp(&a["publishedDate"].as_str())
            })
    });
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in items {
        dates.push(
            row["publishedDate"]
                .as_str()
                .map(|s| format!("{s}T00:00:00+03:00"))
                .unwrap_or_default(),
        );
        chapters.push(chapter(
            path,
            required(&row["id"])?,
            required(&row["title"])?,
            row["number"].as_f64().map(|v| v as f32),
        )?);
    }
    upload_dates(&mut chapters, &dates);
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let v = list(path)?;
    let row = array(&v["chapters"])?
        .iter()
        .find(|v| v["id"] == id)
        .ok_or(DENIED)?;
    let mut urls = vec![];
    for page in array(&row["images"])? {
        let src = required(page)?;
        if !src.starts_with("https://imgbox.com/") && !src.starts_with("http://www.w3.org/") {
            urls.push(image(SITE, src)?);
        }
    }
    Ok(Images::Direct(urls))
}
