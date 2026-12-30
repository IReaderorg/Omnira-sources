//! Public LoneSeal search, series index and plain chapter pages.
//! Keiyoushi LoneSeal.kt, Filters.kt, Dto.kt and per-site overrides.
use crate::{API, PROFILE, SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component;

const SORT: &[(&str, &str)] = &[
    ("Top Views", "views"),
    ("Latest", "latest"),
    ("New", "new"),
    ("Top Rate", "rate"),
    ("Top Bookmark", "bookmark"),
    ("Title A-Z", "az"),
    ("Title Z-A", "za"),
];
const ORDER: &[(&str, &str)] = &[("Descending", "desc"), ("Ascending", "asc")];
const STATUS: &[(&str, &str)] = &[
    ("All", ""),
    ("Ongoing", "ONGOING"),
    ("Completed", "COMPLETED"),
    ("Hiatus", "HIATUS"),
];
const TYPES: &[(&str, &str)] = &[
    ("All", ""),
    ("Manga", "MANGA"),
    ("Manhwa", "MANHWA"),
    ("Manhua", "MANHUA"),
];

const COLOR: &[(&str, &str)] = &[("All", ""), ("Full Color", "FULL_COLOR"), ("B&W", "BW")];
const READING: &[(&str, &str)] = &[
    ("All", ""),
    ("Vertical Scroll", "VERTICAL_SCROLL"),
    ("Page", "PAGE"),
];
const SERIES_TAG: &[(&str, &str)] = &[("All", ""), ("ST8", "ST8"), ("BL", "BL")];
const PROJECT: &[(&str, &str)] = &[("All", ""), ("Project Only", "1")];

type ChoiceSet = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

fn choices_for_site() -> impl Iterator<Item = ChoiceSet> {
    let variant = match PROFILE {
        "dreamteamsscans" => Some(("series_tag", "Tag", SERIES_TAG)),
        "soulscans" | "ainzscansid" => Some(("project_only", "Project", PROJECT)),
        _ => None,
    };
    [
        ("sort", "Sort", SORT),
        ("order", "Order", ORDER),
        ("status", "Status", STATUS),
        ("comic_type", "Type", TYPES),
        ("color_format", "Color", COLOR),
        ("reading_format", "Reading", READING),
    ]
    .into_iter()
    .chain(variant)
}

pub fn filters() -> Vec<FilterDef> {
    choices_for_site()
        .map(|(id, label, options)| FilterDef::Select {
            id: id.into(),
            label: label.into(),
            options: options.iter().map(|(s, _)| s.to_string()).collect(),
        })
        .chain(
            ["Author", "Artist", "Publisher"]
                .into_iter()
                .map(|label| FilterDef::Text {
                    id: label.to_lowercase(),
                    label: label.into(),
                }),
        )
        .collect()
}

fn slug(s: &str) -> ResultOf<&str> {
    if s.is_empty() || s.len() > 200 || !s.chars().all(|c| c.is_alphanumeric() || "-_".contains(c))
    {
        return Err(DENIED.into());
    }
    Ok(s)
}
fn work(path: &str) -> ResultOf<&str> {
    slug(path.strip_prefix("comic/").ok_or(DENIED)?)
}
pub fn validate(path: &str) -> ResultOf<()> {
    work(path).map(|_| ())
}

fn image_url(raw: &str) -> ResultOf<String> {
    // Keep the provider's original authority and size. A proxy parameter
    // cannot grant access to the target of an arbitrary nested URL.
    if raw
        .split('?')
        .next()
        .is_some_and(|s| s.ends_with("/agc-mirror/image-proxy"))
    {
        return Err(DENIED.into());
    }
    image(API, raw)
}

fn poster(row: &Value) -> Option<String> {
    image_url(row["poster_image_url"].as_str()?).ok()
}

fn restricted(row: &Value) -> bool {
    ["is_locked", "is_premium", "login_required", "is_scrambled"]
        .iter()
        .any(|field| match row.get(*field) {
            None | Some(Value::Null) => false,
            Some(v) => !(v == false || v == 0 || v == "false" || v == "0"),
        })
        || !row["scramble_data"].is_null()
}

pub fn catalog(mode: &str, q: &str, n: u32, params: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(path) = q.strip_prefix(&format!("{SITE}/")) {
        return Ok(one_book(details(path.trim_end_matches('/'))?));
    }
    let latest = mode == "latest";
    let mut url = format!("{API}/api/search?type=COMIC&limit=20&page={n}");
    if latest {
        if n > 1 {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        url =
            format!("{API}/api/comic/home-sections?sections=latest_comic_updates&updateLimit=240");
    } else if mode == "popular" {
        url.push_str("&sort=views&order=desc");
    } else {
        if !q.is_empty() {
            url.push_str(&format!("&q={}", encode_query_component(q)))
        }
        for (id, _, options) in choices_for_site() {
            if let Some((_, v)) = options
                .iter()
                .find(|(label, _)| *label == filter_text(params, id))
                && !v.is_empty()
            {
                url.push_str(&format!("&{id}={v}"));
            }
        }
        for id in ["author", "artist", "publisher"] {
            let v = filter_text(params, id);
            if !v.is_empty() {
                url.push_str(&format!("&{id}={}", encode_query_component(v)))
            }
        }
    }
    let value = xhr_json(&url)?;
    let (items, key, title) = if latest {
        ("latest_comic_updates", "series_slug", "series_title")
    } else {
        ("data", "slug", "title")
    };
    let mut books = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for row in array(&value[items])? {
        let id = slug(required(&row[key])?)?;
        if !restricted(row) && seen.insert(id) {
            books.push(book(
                &format!("comic/{id}"),
                required(&row[title])?,
                poster(row).as_deref(),
            )?);
        }
    }
    let has_next_page = if latest {
        false
    } else {
        let limit = value["limit"]
            .as_u64()
            .filter(|v| (1..=4096).contains(v))
            .ok_or(BAD)?;
        u64::from(n) * limit < value["total"].as_u64().ok_or(BAD)?
    };
    Ok(BookPage {
        books,
        has_next_page,
    })
}

fn series(path: &str) -> ResultOf<Value> {
    let id = work(path)?;
    let row = xhr_json(&format!("{API}/api/series/comic/{id}"))?;
    if row["slug"] != id || restricted(&row) {
        return Err(DENIED.into());
    }
    Ok(row)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = series(path)?;
    let mut genres = Vec::new();
    if let Some(primary) = row["primary_genre"].as_str().filter(|s| !s.is_empty()) {
        genres.push(primary.into())
    }
    for genre in array(&row["genres"])? {
        let name = required(&genre["name"])?.to_owned();
        if !genres.contains(&name) {
            genres.push(name)
        }
    }
    let description = row["synopsis"]
        .as_str()
        .map(Node::parse)
        .transpose()?
        .map(|doc| doc.text());
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.into(),
        cover_url: cover(poster(&row).as_deref()),
        description,
        genres,
        author: row["author_name"].as_str().map(str::to_owned),
        status: match row["comic_status"]
            .as_str()
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str()
        {
            "ongoing" => Some("Ongoing".into()),
            "completed" => Some("Completed".into()),
            "hiatus" => Some("Hiatus".into()),
            _ => None,
        },
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut page = ChapterPage {
        chapters: Vec::new(),
        has_next_page: false,
    };
    if n != 1 {
        return Ok(page.into());
    }
    let value = series(path)?;
    let mut dates = Vec::new();
    for row in array(&value["units"])? {
        if restricted(row) {
            continue;
        }
        let id = slug(required(&row["slug"])?)?;
        if path.len() + id.len() + "/episode/".len() > 256 {
            return Err(LIMIT.into());
        }
        let number = row["number"].as_f64().ok_or(BAD)?;
        let mut title = format!("Chapter {number}");
        if PROFILE == "dreamteamsscans"
            && let Some(t) = row["title"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case(&title))
        {
            title.push_str(" - ");
            title.push_str(t);
        }
        page.chapters
            .push(chapter(path, id, &title, Some(number as f32))?);
        dates.push(row["created_at"].as_str().unwrap_or_default().into());
    }
    upload_dates(&mut page.chapters, &dates);
    Ok(Index {
        page,
        publication: Publication::titled(required(&value["title"])?),
    })
}

fn advertisement(url: &str) -> bool {
    let name = url
        .split('?')
        .next()
        .unwrap_or_default()
        .rsplit('/')
        .next()
        .unwrap_or_default();
    if matches!(name, "00.0.jpg" | "00.1.jpg") {
        return true;
    }
    let Some((stem, ext)) = name.rsplit_once('.') else {
        return false;
    };
    let (base, num) = stem
        .split_once('-')
        .map_or((stem, None), |(a, b)| (a, Some(b)));
    matches!(base, "995" | "996" | "997" | "998" | "999")
        && !ext.is_empty()
        && ext.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && num.is_none_or(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let data = xhr_json(&format!(
        "{API}/api/series/comic/{}/chapter/{}",
        work(path)?,
        slug(id)?
    ))?;
    let row = &data["chapter"];
    if restricted(&data) || restricted(row) || row.get("slug").is_some_and(|s| s != id) {
        return Err(DENIED.into());
    }
    let pages = array(&row["pages"])?;
    if pages.len() > 1024 {
        return Err(LIMIT.into());
    }
    let mut urls = Vec::with_capacity(pages.len());
    for page in pages {
        if restricted(page) {
            return Err(DENIED.into());
        }
        let url = image_url(required(&page["image_url"])?)?;
        if PROFILE != "ainzscansid" || !advertisement(&url) {
            urls.push(url)
        }
    }
    if urls.is_empty() {
        return Err(BAD.into());
    }
    Ok(Images::Direct(urls))
}
