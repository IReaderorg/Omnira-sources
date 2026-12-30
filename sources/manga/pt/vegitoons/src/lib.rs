//! Rust adaptation of src/pt/vegitoons and lib-multisrc/greenshit. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.pt.vegitoons",
    name: "Vegitoons",
    lang: "pt",
    origins: &[
        "https://vegitoons.black",
        "https://api.vegitoons.black",
        "https://cdn.vegitoons.black",
    ],
    nsfw: true,
    latest: true,
    direction: "ltr",
    kind: "manga",
    description: "Ranking, atualizações, busca e capítulos de acesso público.",
};

#[derive(Default)]
struct Provider;

impl mihon_greenshit::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const SCAN: u64 = 1;
    const GENRE: u64 = 1;
}

type Extension = Guest<mihon_greenshit::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
