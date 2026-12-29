//! Apache-2.0. Common input handling for the standalone Keiyoushi adapters.
//! HTTP, ABI limits, part membership and image review belong to mihon_regional.
use crate::{reader::*, SITE};
use omnira_source_sdk::{host::utilities, simple::encode_query_component as encode};
use std::collections::BTreeSet;

pub fn public(doc: Node) -> ResultOf<Node> {
    if doc.select_first("#challenge-form, #cf-challenge-running, .cf-turnstile")?.is_some() {
        return Err("source.verification".into());
    }
    if doc.select_first(".post-password-form, .login-required, .chapter-locked, .paywall, form.abbg18[data-encendido='0']")?.is_some() {
        return Err(DENIED.into());
    }
    Ok(doc)
}

pub fn page(url: &str) -> ResultOf<Node> { public(document(url)?) }

/// Public links are input only. Keep navigation on the granted site and
/// obtain series identifiers from the paths named by each source.
pub fn public_link<'a>(input: &'a str, aliases: &[&str]) -> ResultOf<&'a str> {
    let input = input.split('#').next().ok_or(DENIED)?;
    let (host, tail) = input.strip_prefix("https://").and_then(|v| v.split_once('/')).ok_or(DENIED)?;
    if SITE.strip_prefix("https://") != Some(host) && !aliases.contains(&host) { return Err(DENIED.into()); }
    let path = tail.split('?').next().ok_or(DENIED)?;
    local_path(&format!("{SITE}/{path}"))?;
    Ok(tail)
}

/// Decode a single public link component before encoding it into a new query.
pub fn link_text(input: &str) -> ResultOf<String> {
    if input.len() > 500 { return Err(LIMIT.into()); }
    let mut bytes = input.bytes();
    let mut decoded = Vec::new();
    while let Some(byte) = bytes.next() {
        let value = if byte == b'%' {
            let mut digit = || bytes.next().and_then(|b| (b as char).to_digit(16)).ok_or(BAD);
            (digit()? * 16 + digit()?) as u8
        } else { byte };
        decoded.push(value);
    }
    let text = String::from_utf8(decoded).map_err(|_| BAD)?;
    if text.trim().is_empty() || text.chars().any(char::is_control) || text.contains(['/', '\\', '"']) {
        return Err(DENIED.into());
    }
    Ok(text)
}

pub fn query_arg<'a>(path: &'a str, name: &str) -> Option<&'a str> {
    let mut args = path.split_once('?')?.1.split('&').filter_map(|p| p.split_once('='))
        .filter(|(key, _)| *key == name);
    let (_, value) = args.next()?;
    if args.next().is_some() { return None; }
    clean(value).ok()
}

// Keiyoushi BanchanScan.toSlug and LanorTrad.slugify use Latin letters,
// digit runs, stripped accents and a single dash between words.
pub fn fold_latin(text: &str) -> String {
    text.to_lowercase().chars().filter(|c| !matches!(*c, '\u{300}'..='\u{36f}')).map(|c| match c {
        'à'|'á'|'â'|'ã'|'ä'|'å' => 'a',
        'ç' => 'c', 'è'|'é'|'ê'|'ë' => 'e',
        'ì'|'í'|'î'|'ï' => 'i', 'ñ' => 'n',
        'ò'|'ó'|'ô'|'õ'|'ö' => 'o', 'ù'|'ú'|'û'|'ü' => 'u',
        'ý'|'ÿ' => 'y', _ => c,
    }).collect()
}

pub fn latin_slug(text: &str) -> String {
    fold_latin(text).split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty()).collect::<Vec<_>>().join("-")
}

/// The regional ABI exposes labels as Select values. Keep request values
/// next to the source labels and never forward arbitrary filter fields.
pub struct Menu {
    pub id: &'static str,
    pub label: &'static str,
    pub items: &'static [(&'static str, &'static str)],
}

impl Menu {
    pub fn definition(&self) -> FilterDef {
        FilterDef::Select { id:self.id.into(), label:self.label.into(),
            options:self.items.iter().map(|(name, _)| name.to_string()).collect() }
    }

    pub fn selected(&self, filters: &[FilterValue]) -> ResultOf<&'static str> {
        let label=filter_text(filters,self.id);
        if label.is_empty() { return self.items.first().map(|v| v.1).ok_or_else(|| BAD.into()); }
        self.items.iter().find(|v|v.0 == label).map(|v|v.1).ok_or_else(||BAD.into())
    }
}

pub fn detail_line(description: &mut Option<String>, label: &str, text: &str) {
    let value = text.trim();
    if value.is_empty() || value.len() > 1024 { return; }
    let block = description.get_or_insert_with(String::new);
    if !block.is_empty() { block.push_str("\n\n"); }
    block.push_str(label);
    block.push_str(": ");
    block.push_str(value);
}

pub fn spanish_rating(info:&mut BookDetails, score:Option<String>, allow_zero:bool) {
    if let Some(score) = score.and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|n| (0.0..=5.0).contains(n) && (allow_zero || *n>0.0)) {
        detail_line(&mut info.description,"Valoración",&format!("{score}/5"));
    }
}

pub fn clean(raw: &str) -> ResultOf<&str> {
    if raw.is_empty() || raw.len() > 384 || raw.starts_with('.') ||
        raw.chars().any(|c| !(c.is_alphanumeric() || "-_.".contains(c))) { return Err(DENIED.into()); }
    Ok(raw)
}

pub fn select(row: &Node, rule: &str) -> ResultOf<Option<String>> {
    if rule.is_empty() { return Ok(None); }
    let (selector, names) = rule.split_once('@').unwrap_or((rule, ""));
    let node;
    let child = if selector.is_empty() || selector == "." { row } else {
        let Some(found) = row.select_first(selector)? else { return Ok(None); };
        node = found;
        &node
    };
    let value = if names.is_empty() { Some(child.text()) }
        else { names.split('|').find_map(|name| child.attr(name).filter(|v| !v.trim().is_empty())) };
    Ok(value.map(|v| v.trim().to_string()).filter(|v| !v.is_empty()))
}

pub fn need(row: &Node, rule: &str) -> ResultOf<String> { select(row, rule)?.ok_or_else(|| BAD.into()) }

pub fn terms(doc: &Node, selector: &str) -> ResultOf<Vec<String>> {
    if selector.is_empty() { return Ok(vec![]); }
    let mut seen = BTreeSet::new();
    Ok(doc.select(selector)?.into_iter().map(|v| v.text().trim().to_string())
        .filter(|v| !v.is_empty() && seen.insert(v.to_lowercase())).collect())
}

pub fn at(url: &str, raw: &str) -> ResultOf<String> {
    if raw.is_empty() || raw.starts_with('#') || raw.contains('\\') { return Err(DENIED.into()); }
    if raw.starts_with('/') || raw.starts_with("https://") { return image(SITE, raw); }
    if raw.contains(':') { return Err(DENIED.into()); }
    let value = utilities::join(url, raw)?;
    origin(&value)?;
    Ok(value)
}

pub fn route(url: &str, raw: &str) -> ResultOf<String> {
    let absolute = at(url, raw)?;
    local_path(&absolute)
}

pub fn shown(node: &Node) -> ResultOf<bool> {
    if node.attr("class").is_some_and(|v| v.split_whitespace().any(|token|
        matches!(token, "premium" | "locked" | "paid" | "vip" | "is-locked" | "tag-vip" | "disabled"))) {
        return Ok(false);
    }
    Ok(node.select_first(".fa-lock, .chapter-locked, .locked, [aria-disabled=true]")?.is_none())
}

/// Some providers return one descending chapter index over multiple
/// requests. Each parsed page already has oldest-first order. Visit the
/// newest page first but prepend older pages before exposing the index.
pub fn complete_index(path: &str, n: u32, fetch: impl Fn(&str, u32) -> ResultOf<ChapterPage>) -> ResultOf<ChapterPage> {
    if n != 1 { return Err("source.removed".into()); }
    let mut batches = vec![];
    let mut seen = BTreeSet::new();
    for page_number in 1..=8 {
        let mut page = fetch(path, page_number)?;
        page.chapters.retain(|row| seen.insert(row.key.clone()));
        if seen.len() > 4096 { return Err(LIMIT.into()); }
        if page.chapters.is_empty() && page.has_next_page { return Err(BAD.into()); }
        batches.push(page.chapters);
        if !page.has_next_page {
            let chapters = batches.into_iter().rev().flatten().collect();
            return Ok(ChapterPage { chapters, has_next_page: false });
        }
    }
    Err(LIMIT.into())
}

pub fn times(rows: &mut [ChapterItem], dates: &[String], reference: Option<&str>) -> ResultOf<()> {
    for (batch, raw) in rows.chunks_mut(100).zip(dates.chunks(100)) {
        if raw.iter().all(String::is_empty) { continue; }
        let parsed = utilities::dates(&raw.iter().map(String::as_str).collect::<Vec<_>>(), reference)?;
        for (item, time) in batch.iter_mut().zip(parsed) { item.date_upload = time; }
    }
    Ok(())
}

pub fn direct(urls: Vec<String>) -> ResultOf<Images> {
    if urls.is_empty() { return Err(BAD.into()); }
    if urls.len() > 1024 { return Err(LIMIT.into()); }
    let mut unknown = None;
    for url in &urls {
        let domain = origin(url)?;
        if !crate::ORIGINS.contains(&domain) && unknown.replace(domain).is_some_and(|v| v != domain) {
            return Err(DENIED.into());
        }
    }
    Ok(Images::Direct(urls))
}

pub fn gallery(doc: &Node, url: &str, selector: &str, attrs: &str) -> ResultOf<Images> {
    let mut urls = Vec::new();
    for element in doc.select(selector)? {
        let value = need(&element, &format!("@{attrs}"))?;
        urls.push(at(url, &value)?);
    }
    direct(urls)
}

pub fn params(template: &str, page: u32, query: &str) -> String {
    template.replace("{page}", &page.to_string()).replace("{query}", &encode(query))
        .replace("{paged}", &if page == 1 { String::new() } else { format!("page/{page}/") })
}

pub fn option_fields(items: &[(&str, &str)]) -> Vec<FilterDef> {
    items.iter().map(|&(id,label)| FilterDef::Text { id: id.into(), label: label.into() }).collect()
}

pub fn parameter(url: &mut String, key: &str, value: &str) {
    url.push(if url.contains('?') { '&' } else { '?' });
    url.push_str(&encode(key));
    url.push('=');
    url.push_str(&encode(value));
}

pub fn string(v: &Value) -> Option<String> {
    match v {
        Value::Number(n) => Some(n.to_string()),
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().into()),
        _ => None,
    }
}

pub fn scalar(v: &Value) -> ResultOf<String> { string(v).ok_or_else(|| BAD.into()) }

pub fn list(strings: &Value, key: &str) -> Vec<String> {
    if let Some(text) = strings.as_str() {
        return text.split(',').map(str::trim).filter(|v| !v.is_empty()).map(str::to_owned).collect();
    }
    strings.as_array().into_iter().flatten().filter_map(|v|
        if key.is_empty() { string(v) } else { string(&v[key]) }).collect()
}

fn find(v: &Value, keys: &[&str], depth: usize, budget: &mut usize) -> Option<Value> {
    if depth > 40 || *budget == 0 { return None; }
    *budget -= 1;
    if keys.iter().all(|key| v.pointer(key).is_some()) { return Some(v.clone()); }
    match v {
        Value::Array(values) => values.iter().find_map(|x| find(x,keys,depth+1,budget)),
        Value::Object(fields) => fields.values().find_map(|x| find(x,keys,depth+1,budget)),
        _ => None,
    }
}

pub fn payload(doc: &Node, keys: &[&str]) -> ResultOf<Value> {
    payload_visit(doc, |root, budget| Ok(find(root, keys, 0, budget)))?.ok_or_else(|| "source.unavailable".into())
}

pub fn payload_visit(doc: &Node, mut visit: impl FnMut(&Value, &mut usize) -> ResultOf<Option<Value>>) -> ResultOf<Option<Value>> {
    let mut wire = String::new();
    let mut budget = 48_000;
    for script in doc.select("script")? {
        let html = script.outer_html();
        let Some((_, inner)) = html.split_once('>') else { continue; };
        let Some((text, _)) = inner.rsplit_once("</script>") else { continue; };
        if script.attr("id").as_deref() == Some("__NEXT_DATA__") {
            if let Ok(root) = serde_json::from_str::<Value>(&text)
                && let Some(value) = visit(&root, &mut budget)? { return Ok(Some(value)); }
        }
        for rest in text.split("self.__next_f.push(").skip(1) {
            let Some(Ok(frame)) = serde_json::Deserializer::from_str(rest).into_iter::<Value>().next() else { continue; };
            if frame[0] != 1 { continue; }
            let Some(fragment) = frame[1].as_str() else { continue; };
            if wire.len() + fragment.len() > 3 * 1024 * 1024 { return Err(LIMIT.into()); }
            wire.push_str(fragment);
        }
    }
    for row in wire.lines() {
        let Some((_,data)) = row.split_once(':') else { continue; };
        if !data.starts_with(['{','[']) { continue; }
        if let Ok(root) = serde_json::from_str::<Value>(data)
            && let Some(value) = visit(&root, &mut budget)? { return Ok(Some(value)); }
    }
    Ok(None)
}

