//! Rule34Comic. See NOTICE.
use mihon_blocks::{Albums, Config};
use mihon_illustrated::{Guest, Site};
#[derive(Default)]
struct Provider;
impl Config for Provider {
    const PHOTO: bool = false;
    fn site() -> &'static Site {
        &Site {
            id: "org.omnira.en.rule34comic",
            name: "Rule34Comic",
            lang: "en",
            kind: "manga",
            direction: "ltr",
            nsfw: true,
            latest: true,
            origins: &["https://rule34comic.party"],
            description: "Rule34Comic album listings, metadata and reader pages.",
        }
    }
}
type Extension = Guest<Albums<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
