//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/richtoscan (RichtoScan.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::Madara;

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.es.richtoscan",
        name: "RichtoScan",
        language: "es",
        origin: "https://r1.richtoon.top",
        base: "https://r1.richtoon.top",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            chapters: "li.wp-manga-chapter:not(.premium-block)",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
