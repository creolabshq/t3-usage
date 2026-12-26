use crate::{brand::Brand, usage::Severity};
use rune::{ImageError, SvgRasterOptions, TrayIcon, svg_rgba_with_options};
use std::{fs, sync::Arc};

const FONT: &str = "/System/Library/Fonts/SFNS.ttf";
const HEIGHT: f32 = 17.0;
const LOGO: f32 = 13.0;
const DIGIT: f32 = 8.3;
const NEUTRAL: u32 = 0x757578;

pub struct Reading<'a> {
    pub title: &'a str,
    pub brand: Option<&'static Brand>,
    pub left: u8,
    pub severity: Severity,
    pub dim: bool,
}

pub fn icon(readings: &[Reading], percentages: bool) -> Result<TrayIcon, ImageError> {
    let font: Option<Arc<[u8]>> = fs::read(FONT).ok().map(Arc::from);
    let (width, body) = if percentages && font.is_some() && !readings.is_empty() {
        numbers(readings)
    } else {
        levels(readings)
    };
    let width = width.ceil();
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{HEIGHT}" viewBox="0 0 {width} {HEIGHT}">{body}</svg>"#
    );
    let raster = |scale: f32| {
        let options = SvgRasterOptions::new((width.max(HEIGHT) * scale) as u32);
        let options = font
            .iter()
            .cloned()
            .fold(options, SvgRasterOptions::font_bytes);
        svg_rgba_with_options(svg.as_bytes(), &options)
    };
    let (w, h, pixels) = raster(1.0)?;
    let (w2, h2, pixels2) = raster(2.0)?;
    Ok(TrayIcon::rgba(w, h, pixels)
        .with_rgba(w2, h2, pixels2)
        .point_size(width, HEIGHT))
}

fn numbers(readings: &[Reading]) -> (f32, String) {
    let mut width = 0.0;
    let mut body = String::new();
    for (index, reading) in readings.iter().enumerate() {
        if index > 0 {
            width += 11.0;
        }
        let number = reading.left.to_string();
        let padding = if reading.severity == Severity::Fine {
            0.0
        } else {
            6.0
        };
        let start = width;
        width += padding;
        let mut content = mark(reading, width);
        width += LOGO + 4.0;
        for digit in number.chars() {
            content += &glyph(digit, width + DIGIT / 2.0, 500);
            width += DIGIT;
        }
        width += padding;
        let pill = width - start;
        let segment = match reading.severity {
            Severity::Fine => content,
            Severity::Short => format!(
                r#"<rect x="{}" y=".625" width="{}" height="15.75" rx="7.875" fill="none" stroke="currentColor" stroke-width="1.25"/>{content}"#,
                start + 0.625,
                pill - 1.25,
            ),
            Severity::Out => format!(
                r#"<mask id="out{index}"><rect x="{start}" width="{pill}" height="17" fill="white"/><g fill="black">{content}</g></mask><rect x="{start}" width="{pill}" height="17" rx="8.5" mask="url(#out{index})"/>"#,
            ),
        };
        body += &tinted(Some(reading), &segment);
    }
    (width, body)
}

fn tinted(reading: Option<&Reading>, content: &str) -> String {
    let brand = reading.and_then(|reading| reading.brand);
    let color = brand.map_or(NEUTRAL, |brand| brand.bar);
    let dim = reading.is_some_and(|reading| reading.dim);
    let opacity = if dim { 0.6 } else { 1.0 };
    format!(r##"<g color="#{color:06x}" fill="currentColor" opacity="{opacity}">{content}</g>"##)
}

fn mark(reading: &Reading, x: f32) -> String {
    match reading.brand {
        Some(brand) => brand.logo.body.replacen(
            "<svg",
            &format!(r#"<svg x="{x}" y="2" width="{LOGO}" height="{LOGO}""#),
            1,
        ),
        None => {
            let initial = reading.title.chars().find(|c| c.is_alphanumeric());
            let initial = initial.unwrap_or('?');
            glyph(initial.to_ascii_uppercase(), x + LOGO / 2.0, 700)
        }
    }
}

fn glyph(character: char, center: f32, weight: u16) -> String {
    format!(
        r#"<text x="{center}" y="13.1" font-size="13" font-weight="{weight}" text-anchor="middle">{character}</text>"#
    )
}

fn levels(readings: &[Reading]) -> (f32, String) {
    let bars = if readings.is_empty() {
        3
    } else {
        readings.len()
    };
    let scale = HEIGHT / 16.0;
    let mut body = format!(r#"<g transform="scale({scale})">"#);
    for index in 0..bars {
        let x = 2.5 + index as f32 * 4.0;
        let reading = readings.get(index);
        let mut bar =
            format!(r#"<rect x="{x}" y="3" width="3" height="10" rx=".8" opacity=".35"/>"#);
        if let Some(reading) = reading.filter(|reading| reading.severity != Severity::Out) {
            let height = (f32::from(reading.left) / 10.0).max(2.5);
            let y = 13.0 - height;
            bar += &format!(r#"<rect x="{x}" y="{y}" width="3" height="{height}" rx=".8"/>"#);
        }
        body += &tinted(reading, &bar);
    }
    ((4 + 4 * bars) as f32 * scale, body + "</g>")
}
