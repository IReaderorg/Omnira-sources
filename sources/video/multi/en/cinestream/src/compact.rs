//! CineStream's discovery response sometimes includes every episode and
//! credit for all 50 results. These two fields never supply a catalog card.
//! Avoid walking thousands of ignored objects through the WASM deserializer.
//! Only elide fully recognized flat records. Let serde handle all other JSON.
use std::borrow::Cow;

pub(super) fn catalog_json(input: &str) -> Cow<'_, str> {
    if input.len() < 96 * 1024 {
        return Cow::Borrowed(input);
    }
    let mut start = 0;
    let mut scan = 0;
    let mut out = String::new();
    while let Some(next) = input[scan..].find('[') {
        let pos = scan + next;
        scan = pos + 1;
        let Some(key) = input[..pos].trim_end().strip_suffix(':') else {
            continue;
        };
        let key = key.trim_end();
        if !key.ends_with("\"videos\"") && !key.ends_with("\"links\"") {
            continue;
        }
        let Some(end) = flat_records(&input.as_bytes()[scan..]) else {
            continue;
        };
        out.push_str(&input[start..scan]);
        start = scan + end - 1;
        scan = start + 1;
    }
    if start == 0 {
        return Cow::Borrowed(input);
    }
    out.push_str(&input[start..]);
    Cow::Owned(out)
}

#[inline(always)]
fn ws(s: &[u8]) -> &[u8] {
    let mut n = 0;
    while matches!(s.get(n), Some(b' ' | b'\n' | b'\r' | b'\t')) {
        n += 1
    }
    &s[n..]
}

#[inline(always)]
fn quoted(s: &[u8]) -> Option<&[u8]> {
    let mut rest = s.strip_prefix(b"\"")?;
    // Test eight ordinary UTF-8 bytes at a time. Fall back to individual
    // bytes near a quote, escape or JSON control character.
    const ONES: u64 = u64::from_le_bytes([1; 8]);
    const HIGH: u64 = u64::from_le_bytes([0x80; 8]);
    while let Some((word, tail)) = rest.split_first_chunk::<8>() {
        let v = u64::from_le_bytes(*word);
        let quote = v ^ (ONES * 34);
        let escape = v ^ (ONES * 92);
        if ((quote.wrapping_sub(ONES) & !quote)
            | (escape.wrapping_sub(ONES) & !escape)
            | (v.wrapping_sub(ONES * 32) & !v))
            & HIGH
            != 0
        {
            break;
        }
        rest = tail;
    }
    for (i, b) in rest.iter().enumerate() {
        match b {
            b'"' => return Some(&rest[i + 1..]),
            0..=31 | b'\\' => return None,
            _ => {}
        }
    }
    None
}

#[inline(always)]
fn value(s: &[u8]) -> Option<&[u8]> {
    match s.first()? {
        b'"' => quoted(s),
        b'0' => Some(&s[1..]),
        b'1'..=b'9' => {
            let mut i = 1;
            while s.get(i).is_some_and(u8::is_ascii_digit) {
                i += 1
            }
            Some(&s[i..])
        }
        b'n' => s.strip_prefix(b"null"),
        b't' => s.strip_prefix(b"true"),
        b'f' => s.strip_prefix(b"false"),
        _ => None,
    }
}

fn flat_records(input: &[u8]) -> Option<usize> {
    let mut tail = ws(input);
    while tail.starts_with(b"{") {
        tail = ws(&tail[1..]);
        loop {
            tail = ws(ws(quoted(tail)?).strip_prefix(b":")?);
            tail = ws(value(tail)?);
            if !tail.starts_with(b",") {
                break;
            }
            tail = ws(&tail[1..]);
        }
        tail = ws(tail.strip_prefix(b"}")?);
        if tail.starts_with(b"]") {
            return Some(input.len() - tail.len() + 1);
        }
        tail = ws(tail.strip_prefix(b",")?);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    #[test]
    fn retained_fields_and_strings_are_never_mistaken_for_boundaries() {
        let unusual = r#" [ ] "videos":[{"id":1}] "#;
        let mut original = json!({"metas":[{"id":"tt999", "name":unusual,"aliases":["one", "two"],
            "videos":[{"number":2,"title":"After ] the rain","overview":"مطر".repeat(58_000)}],
            "links":[{"title":"\\escaped"}]}],"hasMore":true});
        let text = original.to_string();
        let small = catalog_json(&text);
        assert!(small.len() < 256);
        original["metas"][0]["videos"] = json!([]);
        assert_eq!(serde_json::from_str::<Value>(&small).unwrap(), original);
    }

    #[test]
    fn malformed_or_unrecognized_records_must_still_reach_the_json_parser() {
        for bad in [
            r#"{ "bad":"value", }]"#,
            r#"{"x":04}]"#,
            r#"{"id":1},]"#,
            r#"{"b":[{"id":"ok"}]}]"#,
            r#"{"code":"\u0000"}]"#,
            r#"{"episode":1.5}]"#,
        ] {
            assert_eq!(flat_records(bad.as_bytes()), None);
        }
        for len in 0..65 {
            for bad in ["\\", "\"", "\n", "\0"] {
                let body = format!("\"{}{bad}rest\"", "a".repeat(len));
                assert_eq!(quoted(body.as_bytes()).is_some(), bad == "\"");
            }
        }
    }
}
