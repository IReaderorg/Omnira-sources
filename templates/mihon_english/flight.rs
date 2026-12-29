// SPDX-License-Identifier: Apache-2.0
// Public Next.js data only. Read literal flight records without evaluating scripts,
// resolving server actions or following references to other resources.
fn find_record<'a>(v:&'a Value,fields:&[&str])->Option<&'a Value>{
    match v{
        Value::Object(obj) if fields.iter().all(|path|v.pointer(path).is_some()) && !obj.is_empty()=>Some(v),
        Value::Object(obj)=>obj.values().find_map(|child|find_record(child,fields)),
        Value::Array(items)=>items.iter().find_map(|child|find_record(child,fields)),
        _=>None
    }
}

fn flight(raw:&str,fields:&[&str])->Reply<Value>{
    let mut data=String::new();
    if raw.trim_start().starts_with('<'){
        for tail in raw.split("self.__next_f.push(").skip(1).take(1024){
            let Some(Ok(chunk))=serde_json::Deserializer::from_str(tail).into_iter::<Value>().next() else{continue};
            if chunk[0].as_u64()==Some(1) && let Some(s)=chunk[1].as_str(){data.push_str(s);}
        }
    }
    let stream=if data.is_empty(){raw}else{&data};
    for line in stream.lines().take(8192){
        let payload=if line.starts_with(['[','{']){line}else{
            let Some((_,s))=line.split_once(':') else{continue};
            s
        };
        if let Ok(v)=serde_json::from_str::<Value>(payload)
            && let Some(row)=find_record(&v,fields){return Ok(row.clone());}
    }
    Err(INVALID.into())
}

fn next_data(url:&str,fields:&[&str])->Reply<Value>{
    let mut req=HostHttpRequest::get(local(url)?);
    req.use_cookies=false;
    if matches!(SLUG,"asuratoons"|"revivalscans"|"teamshadowi"|"baetoon"|"eightmusesxxx"){
        req.headers.insert("RSC".into(),"1".into());
    }
    flight(&response(http::request(&req)?)?,fields)
}
