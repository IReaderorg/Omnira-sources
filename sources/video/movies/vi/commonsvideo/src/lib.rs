// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "../../../hi/commonsvideo/src/commons.rs"]
mod commons;
omnira_source_sdk::export_extended_source!(commons::Commons);

const ID: &str = "org.omnira.vi.commonsvideo";
const LANG: &str = "vi";
const NAME: &str = "Wikimedia Commons · Vietnamese";
const LABEL: &str = "Video tiếng Việt";
const CATEGORY: &str = "Videos in Vietnamese";
const DESCRIPTION: &str = "Explore Vietnamese videos on Wikimedia Commons. See each file page for attribution and licensing.";
