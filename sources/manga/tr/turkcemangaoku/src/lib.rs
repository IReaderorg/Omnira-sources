//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/tr/turkcemangaoku (TurkceMangaOku.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.tr.turkcemangaoku",
        name: "Türkçe Manga Oku",
        language: "tr",
        origin: "https://trmangaoku.com",
        base: "https://trmangaoku.com",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            status: "",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
