//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/noindexscan (Filters.kt, HanamiHeaven.kt) and lib-multisrc/madara.
//! Upstream Mihon IDs (attribution only): 987786689720213769.
use mihon_madara::Madara;
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    const VERSION: u32 = 5;
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.pt.noindexscan",
        name: "Hanami Heaven",
        language: "pt-BR",
        origin: "https://hanamiheaven.org",
        base: "https://hanamiheaven.org",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            directory: "todas-as-obras",
            order_param: "ordem",
            search_param: "busca",
            link: ".mch-catalogue-card__title a",
            next: ".mch-catalogue__pages a.next",
            title: "#mch-work-title",
            status: ".mch-work__status",
            author: "",
            artist: "",
            summary: "#mch-work-synopsis",
            cover: ".mch-work__cover img",
            genres: "",
            tags: "",
            route: "noindexscan",
            rows: "li.mch-catalogue-card",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
