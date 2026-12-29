// SPDX-License-Identifier: Apache-2.0
impl ImageAttributes for Node {
    fn value(&self, name: &str) -> Option<String> {
        self.attr(name)
    }

    fn original_source(&self) -> Option<String> {
        // Only collect names from the opening tag. The SDK supplies
        // decoded values, including entity handling.
        let html = self.outer_html();
        let tag = html.split_once('>').map_or("", |(tag, _)| tag);
        for token in tag.split_ascii_whitespace().skip(1).take(64) {
            let Some((name, _)) = token.split_once('=') else {
                continue;
            };
            if name.ends_with("original-src")
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b':'))
                && let Some(url) = self
                    .attr(name)
                    .filter(|s| !s.is_empty() && !s.starts_with("data:"))
            {
                return Some(url);
            }
        }
        None
    }
}
