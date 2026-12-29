//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/th/cat300 (Cat300.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::Madara;

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.th.cat300",
        name: "Cat300",
        language: "th",
        origin: "https://cat-300.com",
        base: "https://cat-300.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara::default()
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
