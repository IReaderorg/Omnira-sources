//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/id/otascans (OtaScans.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    const VERSION: u32 = 5;
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.id.otascans",
        name: "Ota Scans",
        language: "id",
        origin: "https://yurilab.top",
        base: "https://yurilab.top",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjaxPaginated,
            directory: "series",
            genre: "series-genre",
            rows: "div.manga__item",
            title: "h1.post-title",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
