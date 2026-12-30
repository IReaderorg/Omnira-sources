//! Rust adaptation of src/id/bacakomik and lib-multisrc/komikindo. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.id.bacakomik",
    name: "BacaKomik",
    lang: "id",
    origins: &["https://bacakomik.cx"],
    nsfw: false,
    latest: true,
    direction: "rtl",
    kind: "manga",
    description: "Illustrated series and chapters from bacakomik.cx.",
};

#[derive(Default)]
struct Provider;

impl mihon_html::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const LAYOUT: mihon_html::Layout = mihon_html::Layout::Komik;
}

type Extension = Guest<mihon_html::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
