//! Rust adaptation of src/id/lumoskomik and lib-multisrc/hwalumi. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.id.lumoskomik",
    name: "LumosKomik",
    lang: "id",
    origins: &["https://01.lumosgg.top"],
    nsfw: false,
    latest: true,
    direction: "vertical",
    kind: "manga",
    description: "Illustrated series and chapters from 01.lumosgg.top.",
};

#[derive(Default)]
struct Provider;

impl mihon_html::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const LAYOUT: mihon_html::Layout = mihon_html::Layout::Hwa;
}

type Extension = Guest<mihon_html::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
