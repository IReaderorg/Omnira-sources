//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/oduto (Dto.kt, Oduto.kt).
#[path = "../../../../../templates/mihon_romance/blog.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.ar.oduto";
const NAME: &str = "Oduto";
const LANGUAGE: &str = "ar";
const SITE: &str = "https://nb19u.blogspot.com";
const ORIGINS: &[&str] = &[
    "https://nb19u.blogspot.com",
    "https://blogger.googleusercontent.com",
];
const MATURE: bool = false;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Oduto.";
const MODULE: &str = "oduto";

const ART: &str = "https://blogger.googleusercontent.com/img/b/R29vZ2xl/AVvXsEggWB9vWPMqjEvIoDsJSO29OmW-srULDQD3cS9HJ8cDk0vq2jLwDerUX-i61CqmZf62eBVmWZwU5CgXi0p2lxhKrh2_nZum3p-k3q9QJ2uozove0QAbOKtbd1QPjytjrJc9UsL65X4BbFdgcicLDYubD9LgY1Kco8wyhDGm4YEOim8u1TL42gOFe16NaaEP/s3464/4D55C3C5-9168-4103-B45C-99B52B58B6A5.jpeg";

omnira_source_sdk::export_extended_source!(reader::Reader);
