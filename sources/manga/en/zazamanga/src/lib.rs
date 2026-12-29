//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/zazamanga (Filters.kt, Zazamanga.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::Madara;

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.zazamanga",
        name: "Zazamanga",
        language: "en",
        origin: "https://www.zazamanga.com",
        base: "https://www.zazamanga.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            next: "ul.pagination > li:last-child:not(.disabled) > a[href]",
            status: "",
            genres: "div.post-content div.tags a",
            chapters: "div.wp-manga-chapter",
            route: "zazamanga",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
