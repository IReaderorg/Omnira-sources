//! Options from src/all/mangadraft/Filters.kt. See NOTICE.
use crate::reader::*;
use omnira_source_sdk::templates::catalog::Select;
type Options = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);
const FILTERS: &[Options] = &[
    (
        "order_all",
        "Sort",
        &[
            ("Likes", "likes"),
            ("Comments", "comments"),
            ("Views", "views"),
            ("Name", "name"),
        ],
    ),
    (
        "type",
        "Type",
        &[
            ("All", "all"),
            ("Manga-Comics", "bd.manga"),
            ("Webtoons", "webtoons"),
            ("Light Novels", "novels"),
            ("ArtBooks", "artbooks"),
        ],
    ),
    (
        "order",
        "Order",
        &[
            ("All", "all"),
            ("Popularity", "popular"),
            ("Trending", "trending"),
            ("Recently Released", "news"),
        ],
    ),
    (
        "section",
        "Section",
        &[
            ("All", ""),
            ("Neoville", "neoville"),
            ("Original", "original"),
            ("Indepolis", "indepolis"),
            ("Recently Released", "news"),
        ],
    ),
    (
        "genre",
        "Genre",
        &[
            ("All", ""),
            ("Action", "action"),
            ("Adventure", "Adventure"),
            ("BL", "boys-love-yaoi"),
            ("Drama", "drama"),
            ("Geek", "geek"),
            ("Yuri", "girls-love-yuri"),
            ("Historic", "historic"),
            ("Horror", "horror"),
            ("Humor", "humor"),
            ("Teens", "teens"),
            ("Thriller", "thriller"),
            ("Psychological", "psychological"),
            ("Romance", "romance"),
            ("Fantasy", "fantasy"),
            ("Sport", "sport"),
            ("Super-hero", "super-hero"),
            ("Slice-of-life", "slice-of-life"),
            ("Western", "western"),
        ],
    ),
    (
        "format",
        "Format",
        &[("All", ""), ("Series", "serie"), ("One-Shot", "oneshot")],
    ),
    (
        "language",
        "Language",
        &[
            ("All", ""),
            ("Deutsch", "de"),
            ("English", "en"),
            ("Spanish", "es"),
            ("French", "fr"),
            ("Italian", "it"),
            ("Polski", "pl"),
            ("Portuguese", "pt"),
            ("Suomen kieli", "fi"),
            ("Japanese", "jp"),
        ],
    ),
    (
        "status",
        "Status",
        &[
            ("All", ""),
            ("In Progress", "0"),
            ("Completed", "1"),
            ("On Break", "2"),
        ],
    ),
];

pub fn filters() -> Vec<FilterDef> {
    FILTERS
        .iter()
        .map(|(id, label, values)| FilterDef::Select {
            id: (*id).into(),
            label: (*label).into(),
            options: values.iter().map(|(name, _)| (*name).to_owned()).collect(),
        })
        .collect()
}

pub fn query(filters: &[FilterValue]) -> ResultOf<String> {
    let mut params = vec![];
    for name in [
        "type",
        "order",
        "section",
        "genre",
        "format",
        "language",
        "status",
        "order_all",
    ] {
        let &(id, label, options) = FILTERS.iter().find(|v| v.0 == name).ok_or(BAD)?;
        let value = Select { id, label, options }
            .selected(filters)
            .map_err(|_| UNSUPPORTED)?
            .unwrap_or(options[0].1);
        params.push(format!("{name}={value}"));
    }
    Ok(params.join("&"))
}
