//! resources.arsc: the values of the resources (the name of the app, the files of its icon) for each configuration.

use super::chunks::{self, Chunk, Strings, Value, chunk, u8_at, u16_at, u32_at};

const NO_ENTRY: u32 = 0xffff_ffff;

/// The value of a resource for one configuration.
#[derive(Debug)]
pub struct Entry {
    /// "" for any.
    pub language: String,
    /// In dpi; 0 for any.
    pub density: u16,
    pub value: Value,
}

pub struct Table<'a> {
    strings: Strings<'a>,
    /// The id of each package and its chunks of values.
    packages: Vec<(u32, Vec<Chunk<'a>>)>,
}

impl<'a> Table<'a> {
    pub fn new(data: &'a [u8]) -> Option<Self> {
        let table = chunk(data).filter(|c| c.kind == chunks::TABLE)?;
        let mut strings = None;
        let mut packages = Vec::new();
        for part in table.children(table.header) {
            match part.kind {
                chunks::STRING_POOL if strings.is_none() => strings = Strings::new(&part),
                chunks::TABLE_PACKAGE => {
                    let types = part
                        .children(part.header)
                        .filter(|c| c.kind == chunks::TABLE_TYPE)
                        .collect();
                    packages.push((u32_at(part.data, 8)?, types));
                }
                _ => {}
            }
        }
        Some(Self {
            strings: strings?,
            packages,
        })
    }

    /// The values of a resource (0xPPTTEEEE) in every configuration.
    pub fn values(&self, id: u32) -> Vec<Entry> {
        let (package, kind, entry) = (id >> 24, (id >> 16) as u8, (id & 0xffff) as usize);
        self.packages
            .iter()
            .filter(|(id, _)| *id == package)
            .flat_map(|(_, types)| types)
            .filter(|t| u8_at(t.data, 8) == Some(kind))
            .filter_map(|t| self.entry(t, entry))
            .collect()
    }

    fn entry(&self, chunk: &Chunk, entry: usize) -> Option<Entry> {
        let data = chunk.data;
        let flags = u8_at(data, 9)?;
        let count = u32_at(data, 12)? as usize;
        let start = u32_at(data, 16)? as usize;
        let index = chunk.header;
        let offset = if flags & 0x01 != 0 {
            // Sparse: pairs of the entry and its offset, divided by 4
            let at = (0..count)
                .map(|i| index + i * 4)
                .find(|at| u16_at(data, *at) == Some(entry as u16))?;
            u16_at(data, at + 2)? as usize * 4
        } else if entry >= count {
            return None;
        } else if flags & 0x02 != 0 {
            match u16_at(data, index + entry * 2)? {
                0xffff => return None,
                offset => offset as usize * 4,
            }
        } else {
            match u32_at(data, index + entry * 4)? {
                NO_ENTRY => return None,
                offset => offset as usize,
            }
        };
        let at = start.checked_add(offset)?;
        let entry_flags = u16_at(data, at + 2)?;
        let value = if entry_flags & 0x08 != 0 {
            // Compact: the kind of the value is in the flags
            Value::new(
                (entry_flags >> 8) as u8,
                u32_at(data, at + 4)?,
                &self.strings,
            )?
        } else if entry_flags & 0x01 != 0 {
            // Complex (a style, an array)
            return None;
        } else {
            let at = at + u16_at(data, at)? as usize;
            Value::new(u8_at(data, at + 3)?, u32_at(data, at + 4)?, &self.strings)?
        };

        // ResTable_config, after the 20 bytes of the header
        let language = match [u8_at(data, 28)?, u8_at(data, 29)?] {
            [0, 0] => String::new(),
            [a, b] if a.is_ascii_lowercase() && b.is_ascii_lowercase() => {
                format!("{}{}", a as char, b as char)
            }
            _ => "?".into(),
        };
        Some(Entry {
            language,
            density: match u16_at(data, 34)? {
                0xfffe | 0xffff => 0,
                density => density,
            },
            value,
        })
    }
}
