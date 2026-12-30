//! Rust adaptation of src/all/hentaicosplay and lib-multisrc/hentaicosplayxxx. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.hentaicosplay",
    name: "Hentai Cosplay",
    lang: "multi",
    origins: &["https://hentai-cosplay-xxx.com"],
    nsfw: true,
    latest: true,
    direction: "ltr",
    kind: "manga",
    description: "Mature gallery index, ranked tags and public gallery pages.",
};

#[derive(Default)]
struct Provider;

impl mihon_hentaicosplayxxx::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
}

type Extension = Guest<mihon_hentaicosplayxxx::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
