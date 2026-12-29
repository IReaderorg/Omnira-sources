// SPDX-License-Identifier: GPL-3.0-or-later
pub const FASTDL: &str = "https://dl.fastdlserver.site";

/// The public file button uses a fixed route and a padded opaque ID.
/// Store it in the handle alphabet without interpreting its contents.
pub fn fastdl_key(url: &str) -> Option<String> {
    let raw = url
        .strip_prefix(FASTDL)?
        .strip_prefix("/?id=")?
        .strip_suffix("&type=file")?;
    let id = raw.trim_end_matches('=');
    if raw.len() != 88
        || raw.len() - id.len() > 2
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/'))
    {
        return None;
    }
    Some(format!("fd1.{}", id.replace('+', "-").replace('/', "_")))
}
