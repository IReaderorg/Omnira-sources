//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/mangamtl (MangaMtl.kt) and lib-multisrc/manhuarm.
use mihon_madara::{Guest, Profile, Site};
use mihon_manhuarm::Manhuarm;

struct Provider;

impl Profile for Provider {
    type Family = Manhuarm;
    const SITE: Site = Site {
        id: "org.omnira.en.mangamtl",
        name: "Manga MTL",
        language: "en",
        origin: "https://mtlmanga.org",
        base: "https://mtlmanga.org",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Manhuarm {
            mtl: true,
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
