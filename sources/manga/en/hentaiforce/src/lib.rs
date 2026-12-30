//! See NOTICE.
use mihon_encoded::{Config, Gallery};
use mihon_illustrated::{Guest, Site};
#[derive(Default)]
struct Provider;
impl Config for Provider {
    const FORCE: bool = true;
    fn site() -> &'static Site {
        &Site {
            id: "org.omnira.en.hentaiforce",
            name: "HentaiForce",
            lang: "en",
            kind: "manga",
            origins: &["https://hentaiforce.net"],
            latest: true,
            direction: "rtl",
            nsfw: true,
            description: "HentaiForce gallery lists and numbered pages.",
        }
    }
}
type Extension = Guest<Gallery<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
