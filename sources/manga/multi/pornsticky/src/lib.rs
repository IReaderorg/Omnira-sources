//! Rust adaptation of src/all/pornsticky. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.pornsticky",
    name: "PornSticky",
    lang: "multi",
    origins: &["https://pornsticky.com"],
    nsfw: true,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "Mature single-gallery reader with ordered links.",
};

#[derive(Default)]
struct Provider;

impl mihon_gallery::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const SOURCE: mihon_gallery::Source = mihon_gallery::Source::Sticky;
}

type Extension = Guest<mihon_gallery::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
