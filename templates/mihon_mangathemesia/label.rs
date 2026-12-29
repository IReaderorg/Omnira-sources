// SPDX-License-Identifier: Apache-2.0
fn label(node: &Node, selector: &str) -> Reply<Option<String>> {
    Ok(node.select_first(selector)?.map(|n| n.text().trim().to_owned()).filter(|s| !s.is_empty()))
}
