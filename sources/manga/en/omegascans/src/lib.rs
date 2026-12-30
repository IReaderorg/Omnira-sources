// SPDX-License-Identifier: Apache-2.0
// Keiyoushi src/en/omegascans and lib-multisrc/heancms. See NOTICE.
use mihon_illustrated::Site;

static SITE: Site = Site {
    id: "org.omnira.en.omegascans",
    name: "Omega Scans",
    lang: "en",
    origins: &["https://omegascans.org", "https://api.omegascans.org"],
    nsfw: true,
    latest: true,
    direction: "vertical",
    kind: "manhwa",
    description: "Public comic catalog and free chapters from Omega Scans.",
};
const LATEST_ORDER: &str = "desc";

#[path = "../../../../../templates/mihon_english/heancms.rs"]
mod heancms;
