//! Rust adaptation of src/pt/verdinha and lib-multisrc/greenshit. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.pt.verdinha",
    name: "Verdinha",
    lang: "pt",
    origins: &[
        "https://verdinha.wtf",
        "https://api.verdinha.wtf",
        "https://cdn.verdinha.wtf",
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
