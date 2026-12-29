//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/mabrute (MaBrute.kt) and lib-multisrc/madara.
use mihon_madara::Madara;
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.fr.mabrute",
        name: "Ma Brute",
        language: "fr",
        origin: "https://mabrute.com",
        base: "https://mabrute.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            rows: ".mo2-archive-card",
            search_rows: ".mo2-archive-card",
            link: ".mo2-release-title",
            status: ".mo2-hd-status",
            author: "",
            artist: "",
            cover: ".mo2-hd-cover img",
            genres: ".mo2-hd-genres a",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
