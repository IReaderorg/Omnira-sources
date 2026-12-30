//! Rust adaptation of src/all/nhentaicom and lib-multisrc/hentaihand. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.nhentaicom",
    name: "nHentai.com (unoriginal)",
    lang: "multi",
    origins: &["https://nhentai.com"],
    nsfw: true,
    latest: true,
    direction: "rtl",
    kind: "manga",
    description: "Mature catalog with registration-specific language filters and anonymous public chapters.",
};

#[derive(Default)]
struct Provider;

impl mihon_hentaihand::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const LANGS: &'static [(&'static str, &'static [u32])] = &[
        ("all", &[]),
        ("zh", &[1]),
        ("en", &[2]),
        ("ja", &[3]),
        ("other", &[4]),
        ("ar", &[5]),
        ("jv", &[6]),
        ("bg", &[7]),
        ("cs", &[8]),
        ("uk", &[9]),
        ("sk", &[10]),
        ("eo", &[11]),
        ("mn", &[12]),
        ("la", &[13]),
        ("ceb", &[14]),
        ("tl", &[15]),
        ("tr", &[17]),
        ("sr", &[18]),
        ("el", &[19]),
    ];
}

type Extension = Guest<mihon_hentaihand::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
