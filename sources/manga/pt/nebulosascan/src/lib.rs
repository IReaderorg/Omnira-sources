//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/nebulosascan (NebulosaScan.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    const VERSION: u32 = 5;
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.pt.nebulosascan",
        name: "Nebulosa Scan",
        language: "pt-BR",
        origin: "https://nebulosascan.com",
        base: "https://nebulosascan.com",
        nsfw: true,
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
