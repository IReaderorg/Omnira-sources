//! Rust adaptation of src/en/erisscans and lib-multisrc/keyoapp. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.erisscans",
    name: "Eris Scans",
    lang: "en",
    origins: &["https://erisscans.com", "https://cdn.keyoapp.com"],
    nsfw: true,
    latest: true,
    direction: "vertical",
    kind: "manga",
    description: "Public illustrated series and unlocked chapters on erisscans.com.",
};

#[derive(Default)]
struct Provider;

impl mihon_keyoapp::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const LAYOUT: mihon_keyoapp::Layout = mihon_keyoapp::Layout::Classic;
}

type Extension = Guest<mihon_keyoapp::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
