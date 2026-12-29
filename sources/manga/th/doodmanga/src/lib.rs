//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/th/doodmanga (Doodmanga.kt, ScrambledImageInterceptor.kt) and lib-multisrc/madara.
use mihon_madara::Madara;
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.th.doodmanga",
        name: "Doodmanga",
        language: "th",
        origin: "https://www.doodmanga.com",
        base: "https://www.doodmanga.com",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            pages: "div.text-center > p > img, div.text-center > img",
            route: "doodmanga",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
