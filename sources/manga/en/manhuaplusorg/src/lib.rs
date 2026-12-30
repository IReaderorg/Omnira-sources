//! Rust adaptation of src/en/manhuaplusorg and lib-multisrc/liliana. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.manhuaplusorg",
    name: "ManhuaPlus (Unoriginal)",
    lang: "en",
    origins: &["https://manhuaplus.org"],
    nsfw: false,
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
