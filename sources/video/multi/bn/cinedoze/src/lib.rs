// SPDX-License-Identifier: GPL-3.0-or-later
use film_controls::{Feed, Portal};
use omnira_regional_video::{
    Guest,
    web::{Field, Hosted, Result, Row, field, rows},
};

struct Registration;
impl Portal for Registration {
    const ID: &'static str = "org.omnira.bn.cinedoze";
    const KEY: &'static str = "cinedoze";
    const NAME: &'static str = "CineDoze";
    const LANG: &'static str = "bn";
    const BASE: &'static str = "https://cinedoze.me";
    const INFO: &'static str = "ছবি বা পর্ব বেছে নিন। ফাইল দেখার জন্য প্রতিটি সার্ভারের অনুমতি আলাদা।";
    const NSFW: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "Latest"),
        ("bangla-dubbed", "Bangla Dubbed"),
        ("bengali-movies", "Bengali Movies"),
        ("dual-multi-audio-movies", "Dual/Multi Audio"),
        ("tv-series-shows", "TV Series & Shows"),
        ("bollywood-movies", "Bollywood Movies"),
        ("hollywood-movies", "Hollywood Movies"),
        ("hindi-dubbed", "Hindi Dubbed"),
        ("tamil-movies", "Tamil Movies"),
        ("telugu-movies", "Telugu Movies"),
        ("korean-movies-drama", "Korean Movies & Drama"),
        ("web-series", "Web Series"),
        ("animation", "Animation"),
        ("horror", "Horror"),
    ];
    const ALLOW_SUBFOLDERS: bool = true;
    const HOME: &'static str = "movies/";
    const SECTION: &'static str = "genre";
    const NEXT: &'static str =
        "link[rel=next],.pagination a#nextpagination,.pagination a.arrow_pag";
    const CARDS: &'static str = "article.item";
    const SEARCH_CARDS: &'static str = ".result-item article";
    const FIELDS: &'static [Field] = &[
        (
            ".data h3 a,.poster a,.image a,.details .title a,a[href]",
            "href",
        ),
        (".data h3.title,.data h3 a,.details .title a,h3", ""),
        ("img", "data-src"),
        ("img", "alt"),
        ("img", "data-lazy-src"),
        ("a[href]", ""),
        ("img", "src"),
    ];
    const DETAILS: &'static [Field] = &[
        (".sheader .data h1,h1", ""),
        (".wp-content p", ""),
        ("meta[property='og:image']", "content"),
        ("h1", ""),
        (".sheader .poster img", "src"),
    ];
    const TAGS: Option<&'static str> = Some(".sgeneros a");
    const ANCHORS: &'static str = ".links_table tbody tr";
    const DIRECTORY: Option<(&'static str, &'static str)> =
        Some(("links/", "a#link[href],.boton a[href],a.btn[href]"));
    const PLAYERS: &'static [&'static str] = &["GDFlix", "MultiCloud"];

    fn controls(body: &str) -> Result<Vec<Row>> {
        const BUTTON: &str = concat!(
            "td a[href]:not([onclick]):not([hidden]):not([data-key]):not([data-drm])",
            ":not([data-cookie]):not([data-headers]):not([data-referer]):not([data-license])",
            ":not([download]):not([data-encrypted]):not([aria-disabled=true]):not([rel=sponsored])"
        );
        let entries = rows(
            body,
            Self::ANCHORS,
            &[
                (BUTTON, "href"),
                (BUTTON, ""),
                ("td:nth-child(2)", ""),
                ("td:nth-child(3)", ""),
                ("td:nth-child(4)", ""),
            ],
            512,
        )?;
        if !entries.is_empty() {
            return Ok(entries
                .into_iter()
                .filter_map(|row| {
                    let url = field(&row, 0)?;
                    let label = field(&row, 1)?;
                    if label.to_ascii_lowercase().contains("watch") {
                        return None;
                    }
                    let text = (1..=4)
                        .filter_map(|i| field(&row, i))
                        .collect::<Vec<_>>()
                        .join(" ");
                    Some(vec![Some(url.to_owned()), Some(text)])
                })
                .collect());
        }
        let mut fallback = Vec::new();
        for root in [".wp-content a[href*='/links/']", "#download a[href]"] {
            let selector = format!("{root}{}", film_controls::PASSIVE);
            fallback.extend(rows(body, &selector, &[("", "href"), ("", "")], 128)?);
        }
        Ok(fallback)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Feed<Registration>>, 3>);
