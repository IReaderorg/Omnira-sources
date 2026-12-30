//! SexKomix2 directory registration. See NOTICE.
use mihon_illustrated::{Guest, Site};
#[derive(Default)]
struct Provider;
impl mihon_single::Config for Provider {
    const DIRECTORY: bool = true;
    fn site() -> &'static Site {
        &Site {
            id: "org.omnira.multi.sexkomix2",
            name: "SexKomix2",
            lang: "multi",
            kind: "manga",
            direction: "ltr",
            nsfw: true,
            latest: true,
            origins: &["https://sexkomix2.com"],
            description: "Public one-shot comics in English, Spanish, Portuguese, German and Russian.",
        }
    }
}
type Extension = Guest<mihon_single::Single<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
