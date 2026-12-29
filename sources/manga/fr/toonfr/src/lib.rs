//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/toonfr (ToonFr.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.fr.toonfr",
        name: "Toon FR",
        language: "fr",
        origin: "https://toonfr.com",
        base: "https://toonfr.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            directory: "webtoon",
            title: ".post-content h3",
            status: "",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
