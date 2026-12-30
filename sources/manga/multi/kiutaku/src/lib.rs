//! Rust adaptation of src/all/kiutaku. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.kiutaku",
    name: "Kiutaku",
    lang: "multi",
    origins: &["https://kiutaku.com"],
    nsfw: true,
    latest: true,
    direction: "ltr",
    kind: "manga",
    description: "Mature article galleries with individual pagination links.",
};

#[derive(Default)]
struct Provider;

impl mihon_article::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const EXPLICIT_LINKS: bool = true;
}

type Extension = Guest<mihon_article::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
