//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/inkapk (Inkapk.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    const VERSION: u32 = 5;
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.pt.inkapk",
        name: "Inkapk",
        language: "pt-BR",
        origin: "https://inka.noveltraduz.com",
        base: "https://inka.noveltraduz.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            directory: "obras",
            genre: "obras-genre",
            title: ".ink-det-title",
            status: "",
            author: "",
            artist: "",
            summary: ".ink-det-desc",
            cover: ".ink-det-cover img",
            genres: ".ink-det-genres .ink-genre-pill",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
