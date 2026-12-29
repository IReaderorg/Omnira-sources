//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/kensscan (Filters.kt, Kensscan.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::Madara;

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.kensscan",
        name: "Kensscan",
        language: "en",
        origin: "https://kensscan.com",
        base: "https://kensscan.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            rows: "div.manga-item, .c-tabs-item__content",
            link: "h3.manga-title a, .post-title a",
            next: "a.next.page-numbers",
            title: "h1.title",
            summary: "div.manga-meta-item.description",
            route: "kensscan",
            chapters: "li.wp-manga-chapter:not(.kvp-row--locked)",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
