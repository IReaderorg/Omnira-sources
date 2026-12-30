//! Rust adaptation of src/tr/nairatoon and lib-multisrc/kairatoon. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.tr.nairatoon",
    name: "Nairatoon",
    lang: "tr",
    origins: &["https://nairatoon.com"],
    nsfw: true,
    latest: true,
    direction: "vertical",
    kind: "manga",
    description: "Herkese açık çizgi romanlar ve ücretsiz bölümler.",
};

#[derive(Default)]
struct Provider;

impl mihon_kairatoon::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
}

type Extension = Guest<mihon_kairatoon::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
