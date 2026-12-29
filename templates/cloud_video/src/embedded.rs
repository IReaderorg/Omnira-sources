// SPDX-License-Identifier: GPL-3.0-or-later
//! Bounded reads of public HTML, JSON and literal player configuration.
//! A provider supplies the selector and schema. These helpers never execute
//! script, fetch links, rewrite media, or grant access to another origin.

use omnira_source_sdk::{
    capabilities::Failure,
    host::{html::Node, utilities},
};
use serde_json::Value;

mod literal;
pub use literal::{assignment, literal};

const MAX_DOCUMENT: usize = 2 * 1024 * 1024;
const MAX_CONFIG: usize = 256 * 1024;
const MAX_RESULTS: usize = 512;
const MAX_DEPTH: usize = 32;
const MAX_VALUES: usize = 8192;

fn invalid<T>(_: T) -> Failure {
    Failure::InvalidResponse
}

fn bounded(input: &str, limit: usize) -> Result<(), Failure> {
    if input.is_empty() || input.len() > limit || input.contains('\0') {
        return Err(Failure::InvalidResponse);
    }
    Ok(())
}

/// Host-projected fields in document order. Empty selector means the row,
/// empty attribute means text. Absent columns stay absent.
pub fn rows(
    html: &str,
    selector: &str,
    fields: &[(&str, &str)],
    limit: u32,
) -> Result<Vec<Vec<Option<String>>>, Failure> {
    bounded(html, MAX_DOCUMENT)?;
    bounded(selector, 512)?;
    if !(1..=MAX_RESULTS as u32).contains(&limit)
        || !(1..=16).contains(&fields.len())
        || fields.iter().any(|(child, attr)| {
            child.len() > 512 || attr.len() > 128 || child.contains('\0') || attr.contains('\0')
        })
    {
        return Err(Failure::InvalidResponse);
    }
    let rows = utilities::html_rows(html, selector, fields, limit).map_err(invalid)?;
    if rows.len() > limit as usize || rows.iter().any(|row| row.len() != fields.len()) {
        return Err(Failure::InvalidResponse);
    }
    let mut bytes = 0usize;
    for value in rows.iter().flatten().flatten() {
        bytes = bytes.saturating_add(value.len());
        if bytes > MAX_DOCUMENT || value.len() > MAX_CONFIG {
            return Err(Failure::InvalidResponse);
        }
    }
    Ok(rows)
}

/// Use the host's existing JSON path evaluator. Reject oversized results
/// instead of returning a truncated list of choices.
pub fn fields(body: &str, path: &str, limit: usize) -> Result<Vec<Value>, Failure> {
    bounded(body, MAX_DOCUMENT)?;
    bounded(path, 512)?;
    if !(1..=MAX_RESULTS).contains(&limit) {
        return Err(Failure::InvalidResponse);
    }
    let result = utilities::json_path(body, path).map_err(invalid)?;
    if result.len() > limit {
        return Err(Failure::InvalidResponse);
    }
    let mut budget = Budget::default();
    for value in &result {
        budget.visit(value, 0)?;
    }
    Ok(result)
}

/// Strict structured data. A large valid JSON response can still be rejected
/// by the depth, value-count or string budgets.
pub fn json(body: &str) -> Result<Value, Failure> {
    bounded(body, MAX_DOCUMENT)?;
    let value = serde_json::from_str(body).map_err(invalid)?;
    Budget::default().visit(&value, 0)?;
    Ok(value)
}

#[derive(Default)]
struct Budget {
    count: usize,
    bytes: usize,
}

impl Budget {
    fn string(&mut self, s: &str) -> Result<(), Failure> {
        self.bytes = self.bytes.saturating_add(s.len());
        if self.bytes > MAX_DOCUMENT || s.len() > MAX_CONFIG || s.contains('\0') {
            return Err(Failure::InvalidResponse);
        }
        Ok(())
    }

    fn visit(&mut self, value: &Value, depth: usize) -> Result<(), Failure> {
        self.count += 1;
        if depth > MAX_DEPTH || self.count > MAX_VALUES {
            return Err(Failure::InvalidResponse);
        }
        match value {
            Value::Array(items) => {
                for item in items {
                    self.visit(item, depth + 1)?;
                }
            }
            Value::Object(map) => {
                for (key, item) in map {
                    self.string(key)?;
                    self.visit(item, depth + 1)?;
                }
            }
            Value::String(s) => self.string(s)?,
            _ => {}
        }
        Ok(())
    }
}

/// Select exactly one inline script. A document with two matching players
/// requires a more specific provider selector. Never follow an external src.
pub fn script(html: &str, selector: &str) -> Result<String, Failure> {
    bounded(html, MAX_DOCUMENT)?;
    bounded(selector, 512)?;
    let doc = Node::parse(html).map_err(invalid)?;
    let nodes = doc.select(selector).map_err(invalid)?;
    let [script] = nodes.as_slice() else {
        return Err(Failure::InvalidResponse);
    };
    if script.attr("src").is_some() {
        return Err(Failure::Permission);
    }
    let markup = script.outer_html();
    let rest = markup
        .strip_prefix("<script")
        .ok_or(Failure::InvalidResponse)?;
    if !rest.starts_with('>') && !rest.starts_with(char::is_whitespace) {
        return Err(Failure::InvalidResponse);
    }
    // Attribute values can contain '>'. Ignore delimiters within quotes.
    let mut quote = None;
    for (offset, ch) in rest.char_indices() {
        if let Some(end) = quote {
            if ch == end {
                quote = None;
            }
        } else if matches!(ch, '\'' | '"') {
            quote = Some(ch);
        } else if ch == '>' {
            let body = rest[offset + 1..]
                .strip_suffix("</script>")
                .ok_or(Failure::InvalidResponse)?;
            bounded(body, MAX_CONFIG)?;
            return Ok(body.to_owned());
        }
    }
    Err(Failure::InvalidResponse)
}
