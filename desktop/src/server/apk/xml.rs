//! The compiled XML of Android: its elements in order, with their attributes.

use super::chunks::{self, Strings, Value, chunk, u16_at, u32_at};

/// The attributes of Android this app reads, by the id of their resource (their name can be missing in the file).
pub mod attr {
    pub const LABEL: u32 = 0x0101_0001;
    pub const ICON: u32 = 0x0101_0002;
    pub const NAME: u32 = 0x0101_0003;
    pub const DRAWABLE: u32 = 0x0101_0199;
    pub const MIN_SDK: u32 = 0x0101_020c;
    pub const VERSION_CODE: u32 = 0x0101_021b;
    pub const VERSION_NAME: u32 = 0x0101_021c;
    pub const TARGET_SDK: u32 = 0x0101_0270;
    pub const VERSION_CODE_MAJOR: u32 = 0x0101_0576;

    // Of the drawings
    pub const TINT: u32 = 0x0101_0121;
    pub const COLOR: u32 = 0x0101_01a5;
    pub const TYPE: u32 = 0x0101_01a1;
    pub const ANGLE: u32 = 0x0101_01a0;
    pub const START_COLOR: u32 = 0x0101_019d;
    pub const CENTER_COLOR: u32 = 0x0101_020b;
    pub const END_COLOR: u32 = 0x0101_019e;
    pub const CENTER_X: u32 = 0x0101_01a2;
    pub const CENTER_Y: u32 = 0x0101_01a3;
    pub const GRADIENT_RADIUS: u32 = 0x0101_01a4;
    pub const PIVOT_X: u32 = 0x0101_01b5;
    pub const PIVOT_Y: u32 = 0x0101_01b6;
    pub const SCALE_X: u32 = 0x0101_0324;
    pub const SCALE_Y: u32 = 0x0101_0325;
    pub const ROTATION: u32 = 0x0101_0326;
    pub const VIEWPORT_WIDTH: u32 = 0x0101_0402;
    pub const VIEWPORT_HEIGHT: u32 = 0x0101_0403;
    pub const FILL_COLOR: u32 = 0x0101_0404;
    pub const PATH_DATA: u32 = 0x0101_0405;
    pub const STROKE_COLOR: u32 = 0x0101_0406;
    pub const STROKE_WIDTH: u32 = 0x0101_0407;
    pub const STROKE_LINE_CAP: u32 = 0x0101_040b;
    pub const STROKE_LINE_JOIN: u32 = 0x0101_040c;
    pub const TRANSLATE_X: u32 = 0x0101_045a;
    pub const TRANSLATE_Y: u32 = 0x0101_045b;
    pub const STROKE_ALPHA: u32 = 0x0101_04cb;
    pub const FILL_ALPHA: u32 = 0x0101_04cc;
    pub const START_X: u32 = 0x0101_0510;
    pub const START_Y: u32 = 0x0101_0511;
    pub const END_X: u32 = 0x0101_0512;
    pub const END_Y: u32 = 0x0101_0513;
    pub const OFFSET: u32 = 0x0101_0514;
    pub const FILL_TYPE: u32 = 0x0101_051e;
}

pub struct Attribute {
    /// The id of its resource, or 0.
    pub id: u32,
    pub name: String,
    pub value: Value,
}

pub struct Element {
    pub name: String,
    /// How many elements it is inside of.
    pub depth: u32,
    pub attributes: Vec<Attribute>,
}

impl Element {
    pub fn get(&self, id: u32) -> Option<&Value> {
        self.attributes
            .iter()
            .find(|a| a.id == id)
            .map(|a| &a.value)
    }

    /// An attribute without namespace (package, split).
    pub fn plain(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|a| a.id == 0 && a.name == name)
            .and_then(|a| match &a.value {
                Value::Text(text) => Some(text.as_str()),
                _ => None,
            })
    }
}

pub fn elements(data: &[u8]) -> Option<Vec<Element>> {
    let document = chunk(data).filter(|c| c.kind == chunks::XML)?;
    let mut strings = None;
    let mut ids: Vec<u32> = Vec::new();
    let mut elements = Vec::new();
    let mut depth = 0;
    for part in document.children(document.header) {
        match part.kind {
            chunks::STRING_POOL if strings.is_none() => strings = Strings::new(&part),
            chunks::XML_RESOURCE_MAP => {
                ids = part.data[part.header..]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|c| u32::from_le_bytes(*c))
                    .collect();
            }
            chunks::XML_START_ELEMENT => {
                elements.push(element(
                    part.data,
                    part.header,
                    strings.as_ref()?,
                    &ids,
                    depth,
                )?);
                depth += 1;
            }
            chunks::XML_END_ELEMENT => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    Some(elements)
}

fn element(data: &[u8], at: usize, strings: &Strings, ids: &[u32], depth: u32) -> Option<Element> {
    let name = strings.get(u32_at(data, at + 4)?)?;
    let first = at + u16_at(data, at + 8)? as usize;
    let size = (u16_at(data, at + 10)? as usize).max(20);
    let count = u16_at(data, at + 12)? as usize;
    let mut attributes = Vec::new();
    for index in 0..count {
        let at = first + index * size;
        let name = u32_at(data, at + 4)?;
        let value = Value::new(*data.get(at + 15)?, u32_at(data, at + 16)?, strings);
        if let Some(value) = value {
            attributes.push(Attribute {
                id: ids.get(name as usize).copied().unwrap_or(0),
                name: strings.get(name).unwrap_or_default(),
                value,
            });
        }
    }
    Some(Element {
        name,
        depth,
        attributes,
    })
}
