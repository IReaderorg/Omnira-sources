//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/mangaeclipse (MangaEclipse.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::Madara;

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.mangaeclipse",
        name: "Manga Eclipse",
        language: "en",
        origin: "https://mangaeclipse.com",
        base: "https://mangaeclipse.com",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara::default()
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
