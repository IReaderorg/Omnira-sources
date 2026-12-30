//! Rust adaptation of src/ja/mangakoma and lib-multisrc/liliana. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.ja.mangakoma",
    name: "Manga Koma",
    lang: "ja",
    origins: &["https://mangakoma01.top"],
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
    const KOMA: bool = true;
}

type Extension = Guest<mihon_liliana::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
