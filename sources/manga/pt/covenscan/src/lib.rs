//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/covenscan (CovenScan.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    const VERSION: u32 = 5;
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.pt.covenscan",
        name: "Coven Scan",
        language: "pt-BR",
        origin: "https://covendasbruxonas.com",
        base: "https://covendasbruxonas.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            mode: ChapterMode::MangaAjax,
            author: "",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
