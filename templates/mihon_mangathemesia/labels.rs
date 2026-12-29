// SPDX-License-Identifier: Apache-2.0
fn labels(node: &Node, selector: &str) -> Reply<Vec<String>> {
    Ok(node.select(selector)?.into_iter().map(|n| n.text().trim().to_owned()).filter(|s| !s.is_empty()).collect())
}
