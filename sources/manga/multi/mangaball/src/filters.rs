use super::*;
pub const LANG: Select<'static> = Select {
    id: "locale",
    label: "Chapter language",
    options: &[
        ("English", "en"),
        ("العربية", "ar"),
        ("Български", "bg"),
        ("বাংলা", "bn"),
        ("Català", "ca"),
        ("Čeština", "cs"),
        ("Dansk", "da"),
        ("Deutsch", "de"),
        ("Ελληνικά", "el"),
        ("Español", "es"),
        ("فارسی", "fa"),
        ("Suomi", "fi"),
        ("Français", "fr"),
        ("עברית", "he"),
        ("हिन्दी", "hi"),
        ("Magyar", "hu"),
        ("Bahasa Indonesia", "id"),
        ("Italiano", "it"),
        ("Íslenska", "is"),
        ("日本語", "ja"),
        ("한국어", "ko"),
        ("ಕನ್ನಡ", "kn"),
        ("മലയാളം", "ml"),
        ("Bahasa Melayu", "ms"),
        ("नेपाली", "ne"),
        ("Nederlands", "nl"),
        ("Norsk", "no"),
        ("Polski", "pl"),
        ("Português", "pt-BR"),
        ("Română", "ro"),
        ("Русский", "ru"),
        ("Slovenčina", "sk"),
        ("Slovenščina", "sl"),
        ("Shqip", "sq"),
        ("Српски", "sr"),
        ("Svenska", "sv"),
        ("தமிழ்", "ta"),
        ("ไทย", "th"),
        ("Türkçe", "tr"),
        ("Українська", "uk"),
        ("Tiếng Việt", "vi"),
        ("中文", "zh"),
    ],
};
pub fn aliases(lang: &str) -> &str {
    match lang {
        "ca" => "ca,ca-ad,ca-es,ca-fr,ca-it,ca-pt",
        "es" => "es,es-ar,es-mx,es-es,es-la,es-419",
        "it" => "it,it-it",
        "is" => "ib,ib-is,is",
        "ja" => "ja,jp",
        "ko" => "ko,kr",
        "kn" => "kn,kn-in,kn-my,kn-sg,kn-tw",
        "ml" => "ml,ml-in,ml-my,ml-sg,ml-tw",
        "nl" => "nl,nl-be",
        "pt-BR" => "pt-br,pt-pt",
        "sr" => "sr,sr-cyrl",
        "th" => "th,th-hk,th-kh,th-la,th-my,th-sg",
        "zh" => "zh,zh-cn,zh-hk,zh-mo,zh-sg,zh-tw,cn",
        _ => lang,
    }
}
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort by",
    options: &[
        ("Relevance", ""),
        ("Latest Updated", "lastupdate"),
        ("Most Viewed", "views"),
        ("Top Rated", "rating"),
        ("Recently Added", "created_at"),
        ("Title", "name"),
    ],
};
const TAGS: Select<'static> = Select {
    id: "tag_mode",
    label: "Tag mode",
    options: &[("AND", "AND"), ("OR", "OR")],
};
const FILTERS: [Select<'static>; 4] = [
    Select {
        id: "type",
        label: "Type",
        options: &[
            ("All", ""),
            ("Manga", "manga"),
            ("Manhwa", "manhwa"),
            ("Manhua", "manhua"),
            ("Comics", "comics"),
        ],
    },
    Select {
        id: "originalLanguage",
        label: "Original language",
        options: &[
            ("All", ""),
            ("Japanese", "ja"),
            ("Korean", "ko"),
            ("Chinese", "cn"),
            ("English", "en"),
            ("Filipino", "tl"),
            ("French", "fr"),
            ("German", "de"),
            ("Indonesian", "id"),
            ("Italian", "it"),
            ("Malay", "ms"),
            ("Polish", "pl"),
            ("Portuguese (BR)", "pt-br"),
            ("Russian", "ru"),
            ("Spanish", "es"),
            ("Swedish", "sv"),
            ("Thai", "th"),
            ("Vietnamese", "vi"),
        ],
    },
    Select {
        id: "publicationDemographic",
        label: "Magazine demographic",
        options: &[
            ("All", ""),
            ("Shounen", "shounen"),
            ("Shoujo", "shoujo"),
            ("Seinen", "seinen"),
            ("Josei", "josei"),
        ],
    },
    Select {
        id: "status",
        label: "Publication status",
        options: &[
            ("All", ""),
            ("Ongoing", "ongoing"),
            ("Completed", "completed"),
            ("Hiatus", "hiatus"),
            ("Cancelled", "cancelled"),
        ],
    },
];
pub fn filters() -> Vec<FilterDef> {
    let mut out = vec![
        LANG.definition(),
        SORT.definition(),
        FilterDef::Toggle {
            id: "ascending".into(),
            label: "Ascending".into(),
            default: false,
        },
        FilterDef::Toggle {
            id: "translated".into(),
            label: "Only titles with chapters in this language".into(),
            default: true,
        },
    ];
    out.extend(FILTERS.iter().map(|f| f.definition()));
    out.push(TAGS.definition());
    for (id, label) in [
        ("included_tags", "Include tag IDs"),
        ("excluded_tags", "Exclude tag IDs"),
    ] {
        out.push(FilterDef::Text {
            id: id.into(),
            label: label.into(),
        });
    }
    out
}
pub fn query(
    lang: &str,
    listing: &str,
    page: u32,
    q: &str,
    fields: &[FilterValue],
) -> ResultOf<String> {
    let f = if listing == "search" { fields } else { &[] };
    let field = |k: &str| {
        f.iter()
            .find(|v| v.id == k)
            .map(|v| v.value.trim())
            .unwrap_or("")
    };
    let sort = match listing {
        "popular" => "views",
        "latest" => "lastupdate",
        _ => SORT
            .selected(f)?
            .filter(|s| !s.is_empty())
            .unwrap_or(if q.is_empty() { "lastupdate" } else { "" }),
    };
    let mut url = format!("title/search-advanced?page={page}&limit=24");
    if !sort.is_empty() {
        let order = if field("ascending") == "true" {
            "asc"
        } else {
            "desc"
        };
        url.push_str(&format!("&sort_by={sort}&sort_order={order}"));
    }
    url.push_str(&format!(
        "&tag_mode={}&adult_mode=no_18",
        TAGS.selected(f)?.unwrap_or("AND")
    ));
    if !q.is_empty() {
        url.push_str(&format!("&keyword={}", enc(q)));
    }
    if field("translated") != "false" {
        url.push_str(&format!("&chapterLanguage={}", enc(aliases(lang))));
    }
    for filter in &FILTERS {
        if let Some(v) = filter.selected(f)?.filter(|v| !v.is_empty()) {
            url.push_str(&format!("&{}={v}", filter.id));
        }
    }
    for k in ["included_tags", "excluded_tags"] {
        if field(k).is_empty() {
            continue;
        }
        let ids = field(k).split(',').map(str::trim).collect::<Vec<_>>();
        if ids.len() > 64
            || !ids
                .iter()
                .all(|s| s.len() == 24 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err(INVALID.into());
        }
        url.push_str(&format!("&{k}={}", enc(&ids.join(","))));
    }
    Ok(url)
}
