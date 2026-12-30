// SPDX-License-Identifier: Apache-2.0
// Keiyoushi src/en/luascans and lib-multisrc/heancms. See NOTICE.
use mihon_illustrated::Site;

static SITE: Site = Site {
    id: "org.omnira.en.luascans",
    name: "Lua Scans",
    lang: "en",
    origins: &["https://luacomic.org", "https://api.luacomic.org"],
    nsfw: false,
    latest: true,
    direction: "vertical",
    kind: "manhwa",
    description: "Public comic catalog and free chapters from Lua Scans.",
};
const LATEST_ORDER: &str = "asc";

#[path = "../../../../../templates/mihon_english/heancms.rs"]
mod heancms;
