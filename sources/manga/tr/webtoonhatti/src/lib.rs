//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/tr/webtoonhatti (WebtoonHatti.kt) and lib-multisrc/madara.
use mihon_madara::Madara;
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.tr.webtoonhatti",
        name: "Webtoon Hatti",
        language: "tr",
        origin: "https://webtoonhatti.club",
        base: "https://webtoonhatti.club",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            directory: "webtoon",
            pages: "div.page-break:not([style*='display:']):not([style*='visibility:']) img",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
