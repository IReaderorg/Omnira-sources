// SPDX-License-Identifier: GPL-3.0-or-later
use film_controls::Portal;
use omnira_regional_video::web::Field;

const LINK: &str = "h2.entry-title a[href],.entry-title a[href],a[aria-label][href]";

pub struct NineK;
impl Portal for NineK {
    const ID: &'static str = crate::ID;
    const KEY: &'static str = crate::KEY;
    const NAME: &'static str = crate::NAME;
    const BASE: &'static str = crate::BASE;
    const INFO: &'static str = "फ़िल्म या एपिसोड चुनें। सार्वजनिक फ़ाइल वाले सर्वर के लिए अलग अनुमति ज़रूरी है।";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "Latest"),
        ("bollywood-movies", "Bollywood"),
        ("dual-audio", "Dual Audio"),
        ("hindi-dubbed-movies", "Hindi Dubbed"),
        ("hollywood-movies", "Hollywood"),
        ("south-indian-movies", "South Indian"),
        ("tamil-movies", "Tamil"),
        ("telugu-movies", "Telugu"),
        ("malayalam-movies", "Malayalam"),
        ("kannada-movies", "Kannada"),
        ("punjabi-movies", "Punjabi"),
        ("marathi-movies", "Marathi"),
        ("gujarati-movies", "Gujarati"),
        ("urdu-movies", "Urdu"),
        ("300mb-movies", "300MB Movies"),
        ("web-series", "Web Series"),
        ("tv-shows", "TV Shows"),
    ];
    const FULL_PAGE: Option<usize> = Some(10);
    const CARDS: &'static str =
        "article.loop-entry,article.kt-blocks-post-grid-item,article.type-post";
    const FIELDS: &'static [Field] = &[
        (LINK, "href"),
        (LINK, ""),
        ("img", "data-src"),
        (LINK, "aria-label"),
        ("img", "data-lazy-src"),
        ("img", "alt"),
        ("img", "src"),
    ];
    const DETAILS: &'static [Field] = &[
        ("h1.entry-title,h1.page-title", ""),
        (".entry-content p", ""),
        ("div.post-thumbnail img,.entry-content img", "src"),
        ("h1", ""),
        ("meta[property='og:image']", "content"),
    ];
    const TAGS: Option<&'static str> = Some(".entry-taxonomies a[rel=tag]");
    const ANCHORS: &'static str = ".entry-content a[href]";
    const PLAYERS: &'static [&'static str] = &["HubCloud", "GDFlix"];
}
