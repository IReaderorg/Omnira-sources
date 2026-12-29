//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/hentaixdickgirl (HentaiXDickgirl.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::Madara;

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.hentaixdickgirl",
        name: "HentaiXDickgirl",
        language: "en",
        origin: "https://hentaixdickgirl.com",
        base: "https://hentaixdickgirl.com",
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
