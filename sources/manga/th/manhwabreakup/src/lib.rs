//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/th/manhwabreakup (ManhwaBreakup.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::Madara;

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.th.manhwabreakup",
        name: "ManhwaBreakup",
        language: "th",
        origin: "https://www.manhwabreakup.com",
        base: "https://www.manhwabreakup.com",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            route: "manhwabreakup",
            pages: ".reading-content img",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
