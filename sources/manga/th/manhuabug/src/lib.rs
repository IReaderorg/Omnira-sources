//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/th/manhuabug (ManhuaBug.kt) and lib-multisrc/madara.
use mihon_madara::Madara;
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.th.manhuabug",
        name: "ManhuaBug",
        language: "th",
        origin: "https://www.manhuabug.com",
        base: "https://www.manhuabug.com",
        nsfw: false,
        latest: false,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            route: "manhuabug",
            pages: ".reading-content img",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
