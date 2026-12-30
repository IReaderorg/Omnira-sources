//! 3Hentai language registration. See NOTICE.
use mihon_illustrated::{Guest, Site};
#[derive(Default)]
struct Provider;
impl mihon_single::Config for Provider {
    const DIRECTORY: bool = false;
    fn site() -> &'static Site {
        &Site {
            id: "org.omnira.multi.hentai3",
            name: "3Hentai",
            lang: "multi",
            kind: "manga",
            direction: "rtl",
            nsfw: true,
            latest: true,
            origins: &["https://3hentai.net"],
            description: "Public one-shot language listings, advanced tag search and galleries.",
        }
    }
}
type Extension = Guest<mihon_single::Single<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
