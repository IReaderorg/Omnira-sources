// SPDX-License-Identifier: GPL-3.0-or-later
mod catalog;

const ID: &str = "org.omnira.ar.cee";
const KEY: &str = "cee";
const NAME: &str = "Cee";
const BASE: &str = "https://cee.buzz";
const INFO: &str = "أفلام ومسلسلات مع خيارات الجودة والترجمة المتاحة.";
const SHABAKATY: bool = false;
const LISTS: &[(&str, &str)] = &[
    ("latest", "أحدث الإضافات"),
    ("movie-desc", "أفلام - الأحدث"),
    ("movie-views-desc", "أفلام - الأكثر مشاهدة"),
    ("movie-stars-desc", "أفلام - أعلى تقييم"),
    ("series-desc", "مسلسلات - الأحدث"),
    ("series-views-desc", "مسلسلات - الأكثر مشاهدة"),
    ("series-stars-desc", "مسلسلات - أعلى تقييم"),
];

type Package = omnira_regional_video::Guest<catalog::Catalog>;
omnira_source_sdk::export_extended_source!(Package);
