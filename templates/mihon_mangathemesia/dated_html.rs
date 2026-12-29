// SPDX-License-Identifier: Apache-2.0
fn dated_document(url:&str) -> Reply<(Node, Option<String>)> {
    let reply=http::get(local(url)?)?;
    let reference=reply.headers.iter().find(|(k,_)| k.eq_ignore_ascii_case("date"))
        .map(|(_,s)|s.to_owned()).filter(|s|s.len()<=128);
    Ok((Node::parse(&response(reply)?)?, reference))
}
