//! What the binary files of an APK have in common (AndroidManifest.xml, the other XML files and resources.arsc): chunks,
//! pools of strings and values. The files come from anywhere: every read is checked, and a wrong one gives None.

pub const STRING_POOL: u16 = 0x0001;
pub const XML: u16 = 0x0003;
pub const XML_START_ELEMENT: u16 = 0x0102;
pub const XML_END_ELEMENT: u16 = 0x0103;
pub const XML_RESOURCE_MAP: u16 = 0x0180;
pub const TABLE: u16 = 0x0002;
pub const TABLE_PACKAGE: u16 = 0x0200;
pub const TABLE_TYPE: u16 = 0x0201;

pub fn u8_at(data: &[u8], at: usize) -> Option<u8> {
    data.get(at).copied()
}

pub fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    let bytes = data.get(at..at.checked_add(2)?)?;
    Some(u16::from_le_bytes(bytes.try_into().ok()?))
}

pub fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    let bytes = data.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes(bytes.try_into().ok()?))
}

pub struct Chunk<'a> {
    pub kind: u16,
    /// Where its content starts, after its header.
    pub header: usize,
    /// All of it, with its header.
    pub data: &'a [u8],
}

pub fn chunk(data: &[u8]) -> Option<Chunk<'_>> {
    let header = u16_at(data, 2)? as usize;
    let size = u32_at(data, 4)? as usize;
    if header < 8 || size < header {
        return None;
    }
    Some(Chunk {
        kind: u16_at(data, 0)?,
        header,
        data: data.get(..size)?,
    })
}

impl<'a> Chunk<'a> {
    /// The chunks inside, from `start`. It stops at the first wrong one.
    pub fn children(&self, start: usize) -> impl Iterator<Item = Chunk<'a>> {
        let data = self.data;
        let mut at = start;
        std::iter::from_fn(move || {
            let next = chunk(data.get(at..)?)?;
            at += next.data.len();
            Some(next)
        })
    }
}

/// The strings, read when asked for (a table of resources can have a hundred thousand).
#[derive(Clone, Copy)]
pub struct Strings<'a> {
    data: &'a [u8],
    offsets: usize,
    count: usize,
    start: usize,
    utf8: bool,
}

impl<'a> Strings<'a> {
    pub fn new(chunk: &Chunk<'a>) -> Option<Self> {
        if chunk.kind != STRING_POOL {
            return None;
        }
        Some(Self {
            data: chunk.data,
            offsets: chunk.header,
            count: u32_at(chunk.data, 8)? as usize,
            utf8: u32_at(chunk.data, 16)? & 0x100 != 0,
            start: u32_at(chunk.data, 20)? as usize,
        })
    }

    pub fn get(&self, index: u32) -> Option<String> {
        let index = index as usize;
        if index >= self.count {
            return None;
        }
        let offset = u32_at(self.data, self.offsets + index * 4)? as usize;
        let mut at = self.start.checked_add(offset)?;
        if self.utf8 {
            // Its length in characters and then in bytes, of one or two bytes each
            let mut length = 0;
            for _ in 0..2 {
                length = u8_at(self.data, at)? as usize;
                at += 1;
                if length & 0x80 != 0 {
                    length = (length & 0x7f) << 8 | u8_at(self.data, at)? as usize;
                    at += 1;
                }
            }
            let bytes = self.data.get(at..at.checked_add(length)?)?;
            Some(String::from_utf8_lossy(bytes).into_owned())
        } else {
            let mut length = u16_at(self.data, at)? as usize;
            at += 2;
            if length & 0x8000 != 0 {
                length = (length & 0x7fff) << 16 | u16_at(self.data, at)? as usize;
                at += 2;
            }
            let bytes = self.data.get(at..at.checked_add(length.checked_mul(2)?)?)?;
            let units: Vec<u16> = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_le_bytes(*c))
                .collect();
            Some(String::from_utf16_lossy(&units))
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// Another resource, by its id.
    Reference(u32),
    Text(String),
    /// A number, a boolean (0: false) or a colour.
    Number(u32),
    Float(f32),
}

impl Value {
    pub fn new(kind: u8, data: u32, strings: &Strings) -> Option<Self> {
        match kind {
            0x01 | 0x07 => Some(Self::Reference(data)),
            0x03 => strings.get(data).map(Self::Text),
            0x04 => Some(Self::Float(f32::from_bits(data))),
            0x10..=0x1f => Some(Self::Number(data)),
            _ => None,
        }
    }
}
