//! Public UTF-8 text fields serialized with standard Base64.
use crate::reader::{BAD, LIMIT, ResultOf};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, STANDARD_NO_PAD},
};

pub(crate) fn decode(value: &str) -> ResultOf<String> {
    if value.len() > 512 * 1024 {
        return Err(LIMIT.into());
    }
    let text: Vec<u8> = value.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let engine = if text.ends_with(b"=") {
        &STANDARD
    } else {
        &STANDARD_NO_PAD
    };
    let bytes = engine.decode(text).map_err(|_| BAD)?;
    String::from_utf8(bytes).map_err(|_| BAD.into())
}
