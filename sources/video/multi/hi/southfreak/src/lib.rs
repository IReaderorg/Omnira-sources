// SPDX-License-Identifier: GPL-3.0-or-later
use film_controls::{Feed, Portal};
use omnira_regional_video::{
    Guest,
    web::{Field, Hosted},
};

struct SouthFreak;
impl Portal for SouthFreak {
    const ID: &'static str = "org.omnira.hi.southfreak";
    const KEY: &'static str = "southfreak";
    const NAME: &'static str = "SouthFreak";
    const BASE: &'static str = "https://southfreak.app";
    const INFO: &'static str = "फ़िल्म और श्रृंखला के अलग-अलग एपिसोड के लिए उपलब्ध सर्वर चुनें।";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "Latest"),
        ("hindi-dubbed", "Hindi Dubbed"),
        ("tv-movie", "Web & TV Series"),
        ("bengali", "Bengali"),
        ("bollywood", "Bollywood"),
        ("hollywood", "Hollywood"),
        ("dual-audio", "Dual Audio"),
        ("tamil-movie", "Tamil"),
        ("telugu-movie", "Telugu"),
        ("malayalam-movie", "Malayalam"),
        ("kannda-movie", "Kannada"),
    ];
    const CARDS: &'static str = "div.thumb figure";
    const FIELDS: &'static [Field] = &[
        ("figcaption a[href]", "href"),
        ("figcaption a[href]", ""),
        ("img[src]", "src"),
    ];
    const DETAILS: &'static [Field] = &[
        ("h1.page-title .material-text", ""),
        ("main.page-body p", ""),
        ("main.page-body .poster img, main.page-body img[src]", "src"),
    ];
    const HEADINGS: Option<&'static str> = Some(concat!(
        "main.page-body h2,main.page-body h3,main.page-body h4,",
        "main.page-body h5,main.page-body h6",
    ));
    const ANCHORS: &'static str = "main.page-body a[href]";
    const DIRECTORY: Option<(&'static str, &'static str)> = Some(("view/", "a[href^='https://']"));
    const PLAYERS: &'static [&'static str] = &["HubCloud"];
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Feed<SouthFreak>>, 3>);
