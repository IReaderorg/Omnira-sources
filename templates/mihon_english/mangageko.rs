// SPDX-License-Identifier: Apache-2.0
// Public MangaGeko search contract, Keiyoushi src/en/mangarawclub at
// 79b9d048. Keyword-only search returns HTML. Filtered search returns a
// JSON envelope with the same card markup as the browse listings.
use super::*;

const SORTS: &[(&str, &str)] = &[
    ("Updated", "latest"),
    ("New", "recently_added"),
    ("Popular (Daily)", "popular_daily"),
    ("Popular (Weekly)", "popular_weekly"),
    ("Popular (Monthly)", "popular_monthly"),
    ("Popular (All Time)", "popular_all_time"),
    ("Rating", "rating"),
    ("Title (A-Z)", "az"),
    ("Title (Z-A)", "za"),
];
const STATUS: &[&str] = &["Any", "Ongoing", "Completed", "Hiatus"];
const TYPES: &[&str] = &["Any", "Manga", "Manhwa", "Manhua", "Webtoon"];
const GENRES: &[&str] = &[
    "Action",
    "Adventure",
    "Comedy",
    "Cooking",
    "Manga",
    "Drama",
    "Fantasy",
    "Gender bender",
    "Harem",
    "Historical",
    "Horror",
    "Isekai",
    "Josei",
    "Manhua",
    "Manhwa",
    "Martial arts",
    "Mature",
    "Mecha",
    "Medical",
    "Mystery",
    "One shot",
    "Psychological",
    "Romance",
    "School life",
    "Sci fi",
    "Seinen",
    "Shoujo",
    "Shounen",
    "Slice of life",
    "Sports",
    "Supernatural",
    "Tragedy",
    "Webtoons",
    "Ladies",
];
const FLAGS: [(&str, &str); 3] = [
    ("only_completed", "Only completed series"),
    ("only_translated", "At least 50 translated chapters"),
    ("hide_on_break", "Hide series on hiatus over six months"),
];

pub(super) fn filters() -> Vec<FilterDef> {
    let sorts: Vec<_> = SORTS.iter().map(|s| s.0).collect();
    let mut fields = vec![
        choice("sort", "Sort by", &sorts),
        choice("status", "Status", STATUS),
        choice("type", "Type", TYPES),
        words("include_genres", "Include genres (comma-separated)"),
        words("exclude_genres", "Exclude genres (comma-separated)"),
        words("tags", "Tags (comma-separated)"),
        words("min_chapters", "Minimum chapters"),
        words("max_chapters", "Maximum chapters"),
        words("min_rating", "Minimum rating (0–5)"),
    ];
    fields.extend(FLAGS.map(|(id, label)| FilterDef::Toggle {
        id: id.into(),
        label: label.into(),
        default: false,
    }));
    fields
}

fn option<'a>(value: &'a str, choices: &[&str]) -> Reply<&'a str> {
    match value {
        "" | "Any" => Ok(""),
        v if choices.contains(&v) => Ok(v),
        _ => Err(INVALID.into()),
    }
}

fn genres(value: &str) -> Reply<Vec<&'static str>> {
    let mut selected = vec![];
    for name in value.split(',').map(str::trim).filter(|v| !v.is_empty()) {
        let name = *GENRES
            .iter()
            .find(|g| g.eq_ignore_ascii_case(name))
            .ok_or(INVALID)?;
        if !selected.contains(&name) {
            selected.push(name);
        }
    }
    Ok(selected)
}

pub(super) fn directory(q: &str, n: u32, f: &[FilterValue]) -> Reply<Option<String>> {
    let value = |id: &str| field(f, id);
    let sort = match value("sort") {
        "" => SORTS[0].1,
        key => SORTS.iter().find(|s| s.0 == key).ok_or(INVALID)?.1,
    };
    let status = option(value("status"), STATUS)?;
    let kind = option(value("type"), TYPES)?;
    let include = genres(value("include_genres"))?;
    let exclude = genres(value("exclude_genres"))?;
    if include.iter().any(|name| exclude.contains(name)) {
        return Err(INVALID.into());
    }
    let tags = value("tags")
        .split(',')
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .collect::<Vec<_>>()
        .join(",");
    let mut extra = String::new();
    let mut min = 0;
    for key in ["min_chapters", "max_chapters"] {
        if !value(key).is_empty() {
            let count = value(key).parse::<u32>().map_err(|_| INVALID)?;
            if key == "min_chapters" {
                min = count;
            } else if count < min {
                return Err(INVALID.into());
            }
            extra.push_str(&format!("&{key}={count}"));
        }
    }
    if !value("min_rating").is_empty() {
        let rating = value("min_rating").parse::<f64>().map_err(|_| INVALID)?;
        if !(0.0..=5.0).contains(&rating) {
            return Err(INVALID.into());
        }
        extra.push_str(&format!("&min_rating={}", (rating * 10.0) as u32));
    }
    for (flag, _) in FLAGS {
        match value(flag) {
            "true" => extra.push_str(&format!("&{flag}=1")),
            "" | "false" => (),
            _ => return Err(INVALID.into()),
        }
    }
    if !q.is_empty()
        && sort == SORTS[0].1
        && status.is_empty()
        && kind.is_empty()
        && extra.is_empty()
        && include.is_empty()
        && exclude.is_empty()
        && tags.is_empty()
    {
        return Ok(None);
    }
    let mut url = format!(
        "{BASE}/browse-comics/data/?sort={sort}&status={status}&type={kind}{extra}&safe_mode=1&page={n}"
    );
    for (name, terms) in [
        ("include_genres", include.join(",")),
        ("exclude_genres", exclude.join(",")),
        ("tags", tags),
    ] {
        if !terms.is_empty() {
            url.push_str(&format!("&{name}={}", encode(&terms)));
        }
    }
    url.push_str(&format!("&q={}", encode(q)));
    Ok(Some(url))
}

pub(super) fn details(doc: &Node, book: &mut BookDetails) -> Reply<()> {
    let header = first(doc, ".novel-header")?;
    if let Some(name) = text(&header, "h1, .novel-title")? {
        book.title = name;
    }
    book.author = text(doc, ".author a@title")?
        .or(book.author.take())
        .filter(|v| !v.eq_ignore_ascii_case("updating"));
    book.description = book.description.take().and_then(|s| {
        let body = s.strip_prefix("Summary is").unwrap_or(&s).trim();
        (!body.is_empty()).then(|| body.to_owned())
    });
    if node(doc, "div.header-stats strong.completed")?.is_some() {
        book.status = Some("Completed".into());
    } else if node(doc, "div.header-stats strong.ongoing")?.is_some() {
        book.status = Some("Ongoing".into());
    }
    Ok(())
}
