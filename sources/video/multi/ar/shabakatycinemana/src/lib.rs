// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "../../cee/src/catalog.rs"]
mod catalog;

const ID: &str = "org.omnira.ar.shabakatycinemana";
const KEY: &str = "shabakatycinemana";
const NAME: &str = "Shabakaty Cinemana (🇮🇶)";
const BASE: &str = "https://cinemana.shabakaty.cc";
const INFO: &str = "أفلام ومسلسلات لمشتركي إيرثلنك في العراق.";
const SHABAKATY: bool = true;
const LISTS: &[(&str, &str)] = &[
    ("latest", "أحدث الإضافات"),
    ("banner", "المميز"),
    ("groups", "مختارات"),
    ("movie-desc", "أفلام - الأحدث"),
    ("movie-asc", "أفلام - الأقدم"),
    ("movie-r-desc", "أفلام - الإصدار من الأحدث"),
    ("movie-r-asc", "أفلام - الإصدار من الأقدم"),
    ("movie-views-desc", "أفلام - الأكثر مشاهدة"),
    ("movie-views-asc", "أفلام - الأقل مشاهدة"),
    ("movie-stars-desc", "أفلام - أعلى تقييم"),
    ("movie-stars-asc", "أفلام - أدنى تقييم"),
    ("movie-ar-title-asc", "أفلام - الاسم العربي تصاعديًا"),
    ("movie-ar-title-desc", "أفلام - الاسم العربي تنازليًا"),
    ("movie-en-title-asc", "أفلام - الاسم الإنجليزي تصاعديًا"),
    ("movie-en-title-desc", "أفلام - الاسم الإنجليزي تنازليًا"),
    ("series-desc", "مسلسلات - الأحدث"),
    ("series-asc", "مسلسلات - الأقدم"),
    ("series-r-desc", "مسلسلات - الإصدار من الأحدث"),
    ("series-r-asc", "مسلسلات - الإصدار من الأقدم"),
    ("series-views-desc", "مسلسلات - الأكثر مشاهدة"),
    ("series-views-asc", "مسلسلات - الأقل مشاهدة"),
    ("series-stars-desc", "مسلسلات - أعلى تقييم"),
    ("series-stars-asc", "مسلسلات - أدنى تقييم"),
    ("series-en-title-asc", "مسلسلات - الاسم الإنجليزي تصاعديًا"),
    ("series-en-title-desc", "مسلسلات - الاسم الإنجليزي تنازليًا"),
];

type Package = omnira_regional_video::Guest<catalog::Catalog>;
omnira_source_sdk::export_extended_source!(Package);
