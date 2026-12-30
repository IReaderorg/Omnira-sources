// SPDX-License-Identifier: Apache-2.0
//! Read public Next.js page data as bounded JSON. No script execution,
//! reference expansion, browser requests or client-specific decoding.
use omnira_regional_video::web::Result;
use omnira_source_sdk::capabilities::Failure;
use serde_json::{Deserializer, Value};

const LIMIT: usize = 512 * 1024;

fn payload(html: &str) -> Result<String> {
    let mut out = String::new();
    for element in html.split("<script").skip(1).take(256) {
        let Some((attributes, code)) = element.split_once('>') else {
            continue;
        };
        if attributes.contains("src=") {
            continue;
        }
        let Some((script, _)) = code.split_once("</script>") else {
            continue;
        };
        let mut rest = script.trim();
        while let Some(value) = rest.strip_prefix("self.__next_f.push([1,") {
            let mut iter = Deserializer::from_str(value).into_iter::<String>();
            let chunk = iter.next().and_then(|v| v.ok()).ok_or(Failure::InvalidResponse)?;
            rest = value[iter.byte_offset()..]
                .strip_prefix("])")
                .ok_or(Failure::InvalidResponse)?
                .trim_start_matches([';', ' ', '\n', '\r', '\t']);
            if out.len() + chunk.len() > LIMIT {
                return Err(Failure::InvalidResponse);
            }
            out.push_str(&chunk);
        }
    }
    Ok(out)
}

pub fn permitted(value: &Value) -> bool {
    [
        "protected", "isDrm", "isEncrypted", "drm", "requiresAuth", "requiresLogin",
        "locked", "premium", "isPremium", "isTrailer", "isPreview", "isAdult", "adult",
        "nsfw", "isExternal", "notWebReady", "embed", "direct",
    ]
    .iter()
    .all(|field| value[*field].is_null() || value[*field].as_bool() == Some(false))
        && [
            "headers", "requestHeaders", "proxyHeaders", "license", "licenseUrl",
            "widevine", "cookies", "cookie", "authorization", "referer", "referrer",
            "iframe", "externalUrl", "expiresAt", "expires_at", "token", "accessToken",
        ]
        .iter()
        .all(|field| value[*field].is_null())
}

fn visit(
    node: &Value,
    level: u8,
    marker: &[&str],
    read: &mut impl FnMut(&Value) -> Result<()>,
) -> Result<()> {
    if level == 0 {
        return Err(Failure::InvalidResponse);
    }
    match node {
        Value::Object(data) => {
            if !permitted(node) {
                return Ok(());
            }
            if marker.iter().any(|name| data.contains_key(*name)) {
                return read(node);
            }
            for child in data.values() {
                visit(child, level - 1, marker, read)?;
            }
        }
        Value::Array(values) => {
            for child in values {
                visit(child, level - 1, marker, read)?;
            }
        }
        _ => {}
    }
    Ok(())
}

pub fn records(
    html: &str,
    marker: &[&str],
    mut read: impl FnMut(&Value) -> Result<()>,
) -> Result<()> {
    for line in payload(html)?.lines() {
        let Some((id, data)) = line.split_once(':') else {
            continue;
        };
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_hexdigit())
            || !data.starts_with(['[', '{'])
            || !marker.iter().any(|m| data.contains(m))
        {
            continue;
        }
        let row: Value = serde_json::from_str(data).map_err(|_| Failure::InvalidResponse)?;
        visit(&row, 32, marker, &mut read)?;
    }
    Ok(())
}
