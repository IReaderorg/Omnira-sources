// SPDX-License-Identifier: Apache-2.0
//! Adapted from Keiyoushi src/ja/mangamee. See NOTICE.
const SITE: &str = "https://manga-mee.jp";
const ORIGINS: &[&str] = &["https://manga-mee.jp", "https://prod2-android.manga-mee.jp"];
const LANGUAGE: &str = "ja";
const NAME: &str = "MangaMee";
const ID: &str = "org.omnira.ja.mangamee";
const KIND: &str = "manga";
const DESCRIPTION: &str =
    "マンガMeeのランキングと更新作品。無料公開中で通常画像のまま読める話に対応。";
const MATURE: bool = false;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

#[path = "../../../../../templates/mihon_public_proto/source.rs"]
mod proto;
#[path = "../../../../../templates/mihon_public_proto/wire.rs"]
pub mod wire;

omnira_source_sdk::export_extended_source!(proto::Binary<false>);
