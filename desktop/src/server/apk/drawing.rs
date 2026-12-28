//! The icons made of drawings of Android (vectors, colours, gradients) instead of a picture, as an SVG. Only what icons
//! use: what isn't known is left out.

use std::fmt::Write;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;

use super::chunks::Value;
use super::xml::{Element, attr};
use super::{MAX_ICON, Resources, Zip, is_picture, read_entry, xml};

/// The side of an adaptive icon, and what is always seen of it, in the middle.
const SIDE: f32 = 108.0;
const VISIBLE: f32 = 72.0;
const MAX_DEPTH: u8 = 8;
const MAX_SVG: usize = 4 * 1024 * 1024;

const BLACK: u32 = 0xff00_0000;

pub struct Drawing<'a, 'b> {
    pub resources: &'a Resources<'b>,
    pub zips: &'a mut [Zip],
    /// The gradients there are, to name them.
    gradients: u32,
}

/// The elements of a drawing that hang from the one at `at`.
fn inside(elements: &[Element], at: usize) -> &[Element] {
    let depth = elements[at].depth;
    let rest = &elements[at + 1..];
    let end = rest.iter().position(|e| e.depth <= depth);
    &rest[..end.unwrap_or(rest.len())]
}

fn float(value: Option<&Value>) -> Option<f32> {
    match value? {
        Value::Float(number) => Some(*number),
        Value::Number(number) => Some(*number as i32 as f32),
        _ => None,
    }
    .filter(|number| number.is_finite())
}

/// Its colour and its opacity.
fn rgb(colour: u32, alpha: f32) -> (String, f32) {
    let opacity = (colour >> 24) as f32 / 255.0 * alpha.clamp(0.0, 1.0);
    (format!("#{:06x}", colour & 0xff_ffff), opacity)
}

fn is_path(data: &str) -> bool {
    data.chars()
        .all(|c| c.is_ascii_alphanumeric() || c.is_ascii_whitespace() || ",.-+".contains(c))
}

impl<'a, 'b> Drawing<'a, 'b> {
    pub fn new(resources: &'a Resources<'b>, zips: &'a mut [Zip]) -> Self {
        Self {
            resources,
            zips,
            gradients: 0,
        }
    }

    /// The whole icon.
    pub fn icon(&mut self, id: u32) -> Option<Vec<u8>> {
        let elements = self.read(id)?;
        let adaptive = elements.first()?.name == "adaptive-icon";
        let (from, side) = if adaptive {
            ((SIDE - VISIBLE) / 2.0, VISIBLE)
        } else {
            (0.0, SIDE)
        };
        let drawn = self.elements(&elements, MAX_DEPTH)?;
        let svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"192\" height=\"192\" viewBox=\"{from} {from} {side} {side}\">{drawn}</svg>"
        );
        (svg.len() <= MAX_SVG).then(|| svg.into_bytes())
    }

    fn file(&mut self, path: &str) -> Option<Vec<u8>> {
        self.zips
            .iter_mut()
            .find_map(|zip| read_entry(zip, path, MAX_ICON))
    }

    fn read(&mut self, id: u32) -> Option<Vec<Element>> {
        self.resources
            .files(id)
            .iter()
            .find_map(|path| xml::elements(&self.file(path)?))
    }

    fn colour(&self, id: u32) -> Option<u32> {
        // The ones of Android itself, which aren't in the app
        match id {
            0x0106_000b => return Some(0xffff_ffff),
            0x0106_000c => return Some(BLACK),
            0x0106_000d => return Some(0),
            _ => {}
        }
        self.resources
            .resolve(id)
            .into_iter()
            .find_map(|entry| match entry.value {
                Value::Number(colour) => Some(colour),
                _ => None,
            })
    }

    fn drawable(&mut self, value: &Value, depth: u8) -> Option<String> {
        let id = match value {
            Value::Number(colour) => return Some(fill(*colour)),
            Value::Reference(id) => *id,
            _ => return None,
        };
        if depth == 0 {
            return None;
        }
        for path in self.resources.files(id) {
            let Some(data) = self.file(&path) else {
                continue;
            };
            if is_picture(&data) {
                let kind = match data[0] {
                    0x89 => "png",
                    0xff => "jpeg",
                    _ => "webp",
                };
                return Some(format!(
                    "<image width=\"{SIDE}\" height=\"{SIDE}\" href=\"data:image/{kind};base64,{}\"/>",
                    BASE64_STANDARD.encode(&data)
                ));
            }
            if let Some(elements) = xml::elements(&data) {
                return self.elements(&elements, depth - 1);
            }
        }
        self.colour(id).map(fill)
    }

    fn elements(&mut self, elements: &[Element], depth: u8) -> Option<String> {
        let first = elements.first()?;
        let children = inside(elements, 0);
        match first.name.as_str() {
            "vector" => self.vector(first, children),
            "shape" => self.shape(children),
            // Its layers, one over another
            _ => {
                if let Some(drawable) = first.get(attr::DRAWABLE).or(first.get(attr::COLOR)) {
                    return self.drawable(drawable, depth);
                }
                if depth == 0 {
                    return None;
                }
                let mut drawn = String::new();
                for (index, child) in children.iter().enumerate() {
                    // The one of a single colour only counts on Android's own themes
                    if child.depth == first.depth + 1 && child.name != "monochrome" {
                        let layer = self.elements(&children[index..], depth - 1);
                        drawn.push_str(&layer.unwrap_or_default());
                    }
                }
                (!drawn.is_empty()).then_some(drawn)
            }
        }
    }

    fn shape(&mut self, children: &[Element]) -> Option<String> {
        let (at, child) = children
            .iter()
            .enumerate()
            .find(|(_, e)| e.name == "solid" || e.name == "gradient")?;
        if child.name == "gradient" {
            let (definition, paint) = self.gradient(child, inside(children, at), true)?;
            return Some(format!(
                "{definition}<rect width=\"{SIDE}\" height=\"{SIDE}\" fill=\"{paint}\"/>"
            ));
        }
        match child.get(attr::COLOR)? {
            Value::Number(colour) => Some(fill(*colour)),
            Value::Reference(id) => self.colour(*id).map(fill),
            _ => None,
        }
    }

    fn vector(&mut self, vector: &Element, children: &[Element]) -> Option<String> {
        let width = float(vector.get(attr::VIEWPORT_WIDTH)).filter(|n| *n > 0.0)?;
        let height = float(vector.get(attr::VIEWPORT_HEIGHT)).filter(|n| *n > 0.0)?;
        let tint = match vector.get(attr::TINT) {
            Some(Value::Number(colour)) => Some(*colour),
            Some(Value::Reference(id)) => self.colour(*id),
            _ => None,
        };
        let mut drawn = format!(
            "<svg width=\"{SIDE}\" height=\"{SIDE}\" viewBox=\"0 0 {width} {height}\" preserveAspectRatio=\"none\">"
        );
        let mut groups: Vec<u32> = Vec::new();
        for element in children {
            while groups.last().is_some_and(|depth| *depth >= element.depth) {
                groups.pop();
                drawn.push_str("</g>");
            }
            match element.name.as_str() {
                "group" => {
                    groups.push(element.depth);
                    drawn.push_str(&group(element));
                }
                "path" => drawn.push_str(&self.path(element, tint).unwrap_or_default()),
                _ => {}
            }
        }
        drawn.push_str(&"</g>".repeat(groups.len()));
        drawn.push_str("</svg>");
        Some(drawn)
    }

    fn path(&mut self, path: &Element, tint: Option<u32>) -> Option<String> {
        let data = match path.get(attr::PATH_DATA)? {
            Value::Text(data) => data.clone(),
            Value::Reference(id) => self.resources.text(&Value::Reference(*id))?,
            _ => return None,
        };
        if !is_path(&data) {
            return None;
        }
        let mut before = String::new();
        let mut style = String::new();
        for (name, colour, alpha) in [
            ("fill", attr::FILL_COLOR, attr::FILL_ALPHA),
            ("stroke", attr::STROKE_COLOR, attr::STROKE_ALPHA),
        ] {
            let alpha = float(path.get(alpha)).unwrap_or(1.0);
            let (definition, paint, opacity) = self
                .paint(path.get(colour), tint, alpha)
                .unwrap_or((String::new(), "none".into(), 1.0));
            before.push_str(&definition);
            let _ = write!(style, " {name}=\"{paint}\" {name}-opacity=\"{opacity}\"");
        }
        if let Some(width) = float(path.get(attr::STROKE_WIDTH)) {
            let _ = write!(style, " stroke-width=\"{width}\"");
        }
        for (name, id, values) in [
            (
                "stroke-linecap",
                attr::STROKE_LINE_CAP,
                ["butt", "round", "square"],
            ),
            (
                "stroke-linejoin",
                attr::STROKE_LINE_JOIN,
                ["miter", "round", "bevel"],
            ),
        ] {
            if let Some(Value::Number(value)) = path.get(id)
                && let Some(value) = values.get(*value as usize)
            {
                let _ = write!(style, " {name}=\"{value}\"");
            }
        }
        if path.get(attr::FILL_TYPE) == Some(&Value::Number(1)) {
            style.push_str(" fill-rule=\"evenodd\"");
        }
        Some(format!("{before}<path d=\"{data}\"{style}/>"))
    }

    /// What has to be defined before, the paint and its opacity.
    fn paint(
        &mut self,
        value: Option<&Value>,
        tint: Option<u32>,
        alpha: f32,
    ) -> Option<(String, String, f32)> {
        let colour = match value? {
            Value::Number(colour) => *colour,
            Value::Reference(id) => match self.colour(*id) {
                Some(colour) => colour,
                None => {
                    let elements = self.read(*id)?;
                    let first = elements.first()?;
                    if tint.is_none() && first.name == "gradient" {
                        let (definition, paint) =
                            self.gradient(first, inside(&elements, 0), false)?;
                        return Some((definition, paint, alpha));
                    }
                    BLACK
                }
            },
            _ => return None,
        };
        // The tint changes the colour, not what is transparent
        let colour = tint.map_or(colour, |tint| {
            let alpha = (tint >> 24) * (colour >> 24) / 255;
            alpha << 24 | tint & 0xff_ffff
        });
        let (paint, opacity) = rgb(colour, alpha);
        Some((String::new(), paint, opacity))
    }

    /// `shape`: of the background of a shape, which has an angle instead of points.
    fn gradient(
        &mut self,
        gradient: &Element,
        items: &[Element],
        shape: bool,
    ) -> Option<(String, String)> {
        let colour = |value: Option<&Value>| match value? {
            Value::Number(colour) => Some(*colour),
            Value::Reference(id) => self.colour(*id),
            _ => None,
        };
        let mut stops: Vec<(f32, u32)> = items
            .iter()
            .filter(|e| e.name == "item")
            .filter_map(|e| Some((float(e.get(attr::OFFSET))?, colour(e.get(attr::COLOR))?)))
            .collect();
        if stops.is_empty() {
            stops = [
                (0.0, attr::START_COLOR),
                (0.5, attr::CENTER_COLOR),
                (1.0, attr::END_COLOR),
            ]
            .into_iter()
            .filter_map(|(offset, id)| Some((offset, colour(gradient.get(id))?)))
            .collect();
        }
        let last = stops.last()?.1;
        let at = |id| float(gradient.get(id)).unwrap_or(0.0);
        let (kind, place) = match gradient.get(attr::TYPE) {
            None | Some(Value::Number(0)) if shape => {
                let (sin, cos) = at(attr::ANGLE).to_radians().sin_cos();
                let half = SIDE / 2.0;
                let (x, y) = (cos * half, -sin * half);
                (
                    "linearGradient",
                    format!(
                        "x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"",
                        half - x,
                        half - y,
                        half + x,
                        half + y
                    ),
                )
            }
            None | Some(Value::Number(0)) => (
                "linearGradient",
                format!(
                    "x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"",
                    at(attr::START_X),
                    at(attr::START_Y),
                    at(attr::END_X),
                    at(attr::END_Y)
                ),
            ),
            Some(Value::Number(1)) if !shape => (
                "radialGradient",
                format!(
                    "cx=\"{}\" cy=\"{}\" r=\"{}\"",
                    at(attr::CENTER_X),
                    at(attr::CENTER_Y),
                    at(attr::GRADIENT_RADIUS).max(0.0)
                ),
            ),
            _ => return Some((String::new(), rgb(last, 1.0).0)),
        };
        self.gradients += 1;
        let name = format!("g{}", self.gradients);
        let mut definition =
            format!("<{kind} id=\"{name}\" gradientUnits=\"userSpaceOnUse\" {place}>");
        for (offset, colour) in stops {
            let (colour, opacity) = rgb(colour, 1.0);
            let _ = write!(
                definition,
                "<stop offset=\"{offset}\" stop-color=\"{colour}\" stop-opacity=\"{opacity}\"/>"
            );
        }
        let _ = write!(definition, "</{kind}>");
        Some((definition, format!("url(#{name})")))
    }
}

fn fill(colour: u32) -> String {
    let (colour, opacity) = rgb(colour, 1.0);
    format!(
        "<rect width=\"{SIDE}\" height=\"{SIDE}\" fill=\"{colour}\" fill-opacity=\"{opacity}\"/>"
    )
}

fn group(group: &Element) -> String {
    let get = |id, default| float(group.get(id)).unwrap_or(default);
    let (x, y) = (get(attr::PIVOT_X, 0.0), get(attr::PIVOT_Y, 0.0));
    format!(
        "<g transform=\"translate({} {}) rotate({}) scale({} {}) translate({} {})\">",
        get(attr::TRANSLATE_X, 0.0) + x,
        get(attr::TRANSLATE_Y, 0.0) + y,
        get(attr::ROTATION, 0.0),
        get(attr::SCALE_X, 1.0),
        get(attr::SCALE_Y, 1.0),
        -x,
        -y
    )
}

#[cfg(test)]
mod tests {
    use super::super::xml::Attribute;
    use super::*;

    fn element(depth: u32, name: &str, attributes: &[(u32, Value)]) -> Element {
        Element {
            name: name.into(),
            depth,
            attributes: attributes
                .iter()
                .map(|(id, value)| Attribute {
                    id: *id,
                    name: String::new(),
                    value: value.clone(),
                })
                .collect(),
        }
    }

    #[test]
    fn a_vector_with_groups() {
        let resources = Resources { tables: Vec::new() };
        let mut drawing = Drawing::new(&resources, &mut []);
        let path = |data: &str| (attr::PATH_DATA, Value::Text(data.into()));
        let white = (attr::FILL_COLOR, Value::Number(0xffff_ffff));
        let elements = [
            element(
                0,
                "vector",
                &[
                    (attr::VIEWPORT_WIDTH, Value::Float(24.0)),
                    (attr::VIEWPORT_HEIGHT, Value::Float(24.0)),
                ],
            ),
            element(1, "group", &[(attr::ROTATION, Value::Float(45.0))]),
            element(2, "path", &[path("M1,1h2z"), white.clone()]),
            element(1, "path", &[path("M3,3h2z"), white.clone()]),
            // Never more than a path
            element(1, "path", &[path("\"/><script>"), white]),
        ];
        let svg = drawing.elements(&elements, 3).unwrap();
        assert!(svg.contains("rotate(45)"), "{svg}");
        assert!(svg.contains("#ffffff"), "{svg}");
        // The second path is out of the group
        assert!(svg.contains("</g><path d=\"M3,3h2z\""), "{svg}");
        assert_eq!(svg.matches("<g ").count(), svg.matches("</g>").count());
        assert!(!svg.contains("script"), "{svg}");
    }
}
