//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/th/manhuathai (ManhuaThai.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::Madara;

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.th.manhuathai",
        name: "ManhuaThai",
        language: "th",
        origin: "https://www.manhuathai.com",
        base: "https://www.manhuathai.com",
        nsfw: false,
        latest: false,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            route: "manhuathai",
            pages: ".reading-content img",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
