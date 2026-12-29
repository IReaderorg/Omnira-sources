//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/tr/tortugaceviri (TortugaCeviri.kt) and lib-multisrc/madara.
use mihon_madara::Madara;
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.tr.tortugaceviri",
        name: "Tortuga Ceviri",
        language: "tr",
        origin: "https://tortugaceviri.com",
        base: "https://tortugaceviri.com",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara::default()
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
