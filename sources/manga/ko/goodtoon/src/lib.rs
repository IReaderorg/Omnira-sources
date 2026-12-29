//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ko/goodtoon (GoodToon.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.ko.goodtoon",
        name: "GoodToon",
        language: "ko",
        origin: "https://www.goodtoon018.com",
        base: "https://www.goodtoon018.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            mode: ChapterMode::MangaAjax,
            search_param: "q",
            title: "h1.summary-title, div.post-title h3, div.post-title h1, #manga-title > h1",
            status: "div.summary-meta-row .meta-value",
            author: "div.manga-summary-author .author-text",
            summary: "div.manga-summary-desc",
            cover: "div.manga-summary-cover img",
            route: "goodtoon",
            pages: "div.reading-content img.wp-manga-chapter-img",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
