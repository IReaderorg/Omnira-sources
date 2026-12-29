//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/tr/outcatsscans (OutcatsScans.kt) and lib-multisrc/madara.
use mihon_madara::Madara;
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.tr.outcatsscans",
        name: "Outcats Scans",
        language: "tr",
        origin: "https://outcatscans.net",
        base: "https://outcatscans.net",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
