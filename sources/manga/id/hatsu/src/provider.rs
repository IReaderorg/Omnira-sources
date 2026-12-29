use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORTBY: Select<'static> = Select {
    id: "sortby",
    label: "Urutkan",
    options: &[
        ("Populer", "popular"),
        ("Update", "updated"),
        ("Judul", "title"),
        ("Baru Ditambah", "created"),
    ],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Urutan",
    options: &[("Menurun", "desc"), ("Menaik", "asc")],
};
const KIND: Select<'static> = Select {
    id: "kind",
    label: "Tipe",
    options: &[
        ("Semua", ""),
        ("Manga", "MANGA"),
        ("Manhwa", "MANHWA"),
        ("Manhua", "MANHUA"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("Semua", ""),
        ("Ongoing", "ONGOING"),
        ("Tamat", "COMPLETED"),
    ],
};
const PROJECT: Select<'static> = Select {
    id: "project",
    label: "Project",
    options: &[("Semua", ""), ("Project", "project")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORTBY.definition(),
        SORT.definition(),
        KIND.definition(),
        STATUS.definition(),
        PROJECT.definition(),
        FilterDef::Text {
            id: "genre".into(),
            label: "Genre".into(),
        },
    ]
}

use crate::numbered;

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q
        .strip_prefix(&format!("{SITE}/manga/"))
        .or_else(|| q.strip_prefix("https://hatsu.to/manga/"))
    {
        let path = format!("manga/{}", raw.split(['/', '?', '#']).next().ok_or(BAD)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let (url, key) = if PROJECT.selected(filters)? == Some("project") {
        (
            format!("{SITE}/api/public/manga/project?layout=vertical&page={n}&limit=24"),
            "project",
        )
    } else {
        let mut url = format!("{SITE}/api/public/library/search?page={n}&limit=24");
        if !q.is_empty() {
            url.push_str(&format!("&query={}", encode(q.trim())));
        }
        let by = if mode == "latest" {
            "updated"
        } else {
            SORTBY.selected(filters)?.unwrap_or("popular")
        };
        let sort = SORT.selected(filters)?.unwrap_or("desc");
        url.push_str(&format!("&sortBy={by}&sort={sort}"));
        for (key, option) in [("type", KIND), ("status", STATUS)] {
            if let Some(value) = option.selected(filters)?.filter(|s| !s.is_empty()) {
                url.push_str(&format!("&{key}={value}"));
            }
        }
        let genre = filter_text(filters, "genre");
        if !genre.is_empty() {
            let data = numbered::response(xhr_json(&format!("{SITE}/api/user/genres"))?)?;
            for id in numbered::genres(&data["allGenres"], genre, "id")? {
                url.push_str(&format!("&genre={}", encode(&id)));
            }
        }
        (url, "mangas")
    };
    let v = numbered::response(xhr_json(&url)?)?;
    let mut books = vec![];
    for row in array(&v[key])? {
        let path = format!("manga/{}", required(&row["slug"])?);
        validate(&path)?;
        books.push(book(
            &path,
            required(&row["title"])?,
            row["featuredImage"].as_str(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: u64::from(n) * 24 < v["total"].as_u64().ok_or(BAD)?,
    })
}

fn detail(path: &str) -> ResultOf<Value> {
    let row = numbered::response(xhr_json(&format!("{SITE}/api/public/{path}"))?)?;
    if row["slug"] != path.strip_prefix("manga/").ok_or(DENIED)? {
        return Err(DENIED.into());
    }
    Ok(row)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = detail(path)?;
    let names = |key: &str| -> Vec<String> {
        row["metadata"][key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v["name"].as_str().map(str::to_owned))
            .collect()
    };
    let mut people = names("author");
    people.extend(names("artist"));
    let mut genres = names("genre");
    if let Some(kind) = row["type"].as_str() {
        genres.insert(0, kind.into());
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.into(),
        genres,
        author: (!people.is_empty()).then(|| people.join(", ")),
        status: row["status"].as_str().map(str::to_owned),
        cover_url: cover(row["featuredImage"].as_str()),
        description: row["description"]
            .as_str()
            .map(Node::parse)
            .transpose()?
            .map(|doc| doc.text()),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    numbered::records(
        path,
        array(&detail(path)?["chapters"]["chapters"])?,
        "number",
    )
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let slug = path.strip_prefix("manga/").ok_or(DENIED)?;
    let url = format!("{SITE}/api/public/chapter/{id}?mangaSlug={}", encode(slug));
    let v = numbered::response(chapter_json(&url, &format!("{SITE}/{path}/chapter-{id}"))?)?;
    numbered::ordered(&v["medias"], "filePath")
}
