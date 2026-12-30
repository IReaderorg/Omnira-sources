//! Erofus EroMuse overrides. See NOTICE.
use mihon_illustrated::{Guest, Site};
#[derive(Default)]
struct Provider;
impl mihon_eromuse::Config for Provider {
    const ROOT: &'static str = "comics";
    const TILE: &'static str = "a.a-click";
    const THUMB: &'static str = "/thumb/";
    const IMAGE: &'static str = "/medium/";
    const PICTURE: &'static str = "/pic/";
    const GROUPS: &'static [&'static str] = &["various-authors", "hentai-and-manga-english"];
    fn site() -> &'static Site {
        &Site {
            id: "org.omnira.en.erofus",
            name: "Erofus",
            lang: "en",
            kind: "manga",
            direction: "ltr",
            nsfw: true,
            latest: true,
            origins: &["https://www.erofus.com"],
            description: "Erofus authors, albums and nested public chapters.",
        }
    }
}
type Extension = Guest<mihon_eromuse::Muse<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
