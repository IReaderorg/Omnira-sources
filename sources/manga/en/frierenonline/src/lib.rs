//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/frierenonline (FrierenOnline.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::Madara;

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.frierenonline",
        name: "Frieren Online",
        language: "en",
        origin: "https://www.frieren.online",
        base: "https://www.frieren.online",
        nsfw: false,
        latest: false,
    };

    fn reader() -> Self::Family {
        Madara {
            title: ".about h1",
            status: "",
            author: "",
            artist: "",
            summary: ".synopsis",
            cover: ".cover_managa img",
            genres: ".tags a[rel=tag]",
            chapters: "li.m-chapter",
            chapter_link: "a:has(.chapter-content)",
            route: "frierenonline",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
