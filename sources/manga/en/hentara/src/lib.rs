//! Episode reader. See NOTICE.
use mihon_illustrated::{Guest, Site};
static SITE: Site = Site {
    id: "org.omnira.en.hentara",
    name: "Hentara",
    lang: "en",
    kind: "manga",
    direction: "vertical",
    nsfw: true,
    latest: true,
    origins: &["https://hentara.com"],
    description: "Mature series and numbered episodes.",
};
#[derive(Default)]
struct Provider;
impl mihon_editions::Config for Provider {
    const FEED: mihon_editions::Feed = mihon_editions::Feed::Episode;
    fn site() -> &'static Site {
        &SITE
    }
}
type Extension = Guest<mihon_editions::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
