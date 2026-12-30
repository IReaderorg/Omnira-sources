//! Rust adaptation of src/ja/raw1001 and lib-multisrc/liliana. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.ja.raw1001",
    name: "Raw1001",
    lang: "ja",
    origins: &["https://raw1001.net"],
    nsfw: true,
    latest: true,
    direction: "rtl",
    kind: "manga",
    description: "Weekly rankings, recent series, site label filters and public chapter images.",
};

#[derive(Default)]
struct Provider;

impl mihon_liliana::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const KOMA: bool = false;
}

type Extension = Guest<mihon_liliana::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
