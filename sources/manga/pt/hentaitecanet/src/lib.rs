//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/hentaitecanet (Filters.kt, HentaiTecaNet.kt) and lib-multisrc/madara.
use mihon_madara::Madara;
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    const VERSION: u32 = 5;
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.pt.hentaitecanet",
        name: "Hentai Teca.net",
        language: "pt-BR",
        origin: "https://hentaiteca.net",
        base: "https://hentaiteca.net",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            directory: "obra",
            status: "div.post-status .summary-content",
            route: "hentaitecanet",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
