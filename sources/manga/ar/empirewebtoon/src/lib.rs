//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/empirewebtoon (EmpireWebtoon.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::Madara;

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.ar.empirewebtoon",
        name: "Empire Webtoon",
        language: "ar",
        origin: "https://webtoonempire-bl.com",
        base: "https://webtoonempire-bl.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            directory: "webtoon",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
