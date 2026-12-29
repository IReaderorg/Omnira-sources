use super::*;
pub const MIRROR: Select<'static> = Select {
    id: "mirror",
    label: "Mirror",
    options: &[("comick.live", "live"), ("comick.art", "art")],
};
const SORT: Select<'static> = Select {
    id: "order_by",
    label: "Order by",
    options: &[
        ("Latest", "created_at"),
        ("Popular", "user_follow_count"),
        ("Highest Rating", "rating"),
        ("Last Uploaded", "uploaded"),
    ],
};
const TIME: Select<'static> = Select {
    id: "time",
    label: "Created within",
    options: &[
        ("Any", ""),
        ("3 days", "3"),
        ("7 days", "7"),
        ("30 days", "30"),
        ("3 months", "90"),
        ("6 months", "180"),
        ("1 year", "365"),
        ("2 years", "730"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("All", ""),
        ("Ongoing", "1"),
        ("Completed", "2"),
        ("Cancelled", "3"),
        ("Hiatus", "4"),
    ],
};
const RATING: Select<'static> = Select {
    id: "content_rating",
    label: "Content rating",
    options: &[
        ("All", ""),
        ("Safe", "safe"),
        ("Suggestive", "suggestive"),
        ("Erotica", "erotica"),
    ],
};
const LANGS: &str = "en pt-br es-419 ru vi fr pl id tr it es uk ar zh-hk hu zh de ko th ca bg fa ro cs mn pt he hi tl ms fi eu kk sr my ja el nl bn uz eo ka lt da ta sv be gl cv hr la ur ne no sq ga jv te sl et az sk af lv";
const GROUPS: [(&str, &str, &str); 9] = [
    ("Shounen", "demographic", "1"),
    ("Josei", "demographic", "2"),
    ("Seinen", "demographic", "3"),
    ("Shoujo", "demographic", "4"),
    ("No demographic", "demographic", "0"),
    ("Manga", "country", "jp"),
    ("Manhwa", "country", "kr"),
    ("Manhua", "country", "cn"),
    ("Others", "country", "others"),
];
pub fn filters() -> Vec<FilterDef> {
    let mut list = vec![
        MIRROR.definition(),
        SORT.definition(),
        TIME.definition(),
        STATUS.definition(),
        RATING.definition(),
        FilterDef::Toggle {
            id: "asc".into(),
            label: "Ascending".into(),
            default: false,
        },
    ];
    for (id, label) in [
        ("langs", "Chapter language codes, comma separated or all"),
        ("genres", "Genres, prefix exclusions with -"),
        ("tags", "Tags, prefix exclusions with -"),
        ("minimum", "Minimum chapters"),
        ("from", "From year"),
        ("to", "To year"),
    ] {
        list.push(FilterDef::Text {
            id: id.into(),
            label: label.into(),
        });
    }
    for (label, k, v) in GROUPS {
        list.push(FilterDef::Toggle {
            id: format!("{k}_{v}"),
            label: label.into(),
            default: false,
        });
    }
    list
}
pub fn languages(s: &str) -> ResultOf<String> {
    if s.is_empty() {
        return Ok("en".into());
    }
    if s == "all" {
        return Ok(s.into());
    }
    let mut out = vec![];
    for code in s.split(',').map(str::trim) {
        if !LANGS.split_whitespace().any(|s| s == code) {
            return Err(INVALID.into());
        }
        if !out.contains(&code) {
            out.push(code);
        }
    }
    if out.len() > 16 {
        return Err(LIMIT.into());
    }
    out.sort();
    Ok(out.join(","))
}
pub fn value<'a>(fields: &'a [FilterValue], id: &str) -> &'a str {
    fields
        .iter()
        .find(|v| v.id == id)
        .map(|v| v.value.trim())
        .unwrap_or("")
}
fn search(q: &str, f: &[FilterValue]) -> ResultOf<String> {
    let sort = SORT.selected(f)?.unwrap_or("created_at");
    let direction = if value(f, "asc") == "true" {
        "asc"
    } else {
        "desc"
    };
    let mut p = format!("search?order_by={sort}&order_direction={direction}");
    for (k, exclude) in [("genres", "excludes"), ("tags", "excluded_tags")] {
        for entry in value(f, k)
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let (name, s) = entry
                .strip_prefix('-')
                .map(|v| (exclude, v))
                .unwrap_or((k, entry));
            let id = s
                .to_lowercase()
                .split([' ', '/'])
                .filter(|w| !w.is_empty())
                .collect::<Vec<_>>()
                .join("-");
            p.push_str(&format!("&{name}={}", enc(&id)));
        }
    }
    for (_, k, v) in GROUPS {
        if value(f, &format!("{k}_{v}")) == "true" {
            p.push_str(&format!("&{k}={v}"));
        }
    }
    for filter in [TIME, STATUS, RATING] {
        if let Some(v) = filter.selected(f)?.filter(|v| !v.is_empty()) {
            p.push_str(&format!("&{}={v}", filter.id));
        }
    }
    for k in ["minimum", "from", "to"] {
        let raw = value(f, k);
        if !raw.is_empty() {
            p.push_str(&format!(
                "&{k}={}",
                raw.parse::<u32>().map_err(|_| INVALID)?
            ));
        }
    }
    p.push_str("&showAll=false&exclude_mylist=false");
    if !q.is_empty() {
        if q.chars().count() < 3 {
            return Err(INVALID.into());
        }
        p.push_str(&format!("&q={}", enc(q)));
    }
    p.push_str("&type=comic");
    if p.len() > 4096 {
        return Err(LIMIT.into());
    }
    Ok(p)
}
pub fn list(
    site: &Site,
    listing: &str,
    q: &str,
    p: u32,
    f: &[FilterValue],
) -> ResultOf<(Value, bool)> {
    if p == 0 || p > 10 {
        return Err(LIMIT.into());
    }
    if listing == "popular" {
        let (days, kind) = match p {
            1 => (7, "follow"),
            2 => (30, "follow"),
            3 => (90, "follow"),
            4 => (7, "most_follow_new"),
            _ => return Err(INVALID.into()),
        };
        return Ok((
            api(site, &format!("comics/top?day={days}&type={kind}"))?,
            p < 4,
        ));
    }
    let mut cursor = String::new();
    for n in 1..=p {
        let mut path = if listing == "latest" {
            format!("chapters/latest?order=new&page={n}")
        } else {
            search(q, f)?
        };
        if n > 1 {
            path.push_str(&format!("&cursor={}", enc(&cursor)));
        }
        let data = api(site, &path)?;
        let next = data["next_cursor"].as_str().filter(|s| !s.is_empty());
        let more = next.is_some();
        if p == n {
            return Ok((data, more));
        }
        let next = next.ok_or(INVALID)?;
        if next.len() > 1024 || next == cursor {
            return Err(INVALID.into());
        }
        cursor = next.to_string();
    }
    Err(INVALID.into())
}
