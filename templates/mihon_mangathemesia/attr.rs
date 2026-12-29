// SPDX-License-Identifier: Apache-2.0
fn attr(node: &Node, names: &[&str]) -> Option<String> {
    names.iter().filter_map(|a| node.attr(a)).find(|v| !v.trim().is_empty() && !v.starts_with("data:"))
}
