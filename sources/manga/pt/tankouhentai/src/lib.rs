//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/tankouhentai (TankouHentai.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    const VERSION: u32 = 5;
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.pt.tankouhentai",
        name: "Tankou Hentai",
        language: "pt-BR",
        origin: "https://tankouhentai.com",
        base: "https://tankouhentai.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            mode: ChapterMode::MangaAjax,
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
