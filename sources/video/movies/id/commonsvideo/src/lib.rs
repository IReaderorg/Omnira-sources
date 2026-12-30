// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "../../../hi/commonsvideo/src/commons.rs"]
mod commons;
omnira_source_sdk::export_extended_source!(commons::Commons);

const ID: &str = "org.omnira.id.commonsvideo";
const LANG: &str = "id";
const NAME: &str = "Wikimedia Commons · Indonesian";
const LABEL: &str = "Video bahasa Indonesia";
const CATEGORY: &str = "Videos in Indonesian";
const DESCRIPTION: &str = "Explore Indonesian videos on Wikimedia Commons. See each file page for attribution and licensing.";
