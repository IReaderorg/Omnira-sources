//! Apache-2.0. Common input handling for the standalone Keiyoushi adapters.
//! HTTP, ABI limits, part membership and image review belong to mihon_regional.
use crate::reader::*;

pub fn direct(urls: Vec<String>) -> ResultOf<Images> {
    if urls.is_empty() {
        return Err(BAD.into());
    }
    if urls.len() > 1024 {
        return Err(LIMIT.into());
    }
    let mut unknown = None;
    for url in &urls {
        let domain = origin(url)?;
        if !crate::ORIGINS.contains(&domain) && unknown.replace(domain).is_some_and(|v| v != domain)
        {
            return Err(DENIED.into());
        }
    }
    Ok(Images::Direct(urls))
}

// Each standalone guest compiles its own provider. Compile only the
// operations that provider consumes, keeping the same validation rules
// for all callers and avoiding parser dependencies for JSON-only feeds.
macro_rules! inputs {
    ($($name:ident),+ $(,)?) => {
        $($crate::shared::inputs!(@$name);)+
    };
    (@public) => {
        pub fn public(doc: Node) -> ResultOf<Node> {
            if doc
                .select_first("#challenge-form, #cf-challenge-running, .cf-turnstile")?
                .is_some()
            {
                return Err("source.verification".into());
            }
            if doc.select_first(".post-password-form, .login-required, .chapter-locked, .paywall, form.abbg18[data-encendido='0']")?.is_some() {
                return Err(DENIED.into());
            }
            Ok(doc)
        }
    };
    (@page) => {
        pub fn page(url: &str) -> ResultOf<Node> {
            public(document(url)?)
        }
    };
    (@public_link) => {
        /// Public links are input only. Keep navigation on the granted site and
        /// obtain series identifiers from the paths named by each source.
        pub fn public_link<'a>(input: &'a str, aliases: &[&str]) -> ResultOf<&'a str> {
            let input = input.split('#').next().ok_or(DENIED)?;
            let (host, tail) = input
                .strip_prefix("https://")
                .and_then(|v| v.split_once('/'))
                .ok_or(DENIED)?;
            if SITE.strip_prefix("https://") != Some(host) && !aliases.contains(&host) {
                return Err(DENIED.into());
            }
            let path = tail.split('?').next().ok_or(DENIED)?;
            local_path(&format!("{SITE}/{path}"))?;
            Ok(tail)
        }
    };
    (@link_text) => {
        /// Decode a single public link component before encoding it into a new query.
        pub fn link_text(input: &str) -> ResultOf<String> {
            if input.len() > 500 {
                return Err(LIMIT.into());
            }
            let mut bytes = input.bytes();
            let mut decoded = Vec::new();
            while let Some(byte) = bytes.next() {
                let value = if byte == b'%' {
                    let mut digit = || {
                        bytes
                            .next()
                            .and_then(|b| (b as char).to_digit(16))
                            .ok_or(BAD)
                    };
                    (digit()? * 16 + digit()?) as u8
                } else {
                    byte
                };
                decoded.push(value);
            }
            let text = String::from_utf8(decoded).map_err(|_| BAD)?;
            if text.trim().is_empty()
                || text.chars().any(char::is_control)
                || text.contains(['/', '\\', '"'])
            {
                return Err(DENIED.into());
            }
            Ok(text)
        }
    };
    (@query_arg) => {
        pub fn query_arg<'a>(path: &'a str, name: &str) -> Option<&'a str> {
            let mut args = path
                .split_once('?')?
                .1
                .split('&')
                .filter_map(|p| p.split_once('='))
                .filter(|(key, _)| *key == name);
            let (_, value) = args.next()?;
            if args.next().is_some() {
                return None;
            }
            clean(value).ok()
        }
    };
    (@fold_latin) => {
        // Keiyoushi BanchanScan.toSlug and LanorTrad.slugify use Latin letters,
        // digit runs, stripped accents and a single dash between words.
        pub fn fold_latin(text: &str) -> String {
            text.to_lowercase()
                .chars()
                .filter(|c| !matches!(*c, '\u{300}'..='\u{36f}'))
                .map(|c| match c {
                    'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
                    'ç' => 'c',
                    'è' | 'é' | 'ê' | 'ë' => 'e',
                    'ì' | 'í' | 'î' | 'ï' => 'i',
                    'ñ' => 'n',
                    'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
                    'ù' | 'ú' | 'û' | 'ü' => 'u',
                    'ý' | 'ÿ' => 'y',
                    _ => c,
                })
                .collect()
        }
    };
    (@latin_slug) => {
        pub fn latin_slug(text: &str) -> String {
            fold_latin(text)
                .split(|c: char| !c.is_ascii_alphanumeric())
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join("-")
        }
    };
    (@menu) => {
        /// The regional ABI exposes labels as Select values. Keep request values
        /// next to the source labels and never forward arbitrary filter fields.
        pub struct Menu {
            pub id: &'static str,
            pub label: &'static str,
            pub items: &'static [(&'static str, &'static str)],
        }

        impl Menu {
            pub fn definition(&self) -> FilterDef {
                FilterDef::Select {
                    id: self.id.into(),
                    label: self.label.into(),
                    options: self
                        .items
                        .iter()
                        .map(|(name, _)| name.to_string())
                        .collect(),
                }
            }

            pub fn selected(&self, filters: &[FilterValue]) -> ResultOf<&'static str> {
                let label = filter_text(filters, self.id);
                if label.is_empty() {
                    return self.items.first().map(|v| v.1).ok_or_else(|| BAD.into());
                }
                self.items
                    .iter()
                    .find(|v| v.0 == label)
                    .map(|v| v.1)
                    .ok_or_else(|| BAD.into())
            }
        }
    };
    (@detail_line) => {
        pub fn detail_line(description: &mut Option<String>, label: &str, text: &str) {
            let value = text.trim();
            if value.is_empty() || value.len() > 1024 {
                return;
            }
            let block = description.get_or_insert_with(String::new);
            if !block.is_empty() {
                block.push_str("\n\n");
            }
            block.push_str(label);
            block.push_str(": ");
            block.push_str(value);
        }
    };
    (@spanish_rating) => {
        pub fn spanish_rating(info: &mut BookDetails, score: Option<String>, allow_zero: bool) {
            if let Some(score) = score
                .and_then(|v| v.trim().parse::<f64>().ok())
                .filter(|n| (0.0..=5.0).contains(n) && (allow_zero || *n > 0.0))
            {
                detail_line(&mut info.description, "Valoración", &format!("{score}/5"));
            }
        }
    };
    (@clean) => {
        pub fn clean(raw: &str) -> ResultOf<&str> {
            if raw.is_empty()
                || raw.len() > 384
                || raw.starts_with('.')
                || raw
                    .chars()
                    .any(|c| !(c.is_alphanumeric() || "-_.".contains(c)))
            {
                return Err(DENIED.into());
            }
            Ok(raw)
        }
    };
    (@select) => {
        pub fn select(row: &Node, rule: &str) -> ResultOf<Option<String>> {
            if rule.is_empty() {
                return Ok(None);
            }
            let (selector, names) = rule.split_once('@').unwrap_or((rule, ""));
            let node;
            let child = if selector.is_empty() || selector == "." {
                row
            } else {
                let Some(found) = row.select_first(selector)? else {
                    return Ok(None);
                };
                node = found;
                &node
            };
            let value = if names.is_empty() {
                Some(child.text())
            } else {
                names
                    .split('|')
                    .find_map(|name| child.attr(name).filter(|v| !v.trim().is_empty()))
            };
            Ok(value
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty()))
        }

        pub fn need(row: &Node, rule: &str) -> ResultOf<String> {
            select(row, rule)?.ok_or_else(|| BAD.into())
        }
    };
    (@terms) => {
        pub fn terms(doc: &Node, selector: &str) -> ResultOf<Vec<String>> {
            if selector.is_empty() {
                return Ok(vec![]);
            }
            let mut seen = std::collections::BTreeSet::new();
            Ok(doc
                .select(selector)?
                .into_iter()
                .map(|v| v.text().trim().to_string())
                .filter(|v| !v.is_empty() && seen.insert(v.to_lowercase()))
                .collect())
        }
    };
    (@at) => {
        pub fn at(url: &str, raw: &str) -> ResultOf<String> {
            if raw.is_empty() || raw.starts_with('#') || raw.contains('\\') {
                return Err(DENIED.into());
            }
            if raw.starts_with('/') || raw.starts_with("https://") {
                return image(SITE, raw);
            }
            if raw.contains(':') {
                return Err(DENIED.into());
            }
            let value = omnira_source_sdk::host::utilities::join(url, raw)?;
            origin(&value)?;
            Ok(value)
        }
    };
    (@route) => {
        pub fn route(url: &str, raw: &str) -> ResultOf<String> {
            let absolute = at(url, raw)?;
            local_path(&absolute)
        }
    };
    (@shown) => {
        pub fn shown(node: &Node) -> ResultOf<bool> {
            if node.attr("class").is_some_and(|v| {
                v.split_whitespace().any(|token| {
                    matches!(
                        token,
                        "premium" | "locked" | "paid" | "vip" | "is-locked" | "tag-vip" | "disabled"
                    )
                })
            }) {
                return Ok(false);
            }
            Ok(node
                .select_first(".fa-lock, .chapter-locked, .locked, [aria-disabled=true]")?
                .is_none())
        }
    };
    (@complete_index) => {
        /// Some providers return one descending chapter index over multiple
        /// requests. Each parsed page already has oldest-first order. Visit the
        /// newest page first but prepend older pages before exposing the index.
        pub fn complete_index(
            path: &str,
            n: u32,
            fetch: impl Fn(&str, u32) -> ResultOf<ChapterPage>,
        ) -> ResultOf<ChapterPage> {
            if n != 1 {
                return Err("source.removed".into());
            }
            let mut batches = vec![];
            let mut seen = std::collections::BTreeSet::new();
            for page_number in 1..=8 {
                let mut page = fetch(path, page_number)?;
                page.chapters.retain(|row| seen.insert(row.key.clone()));
                if seen.len() > 4096 {
                    return Err(LIMIT.into());
                }
                if page.chapters.is_empty() && page.has_next_page {
                    return Err(BAD.into());
                }
                batches.push(page.chapters);
                if !page.has_next_page {
                    let chapters = batches.into_iter().rev().flatten().collect();
                    return Ok(ChapterPage {
                        chapters,
                        has_next_page: false,
                    });
                }
            }
            Err(LIMIT.into())
        }
    };
    (@times) => {
        pub fn times(rows: &mut [ChapterItem], dates: &[String], reference: Option<&str>) -> ResultOf<()> {
            for (batch, raw) in rows.chunks_mut(100).zip(dates.chunks(100)) {
                if raw.iter().all(String::is_empty) {
                    continue;
                }
                let parsed = omnira_source_sdk::host::utilities::dates(
                    &raw.iter().map(String::as_str).collect::<Vec<_>>(),
                    reference,
                )?;
                for (item, time) in batch.iter_mut().zip(parsed) {
                    item.date_upload = time;
                }
            }
            Ok(())
        }
    };
    (@gallery) => {
        pub fn gallery(doc: &Node, url: &str, selector: &str, attrs: &str) -> ResultOf<Images> {
            let mut urls = Vec::new();
            for element in doc.select(selector)? {
                let value = need(&element, &format!("@{attrs}"))?;
                urls.push(at(url, &value)?);
            }
            direct(urls)
        }
    };
    (@params) => {
        pub fn params(template: &str, page: u32, query: &str) -> String {
            template
                .replace("{page}", &page.to_string())
                .replace(
                    "{query}",
                    &omnira_source_sdk::simple::encode_query_component(query),
                )
                .replace(
                    "{paged}",
                    &if page == 1 {
                        String::new()
                    } else {
                        format!("page/{page}/")
                    },
                )
        }
    };
    (@option_fields) => {
        pub fn option_fields(items: &[(&str, &str)]) -> Vec<FilterDef> {
            items
                .iter()
                .map(|&(id, label)| FilterDef::Text {
                    id: id.into(),
                    label: label.into(),
                })
                .collect()
        }
    };
    (@parameter) => {
        pub fn parameter(url: &mut String, key: &str, value: &str) {
            url.push(if url.contains('?') { '&' } else { '?' });
            url.push_str(&omnira_source_sdk::simple::encode_query_component(key));
            url.push('=');
            url.push_str(&omnira_source_sdk::simple::encode_query_component(value));
        }
    };
    (@string) => {
        pub fn string(v: &Value) -> Option<String> {
            match v {
                Value::Number(n) => Some(n.to_string()),
                Value::String(s) if !s.trim().is_empty() => Some(s.trim().into()),
                _ => None,
            }
        }
    };
    (@scalar) => {
        pub fn scalar(v: &Value) -> ResultOf<String> {
            string(v).ok_or_else(|| BAD.into())
        }
    };
    (@list) => {
        pub fn list(strings: &Value, key: &str) -> Vec<String> {
            if let Some(text) = strings.as_str() {
                return text
                    .split(',')
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
                    .map(str::to_owned)
                    .collect();
            }
            strings
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| {
                    if key.is_empty() {
                        string(v)
                    } else {
                        string(&v[key])
                    }
                })
                .collect()
        }
    };
}
pub(crate) use inputs;
