// SPDX-License-Identifier: Apache-2.0
//! AniList CDN paths can carry the work number ahead of a cache fingerprint.
//! Preserve the host-approved path rules when moving to the next size.
use omnira_regional_video::raghav;
use serde_json::Value;

const COVER: &str = "https://s4.anilist.co/file/anilistcdn/media/anime/cover/";

pub fn for_work(images: &Value, id: Option<u64>) -> Option<String> {
    ["extraLarge", "large", "medium"]
        .into_iter()
        .find_map(|size| {
            let url = raghav::poster(images, &[size], COVER)?;
            if let Some(id) = id {
                let stem = url.rsplit('/').next()?.split(['-', '.']).next()?;
                let owner = ["bx", "nx", "b", "n"]
                    .into_iter()
                    .find_map(|prefix| stem.strip_prefix(prefix))
                    .unwrap_or(stem);
                if !owner.is_empty()
                    && owner.bytes().all(|b| b.is_ascii_digit())
                    && owner.parse::<u64>().ok() != Some(id)
                {
                    return None;
                }
            }
            Some(url)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn accepted_sizes_still_require_the_original_cdn_and_public_path() {
        for filename in [
            "b12-red.jpg",
            "bx12-blue.jpg",
            "n12.png",
            "nx12.jpg",
            "12.webp",
        ] {
            let url = format!("{COVER}large/{filename}");
            let images = json!({"large":url});
            assert_eq!(for_work(&images, Some(12)), Some(url));
            assert!(for_work(&images, Some(123)).is_none());
        }
        let unsafe_images = json!({
            "extraLarge":format!("{COVER}large/bx12-private.jpg?token=private"),
            "large":"https://other.test/bx12.jpg",
            "medium":format!("{COVER}../bx12.jpg"),
        });
        assert!(for_work(&unsafe_images, Some(12)).is_none());
    }
}
