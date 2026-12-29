// SPDX-License-Identifier: Apache-2.0
fn images(doc: &Node, url: &str, selector: &str, attrs: &[&str]) -> Reply<Vec<String>> {
    doc.select(selector)?.iter().map(|n| absolute(url, &attr(n, attrs).ok_or(INVALID)?)).collect()
}
