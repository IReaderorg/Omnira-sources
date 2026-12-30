//! Rust adaptation of src/all/cinblue. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.cinblue",
    name: "Cin.blue",
    lang: "multi",
    origins: &["https://cin.blue", "https://same.yui.pw"],
    nsfw: true,
    latest: true,
    direction: "rtl",
    kind: "manga",
    description: "Mature single-volume editions with language and tag search.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
