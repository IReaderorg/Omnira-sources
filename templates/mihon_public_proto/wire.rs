// SPDX-License-Identifier: Apache-2.0
//! Bounded public viewer DTOs. Keep byte fields borrowed,
//! skip unknown scalar fields and never descend into an unknown message.
use crate::reader::{BAD, LIMIT, ResultOf};

enum Field<'a> {
    Number(u64),
    Bytes(&'a [u8]),
    Fixed,
}

pub struct Message<'a>(Vec<(u32, Field<'a>)>);

fn take<'a>(input: &mut &'a [u8], len: usize) -> ResultOf<&'a [u8]> {
    let (field, tail) = input.split_at_checked(len).ok_or(BAD)?;
    *input = tail;
    Ok(field)
}

fn varint(input: &mut &[u8]) -> ResultOf<u64> {
    let mut number = 0;
    for shift in (0..64).step_by(7) {
        let (&byte, rest) = input.split_first().ok_or(BAD)?;
        *input = rest;
        if shift == 63 && byte > 1 {
            return Err(BAD.into());
        }
        number |= u64::from(byte & 127) << shift;
        if byte < 128 {
            return Ok(number);
        }
    }
    Err(BAD.into())
}

impl<'a> Message<'a> {
    pub fn parse(mut bytes: &'a [u8]) -> ResultOf<Self> {
        if bytes.len() > 256 * 1024 {
            return Err(LIMIT.into());
        }
        let mut fields = Vec::new();
        while !bytes.is_empty() {
            if fields.len() >= 4096 {
                return Err(LIMIT.into());
            }
            let tag = u32::try_from(varint(&mut bytes)?).map_err(|_| BAD)?;
            if tag >> 3 == 0 {
                return Err(BAD.into());
            }
            let value = match tag & 7 {
                0 => Field::Number(varint(&mut bytes)?),
                1 | 5 => {
                    take(&mut bytes, if tag & 7 == 1 { 8 } else { 4 })?;
                    Field::Fixed
                }
                2 => {
                    let len = usize::try_from(varint(&mut bytes)?).map_err(|_| BAD)?;
                    Field::Bytes(take(&mut bytes, len)?)
                }
                _ => return Err(BAD.into()),
            };
            fields.push((tag >> 3, value));
        }
        Ok(Self(fields))
    }

    fn single(&self, tag: u32) -> ResultOf<Option<&Field<'a>>> {
        let mut fields = self.0.iter().filter(|row| row.0 == tag);
        let value = fields.next();
        if fields.next().is_some() {
            return Err(BAD.into());
        }
        Ok(value.map(|row| &row.1))
    }

    pub fn number(&self, tag: u32) -> ResultOf<u64> {
        match self.single(tag)? {
            Some(Field::Number(n)) => Ok(*n),
            _ => Err(BAD.into()),
        }
    }

    pub fn text(&self, tag: u32) -> ResultOf<Option<&'a str>> {
        match self.single(tag)? {
            Some(Field::Bytes(bytes)) => Ok(Some(std::str::from_utf8(bytes).map_err(|_| BAD)?)),
            None => Ok(None),
            _ => Err(BAD.into()),
        }
    }

    pub fn message(&self, tag: u32) -> ResultOf<Self> {
        self.maybe_message(tag)?.ok_or_else(|| BAD.into())
    }

    pub fn maybe_message(&self, tag: u32) -> ResultOf<Option<Self>> {
        match self.single(tag)? {
            Some(Field::Bytes(bytes)) => Self::parse(bytes).map(Some),
            None => Ok(None),
            _ => Err(BAD.into()),
        }
    }

    pub fn rows(&self, tag: u32) -> impl DoubleEndedIterator<Item = ResultOf<Self>> + '_ {
        self.0
            .iter()
            .filter(move |row| row.0 == tag)
            .map(|(_, field)| match field {
                Field::Bytes(bytes) => Self::parse(bytes),
                _ => Err(BAD.into()),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_ambiguous_and_incomplete_fields() {
        assert!(
            Message::parse(&[18, 1, 1, 18, 1, 2])
                .and_then(|m| m.text(2))
                .is_err()
        );
        assert!(
            Message::parse(&[18, 1, 0xff])
                .and_then(|m| m.text(2))
                .is_err()
        );
        assert!(Message::parse(&[18, 2, 1]).is_err());
        assert!(Message::parse(&[9, 1, 2, 3, 4]).is_err());
        assert!(Message::parse(&[0, 42]).is_err());
        assert!(Message::parse(&[8, 128, 128, 128, 128, 128, 128, 128, 128, 128, 2]).is_err());
    }

    #[test]
    fn reads_rows_across_unknown_fields() -> ResultOf<()> {
        let msg = Message::parse(&[13, 0, 0, 0, 0, 26, 3, 8, 150, 1, 40, 8, 26, 2, 8, 99])?;
        assert_eq!(
            msg.rows(3)
                .map(|m| m?.number(1))
                .collect::<ResultOf<Vec<_>>>()?,
            [150, 99]
        );
        Ok(())
    }
}
