//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/monopolyscan (MonopolyScan.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::{ChapterMode, Madara};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.es.monopolyscan",
        name: "Monopoly Scan",
        language: "es",
        origin: "https://monopolymanhua.com",
        base: "https://monopolymanhua.com",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
