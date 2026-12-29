// SPDX-License-Identifier: Apache-2.0
fn attr(node: &Node, names: &[&str]) -> Option<String> {
    if SLUG=="manhwadesu" && names.contains(&"src") {
        // Jsoup selects the first attribute ending in original-src. The SDK
        // exposes normalized markup and named lookup, so read just the name
        // from the opening tag and ask the host for the decoded value.
        let html=node.outer_html();
        let tag=html.split_once('>').map_or("", |(tag,_)|tag);
        for token in tag.split_ascii_whitespace().skip(1).take(64) {
            let Some((name,_))=token.split_once('=') else {continue};
            if name.ends_with("original-src")
                && name.bytes().all(|b|b.is_ascii_alphanumeric() || matches!(b,b'-'|b'_'|b':'))
                && let Some(url)=node.attr(name).filter(|s|!s.is_empty() && !s.starts_with("data:")) {
                return Some(url);
            }
        }
    }
    names.iter().filter_map(|a| node.attr(a)).find(|v| !v.trim().is_empty() && !v.starts_with("data:"))
}
