//! Rust adaptation of src/en/coffeemangaunoriginal and lib-multisrc/imperiomanhwa. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.coffeemangaunoriginal",
    name: "Coffee Manga (Unoriginal)",
    lang: "en",
    origins: &["https://coffeemanga.net"],
    nsfw: true,
    latest: true,
    direction: "vertical",
    kind: "manga",
    description: "Public illustrated series with complete inline chapters from coffeemanga.net.",
};

#[derive(Default)]
struct Provider;

impl mihon_imperiomanhwa::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
}

type Extension = Guest<mihon_imperiomanhwa::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
