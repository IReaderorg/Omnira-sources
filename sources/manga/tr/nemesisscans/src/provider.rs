use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sırala",
    options: &[
        ("En Yeni", "newest"),
        ("En Eski", "oldest"),
        ("A-Z", "title"),
    ],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Tür",
    options: &[
        ("Tümü", ""),
        ("Aksiyon", "Action"),
        ("Macera", "Adventure"),
        ("Komedi", "Comedy"),
        ("Dram", "Drama"),
        ("Fantastik", "Fantasy"),
        ("Korku", "Horror"),
        ("Gizem", "Mystery"),
        ("Romantizm", "Romance"),
        ("Bilim Kurgu", "Sci-Fi"),
        ("Günlük Yaşam", "Slice of Life"),
        ("Spor", "Sports"),
        ("Doğaüstü", "Supernatural"),
        ("Gerilim", "Thriller"),
        ("Mecha", "Mecha"),
        ("Müzik", "Music"),
        ("Psikolojik", "Psychological"),
        ("Ecchi", "Ecchi"),
        ("Yetişkin", "Hentai"),
        ("Yaoi", "Yaoi"),
        ("Yuri", "Yuri"),
        ("Shounen", "Shounen"),
        ("Shoujo", "Shoujo"),
        ("Seinen", "Seinen"),
        ("Josei", "Josei"),
        ("Isekai", "Isekai"),
        ("Tarihi", "Historical"),
        ("Okul", "School"),
        ("Harem", "Harem"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![SORT.definition(), GENRE.definition()]
}

const API: &str = "https://yahsirou.xyz";

fn card(row: &Value) -> ResultOf<BookItem> {
    let path = format!("series/{}", row["_id"].as_u64().ok_or(BAD)?);
    let title =
        required(&row["title"]["english"]).or_else(|_| required(&row["title"]["romaji"]))?;
    book(&path, title, row["poster"].as_str())
}

pub fn validate(path: &str) -> ResultOf<()> {
    decimal(path.strip_prefix("series/").ok_or(DENIED)?).map(|_| ())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/series/")) {
        let path = format!(
            "series/{}",
            raw.split(['/', '?', '#']).next().ok_or(DENIED)?
        );
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let url = if mode == "latest" {
        format!("{API}/latestepisodes?limit=50")
    } else if !q.trim().is_empty() {
        format!("{API}/series/search?q={}&page={n}", encode(q.trim()))
    } else {
        let mut url = format!(
            "{API}/series/browse?sort={}",
            SORT.selected(filters)?.unwrap_or("newest")
        );
        if let Some(genre) = GENRE.selected(filters)?.filter(|s| !s.is_empty()) {
            url.push_str(&format!("&genre={}", encode(genre)));
        }
        format!("{url}&page={n}")
    };
    let v = json(&url)?;
    let mut seen = std::collections::BTreeSet::new();
    let mut books = vec![];
    for row in array(&v["data"])? {
        let item = card(if mode == "latest" {
            &row["series"]
        } else {
            row
        })?;
        if seen.insert(item.key.clone()) {
            books.push(item);
        }
    }
    let meta = &v["pagination"];
    Ok(BookPage {
        books,
        has_next_page: mode != "latest" && meta["page"].as_u64() < meta["pages"].as_u64(),
    })
}

fn series(path: &str) -> ResultOf<Value> {
    let v = json(&format!("{API}/{path}"))?;
    if card(&v["series"])?.key != format!("{SITE}/{path}") {
        return Err(DENIED.into());
    }
    Ok(v)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let v = series(path)?;
    let row = &v["series"];
    let item = card(row)?;
    Ok(BookDetails {
        key: item.key,
        title: item.title,
        cover_url: item.cover_url,
        author: None,
        description: row["description"]
            .as_str()
            .map(Node::parse)
            .transpose()?
            .map(|doc| doc.text()),
        genres: row["genres"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        status: if row["isFinished"] == true {
            Some("FINISHED".into())
        } else {
            row["status"].as_str().map(str::to_owned)
        },
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let data = series(path)?;
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in array(&data["episodes"])? {
        let number = row["episodeNumber"].as_f64().ok_or(BAD)?;
        let title = match required(&row["episodeName"]) {
            Ok(name) => format!("Bölüm {number} - {name}"),
            Err(_) => format!("Bölüm {number}"),
        };
        dates.push(row["createdAt"].as_str().unwrap_or_default().to_owned());
        chapters.push(chapter(
            path,
            &number.to_string(),
            &title,
            Some(number as f32),
        )?);
    }
    upload_dates(&mut chapters, &dates);
    chapters.sort_by(|a, b| {
        b.number
            .partial_cmp(&a.number)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let v = json(&format!("{API}/{path}/episodes/{id}"))?;
    let items = &v["episode"]["images"];
    let mut pages = vec![];
    for row in array(items)? {
        pages.push((
            row["order"].as_i64().ok_or(BAD)?,
            image(SITE, required(&row["url"])?)?,
        ));
    }
    pages.sort_by_key(|(n, _)| *n);
    Ok(Images::Direct(
        pages.into_iter().map(|(_, src)| src).collect(),
    ))
}
