//! Public module layout from Mangalix.kt:141–162 and JsLiteralParser.kt.
//! Translate only quoted strings and bare property names. The SDK checks each
//! complete record as JSON, including duplicate properties, depth and sizes.
//! No script evaluation, executable suffixes, references or interpolation.
use crate::{SITE, reader::*};
use omnira_source_sdk::templates::embedded;

pub fn catalog() -> ResultOf<Vec<Value>> {
    let doc = document(&format!("{SITE}/"))?;
    let scripts = doc.select("link[rel=modulepreload][href*='/assets/manga-data-']")?;
    let [node] = scripts.as_slice() else {
        return Err(BAD.into());
    };
    let raw = node.attr("href").ok_or(BAD)?;
    if raw.contains(['?', '#']) {
        return Err(DENIED.into());
    }
    let file = local_path(&raw)?;
    let hash = file
        .strip_prefix("assets/manga-data-")
        .and_then(|s| s.strip_suffix(".js"))
        .ok_or(DENIED)?;
    super::token(hash)?;
    let script = fetch(&format!("{SITE}/{file}"), false)?;
    parse(&script)
}

fn parse(script: &str) -> ResultOf<Vec<Value>> {
    let text = script.trim();
    let text = if text.starts_with('[') {
        text
    } else {
        let declaration = ["const ", "let ", "var "]
            .iter()
            .find_map(|s| text.strip_prefix(s))
            .ok_or(BAD)?;
        let (name, data) = declaration.split_once('=').ok_or(BAD)?;
        if name.trim().is_empty()
            || !name
                .trim()
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_$".contains(&c))
        {
            return Err(BAD.into());
        }
        data.trim_start()
    };
    let mut tail = text.strip_prefix('[').ok_or(BAD)?.trim_start();
    let mut rows = vec![];
    while !tail.starts_with(']') {
        if !tail.starts_with('{') || rows.len() >= 2048 {
            return Err(BAD.into());
        }
        let mut out = String::new();
        let mut chars = tail.char_indices().peekable();
        let mut depth = 0;
        let mut end = None;
        while let Some((at, c)) = chars.next() {
            match c {
                '"' | '\'' => {
                    out.push('"');
                    loop {
                        let (_, inner) = chars.next().ok_or(BAD)?;
                        if inner == c {
                            break;
                        }
                        match inner {
                            '\\' => {
                                let (_, escaped) = chars.next().ok_or(BAD)?;
                                if escaped != '\'' {
                                    out.push('\\');
                                }
                                out.push(escaped);
                            }
                            '"' => out.push_str("\\\""),
                            v => out.push(v),
                        }
                    }
                    out.push('"');
                }
                '{' | '[' => {
                    depth += 1;
                    if depth > 32 {
                        return Err(BAD.into());
                    }
                    out.push(c);
                }
                '}' | ']' => {
                    out.push(c);
                    depth -= 1;
                    if depth == 0 {
                        end = Some(at + 1);
                        break;
                    }
                }
                c if c.is_ascii_alphabetic() || matches!(c, '_' | '$') => {
                    let mut key = String::from(c);
                    while let Some((_, v)) =
                        chars.next_if(|(_, v)| v.is_ascii_alphanumeric() || matches!(v, '_' | '$'))
                    {
                        key.push(v);
                    }
                    while chars.next_if(|(_, v)| v.is_ascii_whitespace()).is_some() {}
                    if chars.peek().is_some_and(|(_, v)| *v == ':') {
                        out.push('"');
                        out.push_str(&key);
                        out.push('"');
                    } else {
                        out.push_str(&key);
                    }
                }
                c if c.is_ascii_whitespace() || c.is_ascii_digit() || ":,.-+".contains(c) => {
                    out.push(c)
                }
                _ => return Err(BAD.into()),
            }
        }
        rows.push(embedded::document(&out).map_err(|_| BAD)?);
        tail = tail[end.ok_or(BAD)?..].trim_start();
        if let Some(rest) = tail.strip_prefix(',') {
            tail = rest.trim_start();
        } else if !tail.starts_with(']') {
            return Err(BAD.into());
        }
    }
    let tail = tail[1..].trim().trim_start_matches(';').trim();
    if !tail.is_empty() {
        let names = tail
            .strip_prefix("export")
            .map(str::trim_start)
            .and_then(|s| s.strip_prefix('{'))
            .and_then(|s| s.trim_end_matches(';').strip_suffix('}'))
            .ok_or(BAD)?;
        if !names
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c.is_ascii_whitespace() || b"_$,".contains(&c))
        {
            return Err(BAD.into());
        }
    }
    if rows.is_empty() {
        return Err(BAD.into());
    }
    Ok(rows)
}
