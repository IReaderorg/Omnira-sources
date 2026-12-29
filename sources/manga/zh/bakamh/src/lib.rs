//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/zh/bakamh (Bakamh.kt, Filters.kt) and lib-multisrc/madara.
use mihon_madara::Madara;
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.zh.bakamh",
        name: "巴卡漫画",
        language: "zh",
        origin: "https://miwumh.com",
        base: "https://miwumh.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            directory: "manhwa",
            genre: "genre",
            rows: "article.mkjp-sr__item",
            link: ".mkjp-sr__title a",
            title: "h1.mkjp-mh__title",
            status: ".mkjp-mh__badge",
            author: ".mkjp-mh__by a",
            summary: ".mkjp-summary__text",
            cover: ".mkjp-mh__cover img",
            genres: ".mkjp-mh__genres a",
            chapters: "ul.version-chap > li",
            chapter_link: "a:not(:has(img))",
            chapter_date: "span.chapter-release-date i",
            route: "bakamh",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
