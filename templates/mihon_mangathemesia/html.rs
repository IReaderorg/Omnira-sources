// SPDX-License-Identifier: Apache-2.0
use omnira_source_sdk::host::html::Node;

fn document(url: &str) -> Reply<Node> {
    Node::parse(&get(url)?)
}

fn first(node: &Node, selector: &str) -> Reply<Node> {
    node.select_first(selector)?.ok_or_else(|| INVALID.into())
}
