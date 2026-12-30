//! Rust adaptation of src/ko/ddtoon and lib-multisrc/ddtoon. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.ko.ddtoon",
    name: "뚜툰",
    lang: "ko",
    origins: &["https://ddtoon36.com"],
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
    const COMICTT: bool = false;
}

type Extension = Guest<mihon_ddtoon::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
