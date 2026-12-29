//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/mangadistrict (MangaDistrict.kt) and lib-multisrc/madara.
use mihon_madara::Madara;
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.mangadistrict",
        name: "Manga District",
        language: "en",
        origin: "https://mangadistrict.com",
        base: "https://mangadistrict.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            directory: "series",
            genre: "publication-genre",
            next: ".wp-pagenavi .current + a",
            chapter_date: ".chapter-release-date .timediff",
            pages: "div.page-break img:not(noscript img):not(#image-99999)",
            route: "mangadistrict",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
