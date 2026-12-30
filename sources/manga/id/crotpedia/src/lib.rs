//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/id/crotpedia (CrotPedia.kt) and lib-multisrc/zmanga.
use mihon_madara::{Guest, Profile, Site};
use mihon_zmanga::ZManga;

struct Provider;

impl Profile for Provider {
    const VERSION: u32 = 5;
    type Family = ZManga;
    const SITE: Site = Site {
        id: "org.omnira.id.crotpedia",
        name: "CrotPedia",
        language: "id",
        origin: "https://crotpedia.net",
        base: "https://crotpedia.net",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        ZManga::default()
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
