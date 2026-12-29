//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/allporncomic (AllPornComic.kt, Filters.kt) and lib-multisrc/madara.
use mihon_madara::Madara;
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.allporncomic",
        name: "AllPornComic",
        language: "en",
        origin: "https://allporncomic.com",
        base: "https://allporncomic.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            directory: "porncomic",
            rows: "div.page-item-detail, .mdr-sr-card",
            link: ".mdr-cg-title a, .mdr-sr-title a",
            title: ".mdr-ci-title",
            status: ".mdr-ci-pill[class*=status-]",
            artist: "",
            cover: ".mdr-ci-cover img",
            genres: "",
            chapter_title: ".mdr-ct-name",
            route: "allporncomic",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
