//! Rust adaptation of src/id/hwago and lib-multisrc/hwalumi. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.id.hwago",
    name: "Hwago",
    lang: "id",
    origins: &["https://01.hwago.com"],
    nsfw: true,
    latest: true,
    direction: "vertical",
    kind: "manga",
    description: "Illustrated series and chapters from 01.hwago.com.",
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
