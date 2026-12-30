//! XAsiat Albums. See NOTICE.
use mihon_blocks::{Albums, Config};
use mihon_illustrated::{Guest, Site};
#[derive(Default)]
struct Provider;
impl Config for Provider {
    const PHOTO: bool = true;
    fn site() -> &'static Site {
        &Site {
            id: "org.omnira.multi.xasiatalbums",
            name: "XAsiat Albums",
            lang: "multi",
            kind: "manga",
            direction: "ltr",
            nsfw: true,
            latest: true,
            origins: &["https://www.xasiat.com"],
            description: "Album categories, tag search and ordered photobooks.",
        }
    }
}
type Extension = Guest<Albums<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
