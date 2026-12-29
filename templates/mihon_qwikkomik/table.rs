//! Bounded Qwik reference table shared with KomikRealm. Apache-2.0.
use crate::reader::*;

pub(crate) struct Table {
    values: Vec<Value>,
    pub(crate) entry: Value,
}

impl Table {
    pub(crate) fn decode(mut data: Value) -> ResultOf<Self> {
        let values = data["_objs"].as_array_mut().ok_or(BAD)?;
        if values.len() > 65536 {
            return Err(LIMIT.into());
        }
        Ok(Self {
            values: std::mem::take(values),
            entry: data["_entry"].take(),
        })
    }

    pub(crate) fn at(&self, reference: &Value) -> ResultOf<&Value> {
        let key = required(reference)?;
        let index = usize::from_str_radix(key, 36).map_err(|_| BAD)?;
        self.values.get(index).ok_or_else(|| BAD.into())
    }

    pub(crate) fn text<'a>(&'a self, row: &Value, name: &str) -> Option<&'a str> {
        self.at(&row[name]).ok()?.as_str().filter(|s| *s != "\u{1}")
    }

    pub(crate) fn loaders(&self) -> ResultOf<Vec<&Value>> {
        let root = self.at(&self.entry)?;
        let loaders = self.at(&root["loaders"])?.as_object().ok_or(BAD)?;
        if loaders.len() > 128 {
            return Err(LIMIT.into());
        }
        loaders.values().map(|r| self.at(r)).collect()
    }
}
