//! Rust adaptation of src/id/komikzoid and lib-multisrc/colorlibanime. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.id.komikzoid",
    name: "Komikzoid",
    lang: "id",
    origins: &["https://01.komikzoid.id"],
    nsfw: false,
    latest: true,
    direction: "rtl",
    kind: "manga",
    description: "Illustrated series and chapters from 01.komikzoid.id.",
};

#[derive(Default)]
struct Provider;

impl mihon_html::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const LAYOUT: mihon_html::Layout = mihon_html::Layout::Color;
}

type Extension = Guest<mihon_html::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
