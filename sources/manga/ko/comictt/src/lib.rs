//! Rust adaptation of src/ko/comictt and lib-multisrc/ddtoon. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.ko.comictt",
    name: "코믹툰툰 (unoriginal)",
    lang: "ko",
    origins: &["https://comictt12.com"],
    nsfw: true,
    latest: true,
    direction: "ltr",
    kind: "manga",
    description: "공개 웹툰 목록, 검색 및 회차별 이미지.",
};

#[derive(Default)]
struct Provider;

impl mihon_ddtoon::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const COMICTT: bool = true;
}

type Extension = Guest<mihon_ddtoon::Family<Provider>, 4>;
omnira_source_sdk::export_extended_source!(Extension);
