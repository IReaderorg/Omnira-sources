// SPDX-License-Identifier: Apache-2.0
//! Public MediaFire file slots. The page route must round-trip exactly.
//! Keys contain an opaque item ID and, only when required by the source,
//! its bounded public filename slug. Never forward a URL or query string.
use omnira_source_sdk::capabilities::Failure;

pub const BASE: &str = "https://www.mediafire.com";
pub const SERVICE: &str = "org.omnira.en.mediafirepublic";
pub const LABEL: &str = "MediaFire";

pub fn permitted_name(name: &str) -> bool {
    let Some((stem, ext)) = name.rsplit_once('.') else {
        return false;
    };
    if !matches!(ext, "mp4" | "webm")
        || stem.is_empty()
        || name.len() > 114
        || stem.starts_with('.')
        || stem.ends_with('.')
        || stem.contains("..")
        || !stem
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
    {
        return false;
    }
    !stem
        .to_ascii_lowercase()
        .split(['-', '_', '.'])
        .any(|part| {
            matches!(
                part,
                "trailer"
                    | "preview"
                    | "sample"
                    | "premium"
                    | "drm"
                    | "adult"
                    | "xxx"
                    | "nsfw"
                    | "unrated"
                    | "uncensored"
            )
        })
}

fn id(raw: &str) -> Option<&str> {
    ((6..=32).contains(&raw.len()) && raw.bytes().all(|b| b.is_ascii_alphanumeric())).then_some(raw)
}

pub fn asset(href: &str) -> Option<String> {
    let path = href.strip_prefix(BASE)?.strip_prefix("/file/")?;
    let fields: Vec<_> = path.split('/').take(4).collect();
    match fields.as_slice() {
        [key] => Some(format!("mf1.{}", id(key)?)),
        [key, ""] => Some(format!("mf1s.{}", id(key)?)),
        [key, name, "file"] if permitted_name(name) => Some(format!("mf1f.{}.{name}", id(key)?)),
        _ => None,
    }
}

pub struct PublicFile<'a> {
    pub page: String,
    pub id: &'a str,
    pub name: Option<&'a str>,
}

pub fn selected(key: &str) -> Result<PublicFile<'_>, Failure> {
    let (kind, value) = key.split_once('.').ok_or(Failure::Permission)?;
    let (id, name, page) = match kind {
        "mf1" => (value, None, format!("{BASE}/file/{value}")),
        "mf1s" => (value, None, format!("{BASE}/file/{value}/")),
        "mf1f" => {
            let (id, name) = value.split_once('.').ok_or(Failure::Permission)?;
            (id, Some(name), format!("{BASE}/file/{id}/{name}/file"))
        }
        _ => return Err(Failure::Permission),
    };
    if asset(&page).as_deref() != Some(key) {
        return Err(Failure::Permission);
    }
    Ok(PublicFile { page, id, name })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_public_page_and_no_other_origin_or_premium_form() {
        for tail in [
            "file/River09",
            "file/River09/",
            "file/River09/quiet.720p.mp4/file",
        ] {
            let url = format!("{BASE}/{tail}");
            let key = asset(&url).expect("public file link yields an opaque asset");
            assert!(!key.contains(['/', '?', ':']));
            assert_eq!(
                selected(&key).expect("restore exact public file page").page,
                url
            );
        }
        for path in [
            "file_premium/River09",
            "file/River09?dl=1",
            "file/River09/a.mp4/file/extra",
            "file/River09/../file",
            "file/River09/adult.mp4/file",
            "file/River09/trailer.mp4/file",
            "file/River09/video%2emp4/file",
        ] {
            assert!(asset(&format!("{BASE}/{path}")).is_none());
        }
        assert!(asset("https://www.mediafire.com.invalid/file/River09").is_none());
        assert!(selected("mf1.River09.hidden").is_err());
        assert!(selected("mf1f.River09.a.mp4/file").is_err());
    }
}
