use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[("Popular", "views"), ("Latest update", "UpdateAt")],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Genre",
    options: &[
        ("All", ""),
        ("Action", "Action"),
        ("Fantasy", "Fantasy"),
        ("Adventure", "Adventure"),
        ("Comedy", "Comedy"),
        ("Sci-Fi", "Sci-Fi"),
        ("Romance", "Romance"),
        ("Mystery", "Mystery"),
        ("Horror", "Horror"),
        ("Slice of Life", "Slice of Life"),
        ("Supernatural", "Supernatural"),
        ("Isekai", "Isekai"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![SORT.definition(), GENRE.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "komik/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/komik/")).or_else(|| {
        q.strip_prefix(&format!("{SITE}/chapter/"))?
            .rsplit_once("-chapter-")
            .map(|v| v.0)
    }) {
        let path = format!("komik/{}", raw.split(['/', '?', '#']).next().ok_or(BAD)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let (data, has_next_page) = if q.is_empty() {
        let sort = if mode == "latest" {
            "UpdateAt"
        } else {
            SORT.selected(filters)?.unwrap_or("views")
        };
        let mut url = format!("{SITE}/api/list?page={n}&limit=18&sort={sort}&direction=desc");
        if let Some(genre) = GENRE.selected(filters)?.filter(|s| !s.is_empty()) {
            url.push_str(&format!("&genre={}", encode(genre)));
        }
        let mut v = xhr_json(&url)?;
        (v["data"].take(), v["hasNextPage"] == true)
    } else {
        (
            xhr_json(&format!("{SITE}/api/search?q={}", encode(q.trim())))?,
            false,
        )
    };
    let mut books = vec![];
    for row in array(&data)? {
        let path = format!("komik/{}", required(&row["slug"])?);
        validate(&path)?;
        books.push(book(&path, required(&row["name"])?, row["image"].as_str())?);
    }
    Ok(BookPage {
        books,
        has_next_page,
    })
}

fn detail(path: &str) -> ResultOf<Value> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let v = crate::next::props(&doc, |r| r["komikList"].is_array() && r["item"].is_object())?;
    if v["item"]["slug"] != path.strip_prefix("komik/").ok_or(DENIED)? {
        return Err(DENIED.into());
    }
    Ok(v)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let v = detail(path)?;
    let row = &v["item"];
    let mut genres = vec![];
    for tag in ["genre", "themes", "demographic"]
        .iter()
        .flat_map(|k| row[*k].as_array().into_iter().flatten())
    {
        let text = required(tag)?.to_owned();
        if !genres.contains(&text) {
            genres.push(text);
        }
    }
    let lines = ["type", "rilis", "description"]
        .iter()
        .filter_map(|k| row[*k].as_str())
        .collect::<Vec<_>>();
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["name"])?.into(),
        genres,
        description: (!lines.is_empty()).then(|| lines.join("\n")),
        cover_url: cover(row["image"].as_str()),
        author: row["author"].as_str().map(str::to_owned),
        status: row["status"].as_str().map(str::to_owned),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    crate::numbered::records(path, array(&detail(path)?["komikList"])?, "id")
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let slug = path.strip_prefix("komik/").ok_or(DENIED)?;
    let doc = document(&format!("{SITE}/chapter/{slug}-chapter-{id}"))?;
    let v = crate::next::props(&doc, |v| v["subItem"]["img"].is_array())?;
    let urls = array(&v["subItem"]["img"])?
        .iter()
        .map(|v| image(SITE, required(v)?))
        .collect::<ResultOf<Vec<_>>>()?;
    Ok(Images::Direct(urls))
}
