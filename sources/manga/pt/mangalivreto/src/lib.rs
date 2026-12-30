//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/mangalivreto (MangaLivreTo.kt) and lib-multisrc/madara.
use mihon_madara::Madara;
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    const VERSION: u32 = 5;
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.pt.mangalivreto",
        name: "Manga Livre.to",
        language: "pt-BR",
        origin: "https://mangalivre.to",
        base: "https://mangalivre.to",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            chapters: ".listing-chapters-wrap .chapter-box",
            chapter_date: ".chapter-date",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
