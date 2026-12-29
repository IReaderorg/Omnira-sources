//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/uk/mangarama (Dto.kt, Filters.kt, Mangarama.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.uk.mangarama",
        name: "Mangarama",
        language: "uk",
        origin: "https://mangarama.com.ua",
        base: "https://mangarama.com.ua",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            status: "",
            route: "mangarama",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
