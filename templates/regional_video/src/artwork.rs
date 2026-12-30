// SPDX-License-Identifier: Apache-2.0
//! Public image paths only. A suggestion never authorizes an image fetch.

pub(crate) fn public_path(raw: &str) -> Option<&str> {
    if raw.len() > 2048
        || raw.contains(['#', '\\'])
        || raw.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return None;
    }
    match raw.split_once('?') {
        None => Some(raw),
        Some((path, stamp)) if stamp.len() == 10 && stamp.bytes().all(|b| b.is_ascii_digit()) => {
            Some(path)
        }
        Some(_) => None,
    }
}

/// Kitsu's two poster layouts carry the anime ID in different path segments.
/// Each catalog supplies its own exact list of reviewed image origins.
pub fn kitsu_poster<'a>(raw: &'a str, id: &str, origins: &[&str]) -> Option<&'a str> {
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let url = public_path(raw)?;
    let path = origins
        .iter()
        .find_map(|origin| url.strip_prefix(*origin)?.strip_prefix("/anime/"))?;
    let (stem, suffix) = path.rsplit_once('.')?;
    if !matches!(suffix, "jpg" | "jpeg" | "webp" | "png") {
        return None;
    }
    let mut fields = stem.split('/');
    let parts = (fields.next()?, fields.next()?, fields.next()?);
    if fields.next().is_some() {
        return None;
    }
    let sizes = ["original", "large", "medium", "small", "tiny"];
    let valid = match parts {
        ("poster_images", owner, size) => owner == id && sizes.contains(&size),
        (owner, "poster_image", name) if owner == id => {
            let hash = match name.split_once('-') {
                None => name,
                Some((size, fingerprint)) if sizes.contains(&size) => fingerprint,
                Some(_) => return None,
            };
            hash.len() == 32 && hash.bytes().all(|b| b.is_ascii_hexdigit())
        }
        _ => false,
    };
    valid.then_some(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kitsu_sized_originals_and_fingerprinted_art_stay_on_the_selected_work() {
        let hosts = ["https://images.example"];
        let image = "https://images.example/anime/42/poster_image/large-00112233445566778899aabbccddeeff.webp";
        assert_eq!(
            kitsu_poster(&format!("{image}?1700000000"), "42", &hosts),
            Some(image)
        );
        let legacy = "https://images.example/anime/poster_images/42/small.jpg";
        assert_eq!(kitsu_poster(legacy, "42", &hosts), Some(legacy));
        assert_eq!(kitsu_poster(legacy, "43", &hosts), None);
        for invalid in [
            image.replace("example/", "example.fake/"),
            image.replace("42/", "420/"),
            image.replace("large-", "unreviewed-"),
            image.replace("aabb", "%2e%2e"),
            format!("{legacy}?token=private"),
            format!("{image}?1700000000&key=private"),
            format!("{legacy}#fragment"),
        ] {
            assert!(kitsu_poster(&invalid, "42", &hosts).is_none());
        }
    }
}
