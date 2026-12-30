//! Rust adaptation of src/en/bakkin and lib-multisrc/bakkin. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.bakkin",
    name: "Bakkin",
    lang: "en",
    origins: &["https://bakkin.moe"],
    nsfw: false,
    latest: false,
    direction: "rtl",
    kind: "manga",
    description: "Bakkin Reader X series, volumes and chapters.",
};

#[derive(Default)]
struct Provider;

impl mihon_bakkin::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
}

type Extension = Guest<mihon_bakkin::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
