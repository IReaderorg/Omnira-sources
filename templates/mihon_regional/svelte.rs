//! Public SvelteKit data used by UzayManga and KuroToon. Apache-2.0.
use crate::{SITE, reader::*};

// Follow just the requested fields. Devalue data may be cyclic.
pub struct Table(Vec<Value>);

impl Table {
    pub fn load(route: &str, last_only: bool) -> ResultOf<Self> {
        let url = format!("{SITE}/{route}");
        let mut response = if last_only {
            xhr_json(&url)?
        } else {
            json(&url)?
        };
        let node = response["nodes"]
            .as_array_mut()
            .and_then(|nodes| {
                if last_only {
                    nodes.last_mut()
                } else {
                    nodes.iter_mut().rev().find(|node| node["type"] == "data")
                }
            })
            .ok_or(BAD)?;
        Self::from_node(node)
    }

    pub(crate) fn from_node(node: &mut Value) -> ResultOf<Self> {
        let data = node["data"].as_array_mut().ok_or(BAD)?;
        if data.len() > 64000 || data.first().is_none_or(|v| !v.is_object()) {
            return Err(BAD.into());
        }
        Ok(Self(std::mem::take(data)))
    }

    pub(crate) fn at(&self, pos: &Value) -> ResultOf<&Value> {
        let i = usize::try_from(pos.as_u64().ok_or(BAD)?).map_err(|_| BAD)?;
        self.0.get(i).ok_or_else(|| BAD.into())
    }

    pub(crate) fn root(&self, name: &str) -> ResultOf<&Value> {
        self.at(&self.0[0][name])
    }

    pub(crate) fn string(&self, obj: &Value, key: &str) -> Option<&str> {
        self.at(&obj[key]).ok()?.as_str()
    }
}
