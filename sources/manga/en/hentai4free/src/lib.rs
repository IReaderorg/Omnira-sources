//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/hentai4free (Hentai4Free.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::Madara;

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.hentai4free",
        name: "Hentai4Free",
        language: "en",
        origin: "https://hentai4free.net",
        base: "https://hentai4free.net",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            directory: "hentai",
            rows: ".page-item-detail",
            chapters: "section.h4f-oneshot-preview",
            chapter_link: ".h4f-preview-reader-btn",
            chapter_title: ".h4f-preview-title small",
            route: "hentai4free",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
