use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sıralama",
    options: &[
        ("Popülerlik", "metadata.popularity"),
        ("Son Güncelleme", "updated"),
        ("Alfabetik", "title_turkish"),
        ("Puanlama", "metadata.averageScore"),
        ("Yeni Eklenenler", "created"),
    ],
};
const DIRECTION: Select<'static> = Select {
    id: "direction",
    label: "Yön",
    options: &[("Azalan", "-"), ("Artan", "")],
};
const TRANSLATION: Select<'static> = Select {
    id: "translation",
    label: "Çeviri Türü",
    options: &[
        ("Hepsi", ""),
        ("İnsan", "is_machine = false"),
        ("Makine", "is_machine = true"),
    ],
};
const FORMAT: Select<'static> = Select {
    id: "format",
    label: "Format",
    options: &[
        ("Hepsi", ""),
        ("Manga", "type = \"MANGA\""),
        ("Manhwa", "type = \"MANHWA\""),
        ("Manhua", "type = \"MANHUA\""),
        ("Tek Bölüm", "type = \"ONE_SHOT\""),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Durum",
    options: &[
        ("Hepsi", ""),
        ("Devam Ediyor", "status = \"RELEASING\""),
        ("Tamamlandı", "status = \"FINISHED\""),
        ("Ara Verildi", "status = \"HIATUS\""),
        ("İptal Edildi", "status = \"CANCELLED\""),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        DIRECTION.definition(),
        TRANSLATION.definition(),
        FORMAT.definition(),
        STATUS.definition(),
        FilterDef::Text {
            id: "genres".into(),
            label: "Türler".into(),
        },
    ]
}

use crate::next::props;

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "seri/")
}

fn file(row: &Value, name: &str) -> ResultOf<String> {
    let collection = required(&row["collectionId"])?;
    let id = required(&row["id"])?;
    for part in [collection, id, name] {
        work_path(part, "")?;
    }
    Ok(format!("{SITE}/api/pb/api/files/{collection}/{id}/{name}"))
}

fn card(row: &Value) -> ResultOf<BookItem> {
    let path = format!("seri/{}", required(&row["slug"])?);
    validate(&path)?;
    let title = ["title_turkish", "title_romaji", "title_english"]
        .into_iter()
        .find_map(|k| required(&row[k]).ok())
        .ok_or(BAD)?;
    let src = if let Ok(name) = required(&row["cover"]) {
        Some(file(row, name)?)
    } else {
        row["cover_url"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(|s| s.replacen("https://api.saficizgi.com/", "/api/pb/", 1))
    };
    book(&path, title, src.as_deref())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(link) = q
        .strip_prefix(&format!("{SITE}/"))
        .or_else(|| q.strip_prefix("https://www.saficizgi.com/"))
        && let Some(slug) = link
            .strip_prefix("seri/")
            .or_else(|| link.strip_prefix("oku/"))
    {
        let path = format!("seri/{}", slug.split(['/', '?', '#']).next().ok_or(BAD)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    if mode == "latest" {
        let page = if n == 1 { "" } else { "makine" };
        let doc = document(&format!("{SITE}/{page}"))?;
        let mut books = vec![];
        for a in doc.select("a[href^='/seri/']:has(img)")? {
            let link = href(&a)?;
            let path = link.split('/').take(2).collect::<Vec<_>>().join("/");
            validate(&path)?;
            books.push(book(&path, &attr(&a, "img", "alt")?.ok_or(BAD)?, None)?);
        }
        return Ok(BookPage {
            books,
            has_next_page: n == 1,
        });
    }
    let mut conditions = vec!["is_active = true".to_string()];
    if !q.trim().is_empty() {
        let mut start = true;
        let mut pattern = String::new();
        for c in q.trim().chars() {
            let replace =
                c.is_control() || "'’\"\\".contains(c) || (start && "çğıiöşüÇĞIİÖŞÜ".contains(c));
            pattern.push(if replace { '_' } else { c });
            start = c.is_whitespace();
        }
        let terms = ["title_turkish", "title_romaji", "title_english"]
            .map(|k| format!("{k} ~ \"%{pattern}%\""));
        conditions.push(format!("({})", terms.join(" || ")));
    }
    for opt in [TRANSLATION, FORMAT, STATUS] {
        if let Some(condition) = opt.selected(filters)?.filter(|s| !s.is_empty()) {
            conditions.push(condition.into());
        }
    }
    for name in filter_text(filters, "genres")
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if !name
            .chars()
            .all(|c| c.is_alphanumeric() || " -&".contains(c))
        {
            return Err(UNSUPPORTED.into());
        }
        conditions.push(format!("genres ~ \"{name}\""));
    }
    let sort = SORT.selected(filters)?.unwrap_or("metadata.popularity");
    let dir = DIRECTION.selected(filters)?.unwrap_or("-");
    let filter = encode(&conditions.join(" && "));
    let data = json(&format!(
        "{SITE}/api/pb/api/collections/manga/records?page={n}&perPage=60&filter={filter}&sort={dir}{sort}"
    ))?;
    let books = array(&data["items"])?
        .iter()
        .map(card)
        .collect::<ResultOf<_>>()?;
    Ok(BookPage {
        books,
        has_next_page: data["page"].as_u64() < data["totalPages"].as_u64(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let row = props(&doc, |v| {
        v["title_turkish"].is_string() && v["collectionId"].is_string() && v["slug"].is_string()
    })?;
    let item = card(&row)?;
    if item.key != format!("{SITE}/{path}") || row["is_active"] == false {
        return Err(DENIED.into());
    }
    let meta = &row["metadata"];
    let mut people = vec![];
    if let Ok(romaji) = required(&row["title_romaji"])
        && meta["title"]["romaji"]
            .as_str()
            .is_some_and(|s| s.starts_with(romaji))
    {
        for edge in meta["staff"]["edges"].as_array().into_iter().flatten() {
            if edge["role"]
                .as_str()
                .is_some_and(|s| s.split_whitespace().any(|r| matches!(r, "Story" | "Art")))
                && let Ok(name) = required(&edge["node"]["name"]["full"])
                && !people.contains(&name)
            {
                people.push(name);
            }
        }
    }
    Ok(BookDetails {
        key: item.key,
        title: item.title,
        cover_url: item.cover_url,
        author: (!people.is_empty()).then(|| people.join(", ")),
        status: row["status"].as_str().map(str::to_owned),
        description: row["description"].as_str().map(str::to_owned),
        genres: row["genres"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
    })
}

fn series(path: &str) -> ResultOf<(Value, Publication, Option<String>)> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let v = props(&doc, |v| v["slug"].is_string() && v["chapters"].is_array())?;
    if v["slug"] != path.strip_prefix("seri/").ok_or(DENIED)? || v["is_active"] == false {
        return Err(DENIED.into());
    }
    let metadata = props(&doc, |row| {
        row["slug"] == v["slug"] && row["title_turkish"].is_string()
    })
    .ok();
    let row = metadata.as_ref().unwrap_or(&v);
    if row.get("is_active").is_some_and(|flag| flag != true) {
        return Err(DENIED.into());
    }
    let title = ["title_turkish", "title_romaji", "title_english"]
        .into_iter()
        .find_map(|key| required(&row[key]).ok().map(str::to_owned));
    let team = row["metadata"]["team_name"].as_str().map(str::to_owned);
    Ok((
        v,
        Publication {
            title,
            ..Publication::default()
        },
        team,
    ))
}

pub fn chapters(path: &str, _: u32) -> ResultOf<Index> {
    let (v, mut publication, team) = series(path)?;
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in array(&v["chapters"])? {
        if row["pages"].as_array().is_none_or(|pages| pages.is_empty()) {
            continue;
        }
        let number = row["number"].as_f64().ok_or(BAD)?;
        let title = required(&row["title"])
            .map(str::to_owned)
            .unwrap_or_else(|_| format!("Bölüm {number}"));
        dates.push(
            row["created"]
                .as_str()
                .unwrap_or_default()
                .replace(' ', "T"),
        );
        let item = chapter(path, required(&row["id"])?, &title, Some(number as f32))?;
        publication.credit(&item, team.as_deref());
        chapters.push(item);
    }
    if chapters.is_empty() && !array(&v["chapters"])?.is_empty() {
        return Err(UNSUPPORTED.into());
    }
    upload_dates(&mut chapters, &dates);
    publication.current_index = Some(v);
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}

pub fn images(selected: &Selection<'_>, id: &str) -> ResultOf<Images> {
    let v = selected.index()?;
    let mut rows = array(&v["chapters"])?.iter().filter(|r| r["id"] == id);
    let row = rows.next().ok_or(DENIED)?;
    if rows.next().is_some() || array(&row["pages"])?.is_empty() {
        return Err(DENIED.into());
    }
    Ok(Images::Direct(
        array(&row["pages"])?
            .iter()
            .map(|v| file(row, required(v)?))
            .collect::<ResultOf<_>>()?,
    ))
}
