use crate::{SITE, reader::*};
use omnira_source_sdk::templates::catalog::Select;

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sırala",
    options: &[
        ("Okunma ↓", "azalan-siralama"),
        ("Varsayılan", "normal-siralama"),
        ("Okunma ↑", "artan-siralama"),
    ],
};
const TYPE: Select<'static> = Select {
    id: "type",
    label: "Tür",
    options: &[
        ("Hepsi", "tum-turler"),
        ("Webtoon", "webtoon"),
        ("Manhwa", "manhwa"),
        ("Manhua", "manhua"),
        ("Manga", "manga"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![SORT.definition(), TYPE.definition()]
}

const API: &str = "https://api.mangatepesi.com/api";

fn split(path: &str) -> ResultOf<(&str, &str)> {
    let (slug, id) = path.split_once('/').ok_or(DENIED)?;
    work_path(slug, "")?;
    decimal(id)?;
    Ok((slug, id))
}

pub fn validate(path: &str) -> ResultOf<()> {
    split(path.strip_prefix("manga/").ok_or(DENIED)?).map(|_| ())
}

fn work(row: &Value) -> ResultOf<String> {
    let path = format!(
        "manga/{}/{}",
        required(&row["titleUrl"])?,
        row["mangaId"].as_u64().ok_or(BAD)?
    );
    validate(&path)?;
    Ok(path)
}

fn episode(series: &str, id: &str) -> ResultOf<Value> {
    work_path(series, "")?;
    split(id)?;
    json(&format!("{API}/manga/{series}/chapter/{id}"))
}

pub fn catalog(mode: &str, q: &str, _: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(input) = q.strip_prefix(&format!("{SITE}/manga/")) {
        let raw = input
            .split(['?', '#'])
            .next()
            .ok_or(BAD)?
            .trim_end_matches('/');
        let (slug, id) = raw.split_once('/').ok_or(BAD)?;
        let path = if id.contains('/') {
            work(&episode(slug, id)?["manga"])?
        } else {
            format!("manga/{raw}")
        };
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let latest = mode == "latest";
    let v = if latest {
        json(&format!("{API}/home"))?
    } else {
        let sort = SORT.selected(filters)?.unwrap_or("azalan-siralama");
        let kind = TYPE.selected(filters)?.unwrap_or("tum-turler");
        json(&format!("{API}/mangaList?siralama={sort}&tur={kind}"))?
    };
    let rows = if latest {
        &v["lastFifteenChapters"]
    } else {
        &v
    };
    let query = q.trim().to_lowercase();
    let mut books = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for entry in array(rows)? {
        let row = if latest { &entry["manga"] } else { entry };
        let path = work(row)?;
        let title = required(&row["title"])?;
        if title.to_lowercase().contains(&query) && seen.insert(path.clone()) {
            books.push(book(&path, title, row["imgUrl"].as_str())?);
        }
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

fn series(path: &str) -> ResultOf<Value> {
    let v = json(&format!("{API}/{path}"))?;
    if work(&v["manga"])? != path {
        return Err(DENIED.into());
    }
    Ok(v)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let data = series(path)?;
    let row = &data["manga"];
    let mut genres = vec![];
    for text in row["mangaType"].as_str().into_iter().chain(
        row["mangaCategories"]
            .as_str()
            .unwrap_or_default()
            .split(','),
    ) {
        let name = text.trim().to_owned();
        if !name.is_empty() && !genres.contains(&name) {
            genres.push(name);
        }
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.into(),
        author: None,
        genres,
        cover_url: cover(row["imgUrl"].as_str()),
        description: row["description"].as_str().map(str::to_owned),
        status: row["mangaStatus"].as_str().map(str::to_owned),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let data = series(path)?;
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in array(&data["chapters"])?.iter().rev() {
        let id = format!(
            "{}/{}",
            required(&row["chapterNameUrl"])?,
            row["id"].as_u64().ok_or(BAD)?
        );
        split(&id)?;
        dates.push(
            row["createdAt"]
                .as_str()
                .map(|s| format!("{s}+03:00"))
                .unwrap_or_default(),
        );
        chapters.push(chapter(path, &id, required(&row["chapterName"])?, None)?);
    }
    upload_dates(&mut chapters, &dates);
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let (series, _) = split(path.strip_prefix("manga/").ok_or(DENIED)?)?;
    let data = episode(series, id)?;
    if work(&data["manga"])? != path {
        return Err(DENIED.into());
    }
    Ok(Images::Direct(
        array(&data["images"])?
            .iter()
            .map(|v| image(SITE, required(&v["imgUrl"])?))
            .collect::<ResultOf<_>>()?,
    ))
}
