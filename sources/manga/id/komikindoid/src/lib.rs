//! Rust adaptation of src/id/komikindoid and lib-multisrc/komikindo. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.id.komikindoid",
    name: "KomikIndoID",
    lang: "id",
    origins: &["https://komikindo.sh"],
    nsfw: true,
    latest: true,
    direction: "rtl",
    kind: "manga",
    description: "Illustrated series and chapters from komikindo.sh.",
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
