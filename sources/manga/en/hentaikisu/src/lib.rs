//! See NOTICE.
use mihon_encoded::{Config, Gallery};
use mihon_illustrated::{Guest, Site};
#[derive(Default)]
struct Provider;
impl Config for Provider {
    const FORCE: bool = false;
    fn site() -> &'static Site {
        &Site {
            id: "org.omnira.en.hentaikisu",
            name: "HentaiKisu",
            lang: "en",
            kind: "manga",
            origins: &["https://hentaikisu.com"],
            latest: false,
            direction: "rtl",
            nsfw: true,
            description: "HentaiKisu gallery index and reader.",
        }
    }
}
type Extension = Guest<Gallery<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
