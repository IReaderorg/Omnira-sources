//! Rust adaptation of src/all/buondua. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.buondua",
    name: "Buon Dua",
    lang: "multi",
    origins: &["https://buondua.com"],
    nsfw: true,
    latest: true,
    direction: "ltr",
    kind: "manga",
    description: "Mature article galleries with tag search and one chapter per page.",
};

#[derive(Default)]
struct Provider;

impl mihon_article::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const EXPLICIT_LINKS: bool = false;
    const BUON_DUA: bool = true;
}

type Extension = Guest<mihon_article::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
