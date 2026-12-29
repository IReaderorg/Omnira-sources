// SPDX-License-Identifier: Apache-2.0
//! Exact, anonymous item references for the three separately installed
//! sites. This module performs no network, identifier translation or search.
use omnira_regional_video::routing;

pub const MULTICLOUD: &[&str] = &[
    "https://multicloudlinks.com",
    "https://multicloudlinks.cc",
    "https://new3.multicloudlinks.com",
];

/// A literal selected public watch or view link. No alternate-domain
/// rewrite, referral link, encoded player destination or lookup query.
pub fn cloud_link(origin: &str, url: &str) -> Option<String> {
    if !MULTICLOUD.contains(&origin) {
        return None;
    }
    let path = url.strip_prefix(origin)?.strip_prefix('/')?;
    let (scope, id) = path.split_once('/')?;
    if !routing::public_id(id) || !(scope == "view" || scope == "watch" && origin == MULTICLOUD[0])
    {
        return None;
    }
    Some(format!("cloud1.{scope}.{id}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_new_authority_in_the_file_handle() {
        let url = "https://multicloudlinks.com/watch/River09";
        assert_eq!(
            cloud_link(MULTICLOUD[0], url).as_deref(),
            Some("cloud1.watch.River09")
        );
        for link in [
            "https://multicloudlinks.com/view/River09?go=1",
            "https://multicloudlinks.com.invalid/view/River09",
            "https://multicloudlinks.com/other/River09",
            "https://multicloudlinks.com/other/login",
            "https://multicloudlinks.com/watch/River09/extra",
            "https://multicloudlinks.cc/view/River09",
        ] {
            assert!(cloud_link(MULTICLOUD[0], link).is_none());
        }
    }
}
