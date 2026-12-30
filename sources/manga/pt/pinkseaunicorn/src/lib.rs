//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/pinkseaunicorn (PinkSeaUnicorn.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    const VERSION: u32 = 5;
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.pt.pinkseaunicorn",
        name: "Pink Sea Unicorn",
        language: "pt-BR",
        origin: "https://psunicorn.com",
        base: "https://psunicorn.com",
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
