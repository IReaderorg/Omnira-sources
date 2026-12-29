// SPDX-License-Identifier: Apache-2.0
fn required(v:&Value)->Reply<&str>{v.as_str().filter(|s|!s.is_empty()).ok_or_else(||INVALID.into())}
fn array(v:&Value)->Reply<&[Value]>{v.as_array().map(Vec::as_slice).ok_or_else(||INVALID.into())}
fn segment(s:&str)->Reply<&str>{
    if s.is_empty() || s.len()>160 || !s.bytes().all(|b|b.is_ascii_alphanumeric() || matches!(b,b'_'|b'-'|b'.')) || matches!(s,"."|"..") {return Err(INVALID.into());}
    Ok(s)
}
fn scalar(v:&Value)->Option<String>{
    v.as_str().map(str::to_owned).or_else(||v.as_number().map(|n|n.to_string().trim_end_matches(".0").to_owned()))
}
fn id(v:&Value)->Reply<String>{Ok(segment(&scalar(v).ok_or(INVALID)?)?.into())}
