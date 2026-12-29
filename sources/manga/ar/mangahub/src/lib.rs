//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/mangahub (MangaHub.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::{ChapterMode, Madara};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.ar.mangahub",
        name: "MangaHub",
        language: "ar",
        origin: "https://mangaxhentai.com",
        base: "https://mangaxhentai.com",
        nsfw: true,
        latest: false,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            route: "mangahub",
            mode: ChapterMode::MangaAjax,
            rows: ".page-item-detail",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
