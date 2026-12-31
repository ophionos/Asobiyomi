//! Protobuf, as far as extension stores and Mihon's backups need it.

/// A message: its fields in the order of the file.
#[derive(Default)]
pub struct Message<'a>(Vec<Field<'a>>);

struct Field<'a> {
    number: u64,
    value: Value<'a>,
    /// All of it, its number included.
    raw: &'a [u8],
}

enum Value<'a> {
    Number(u64),
    Bytes(&'a [u8]),
    Float(f32),
    Double,
}

impl<'a> Message<'a> {
    pub fn read(mut from: &'a [u8]) -> Option<Message<'a>> {
        let mut fields = Vec::new();
        while !from.is_empty() {
            let start = from;
            let tag = varint(&mut from)?;
            let value = match tag & 7 {
                0 => Value::Number(varint(&mut from)?),
                1 => take(&mut from, 8).map(|_| Value::Double)?,
                2 => {
                    let length = usize::try_from(varint(&mut from)?).ok()?;
                    Value::Bytes(take(&mut from, length)?)
                }
                5 => Value::Float(f32::from_le_bytes(take(&mut from, 4)?.try_into().ok()?)),
                _ => return None,
            };
            if tag >> 3 == 0 {
                return None;
            }
            fields.push(Field { number: tag >> 3, value, raw: &start[..start.len() - from.len()] });
        }
        Some(Message(fields))
    }

    pub fn bytes(&self, number: u64) -> impl DoubleEndedIterator<Item = &'a [u8]> + '_ {
        self.all(number).filter_map(|v| if let Value::Bytes(b) = v { Some(*b) } else { None })
    }
    pub fn text(&self, number: u64) -> String {
        self.bytes(number).next_back().map(lossy).unwrap_or_default()
    }
    pub fn texts(&self, number: u64) -> Vec<String> {
        self.bytes(number).map(lossy).collect()
    }
    pub fn number(&self, number: u64) -> i64 {
        self.number_if_there(number).unwrap_or_default()
    }
    pub fn number_if_there(&self, number: u64) -> Option<i64> {
        self.all(number).rev().find_map(|v| if let Value::Number(n) = v { Some(*n as i64) } else { None })
    }
    /// A list of numbers: one field for each, or all packed in one.
    pub fn numbers(&self, number: u64) -> Vec<i64> {
        let mut found = Vec::new();
        for value in self.all(number) {
            match value {
                Value::Number(n) => found.push(*n as i64),
                Value::Bytes(mut packed) => {
                    while let Some(n) = varint(&mut packed) {
                        found.push(n as i64);
                    }
                }
                _ => {}
            }
        }
        found
    }
    pub fn float(&self, number: u64) -> Option<f32> {
        self.all(number).rev().find_map(|v| if let Value::Float(f) = v { Some(*f) } else { None })
    }
    pub fn message(&self, number: u64) -> Option<Message<'a>> {
        Message::read(self.bytes(number).next_back()?)
    }
    /// Those that can be read.
    pub fn messages(&self, number: u64) -> Vec<Message<'a>> {
        self.bytes(number).filter_map(Message::read).collect()
    }
    /// Every field but these, as it was.
    pub fn without(&self, known: &[u64]) -> Vec<u8> {
        self.0.iter().filter(|f| !known.contains(&f.number)).flat_map(|f| f.raw).copied().collect()
    }

    fn all(&self, number: u64) -> impl DoubleEndedIterator<Item = &Value<'a>> + '_ {
        self.0.iter().filter(move |f| f.number == number).map(|f| &f.value)
    }
}

fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn take<'a>(from: &mut &'a [u8], length: usize) -> Option<&'a [u8]> {
    let (taken, rest) = from.split_at_checked(length)?;
    *from = rest;
    Some(taken)
}

fn varint(from: &mut &[u8]) -> Option<u64> {
    let mut value = 0u64;
    for i in 0..10 {
        let byte = *from.get(i)?;
        value |= u64::from(byte & 0x7f) << (7 * i);
        if byte & 0x80 == 0 {
            *from = &from[i + 1..];
            return Some(value);
        }
    }
    None
}

/// Writes fields to the end of `out`. Each is written even if it is empty or 0: who may leave it out is the caller's to know.
pub trait Write {
    fn varint(&mut self, value: u64);
    fn put_number(&mut self, number: u64, value: i64);
    fn put_bytes(&mut self, number: u64, value: &[u8]);
    fn put_float(&mut self, number: u64, value: f32);
}

impl Write for Vec<u8> {
    fn varint(&mut self, mut value: u64) {
        while value > 0x7f {
            self.push(value as u8 | 0x80);
            value >>= 7;
        }
        self.push(value as u8);
    }
    fn put_number(&mut self, number: u64, value: i64) {
        self.varint(number << 3);
        self.varint(value as u64);
    }
    fn put_bytes(&mut self, number: u64, value: &[u8]) {
        self.varint(number << 3 | 2);
        self.varint(value.len() as u64);
        self.extend_from_slice(value);
    }
    fn put_float(&mut self, number: u64, value: f32) {
        self.varint(number << 3 | 5);
        self.extend_from_slice(&value.to_le_bytes());
    }
}
