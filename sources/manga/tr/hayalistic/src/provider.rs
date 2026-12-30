use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sıralama",
    options: &[
        ("Popüler", "popular"),
        ("Son Güncellenen", "updated"),
        ("Yeni Eklenen", "new"),
        ("A-Z", "az"),
    ],
};
const COMPLETED: Select<'static> = Select {
    id: "completed",
    label: "Tamamlanan",
    options: &[("Hayır", ""), ("Evet", "completed")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        COMPLETED.definition(),
        FilterDef::Text {
            id: "genre".into(),
            label: "Tür".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

fn slug(path: &str) -> ResultOf<&str> {
    Ok(path
        .strip_prefix("manga/")
        .ok_or(DENIED)?
        .trim_end_matches('/'))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(link) = q
        .strip_prefix(&format!("{SITE}/series/"))
        .or_else(|| q.strip_prefix(&format!("{SITE}/manga/")))
    {
        let path = format!("manga/{}/", link.split(['/', '?', '#']).next().ok_or(BAD)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let sort = match mode {
        "popular" => "popular",
        "latest" => "updated",
        _ => SORT.selected(filters)?.unwrap_or("popular"),
    };
    let mut url = format!("{SITE}/api/series?sort={sort}");
    if !q.is_empty() {
        url.push_str(&format!("&search={}", encode(q)));
    }
    let genre = filter_text(filters, "genre");
    if !genre.is_empty() {
        url.push_str(&format!("&genre={}", encode(genre)));
    }
    if COMPLETED.selected(filters)? == Some("completed") {
        url.push_str("&collection=completed");
    }
    let v = json(&format!("{url}&page={n}"))?;
    let mut books = vec![];
    for row in array(&v["items"])?.iter().filter(|v| v["type"] != "novel") {
        let path = format!("manga/{}/", required(&row["slug"])?);
        validate(&path)?;
        books.push(book(
            &path,
            required(&row["title"])?,
            row["coverUrl"].as_str(),
        )?);
    }
    let meta = &v["pagination"];
    Ok(BookPage {
        books,
        has_next_page: meta["page"].as_u64() < meta["pages"].as_u64(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let name = slug(path)?;
    let data = json(&format!("{SITE}/api/series/{name}"))?;
    let row = &data["item"];
    if row["type"] == "novel" || row["slug"] != name {
        return Err(DENIED.into());
    }
    let names = |keys: &[&str]| {
        keys.iter()
            .flat_map(|key| row[*key].as_array().into_iter().flatten())
            .filter_map(|v| v["name"].as_str().map(str::to_owned))
            .collect::<Vec<_>>()
    };
    let people = names(&["authors", "artists"]);
    let mut genres = vec![required(&row["type"])?.to_string()];
    genres.extend(names(&["genres", "tags"]));
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.into(),
        cover_url: cover(row["coverUrl"].as_str()),
        author: (!people.is_empty()).then(|| people.join(", ")),
        status: row["status"].as_str().map(str::to_owned),
        genres,
        description: row["description"]
            .as_str()
            .map(Node::parse)
            .transpose()?
            .map(|doc| doc.text()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut publication = Publication::default();
    let data = json(&format!(
        "{SITE}/api/series/{}/chapters?page={n}&limit=50",
        slug(path)?
    ))?;
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in array(&data["items"])? {
        let id = required(&row["id"])?;
        work_path(id, "")?;
        let mut name = required(&row["displayNumber"])?.to_string();
        if let Ok(extra) = required(&row["extendedTitle"]).or_else(|_| required(&row["title"]))
            && extra != name
        {
            name.push_str(&format!(" — {extra}"));
        }
        dates.push(row["publishedAt"].as_str().unwrap_or_default().to_owned());
        let item = chapter(path, id, &name, row["number"].as_f64().map(|n| n as f32))?;
        publication.credit(&item, row["volume"]["name"].as_str());
        chapters.push(item);
    }
    upload_dates(&mut chapters, &dates);
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: data["hasMore"] == true,
        },
        publication,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let raw = component_data(&format!(
        "{SITE}/series/{}/chapter/id-{id}?_rsc",
        slug(path)?
    ))?;
    let data = crate::next::flight(&raw, |v| {
        v.get("imagePageIds").is_some() && v["images"].is_array()
    })?;
    let mut pages = vec![];
    for src in array(&data["images"])? {
        let url = image(SITE, required(src)?)?;
        if origin(&url)? != SITE {
            return Err(DENIED.into());
        }
        pages.push(url);
    }
    Ok(Images::Temporary(pages))
}
