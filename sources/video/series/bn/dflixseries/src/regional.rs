// SPDX-License-Identifier: GPL-3.0-or-later
use crate::ORIGINS;

/// Images may be root-relative, bare paths or refer to an approved origin.
/// Never apply image repairs to navigation or player links.
pub fn artwork(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let absolute = raw
        .strip_prefix("https://")
        .or_else(|| raw.strip_prefix("http://"))
        .or_else(|| raw.strip_prefix("//"));
    let (origin, path) = if let Some(url) = absolute {
        let (host, path) = url.split_once('/')?;
        let origin = ORIGINS
            .iter()
            .find(|o| o.strip_prefix("https://") == Some(host))?;
        (*origin, path)
    } else {
        (ORIGINS[0], raw.strip_prefix('/').unwrap_or(raw))
    };
    if path.is_empty()
        || path.len() > 2048
        || path.contains(['#', '?', '\\', ':', '%'])
        || path.contains(char::is_control)
        || path.contains(char::is_whitespace)
        || path.split('/').any(|s| matches!(s, "" | "." | ".."))
    {
        return None;
    }
    Some(format!("{origin}/{path}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artwork_never_changes_authority_or_accepts_private_arguments() {
        for bad in [
            "//other.example/art.jpg",
            "//user@other.example/a",
            "https://other.example/a",
            "data:image/png",
            "../image",
            "x/%2e%2e/y",
            "/x?key=value",
            "/x#y",
            "/a\\b",
            "///a",
        ] {
            assert_eq!(artwork(bad), None);
        }
        assert_eq!(
            artwork("posters/test.jpg"),
            Some(format!("{}/posters/test.jpg", ORIGINS[0]))
        );
    }
}
