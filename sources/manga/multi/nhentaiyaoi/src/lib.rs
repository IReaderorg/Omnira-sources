//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/all/nhentaiyaoi (Filters.kt, NhentaiYaoi.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::{ChapterMode, Madara};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.multi.nhentaiyaoi",
        name: "nHentai Yaoi",
        language: "multi",
        origin: "https://nhentaiyaoi.com",
        base: "https://nhentaiyaoi.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            mode: ChapterMode::MangaAjax,
            author: "div.artist-content > a",
            route: "nhentaiyaoi",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
