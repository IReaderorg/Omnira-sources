//! Rust adaptation of src/en/kaizenscan and lib-multisrc/keyoapp. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.kaizenscan",
    name: "Kaizen Scan",
    lang: "en",
    origins: &["https://kaizenscan.com"],
    nsfw: true,
    latest: true,
    direction: "vertical",
    kind: "manga",
    description: "Public illustrated series and unlocked chapters on kaizenscan.com.",
};

#[derive(Default)]
struct Provider;

impl mihon_keyoapp::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const LAYOUT: mihon_keyoapp::Layout = mihon_keyoapp::Layout::V2;
}

type Extension = Guest<mihon_keyoapp::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
