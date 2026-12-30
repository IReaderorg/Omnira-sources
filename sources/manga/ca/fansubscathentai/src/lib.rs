//! Rust adaptation of src/ca/fansubscathentai and lib-multisrc/fansubscat. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.ca.fansubscathentai",
    name: "Hentai.cat",
    lang: "ca",
    origins: &["https://manga.hentai.cat", "https://api.hentai.cat"],
    nsfw: true,
    latest: true,
    direction: "rtl",
    kind: "manga",
    description: "Manga en català de manga.hentai.cat.",
};

#[derive(Default)]
struct Provider;

impl mihon_fansubscat::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
}

type Extension = Guest<mihon_fansubscat::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
