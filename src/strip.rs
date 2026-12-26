use crate::{brand::Brand, usage::Severity};
use rune::{ImageError, SvgRasterOptions, TrayIcon, svg_rgba_with_options};
use std::{fs, sync::Arc};

const FONT: &str = "/System/Library/Fonts/SFNS.ttf";
const HEIGHT: f32 = 17.0;
const LOGO: f32 = 13.0;
const DIGIT: f32 = 8.3;

pub struct Reading<'a> {
    pub title: &'a str,
    pub brand: Option<&'static Brand>,
    pub left: u8,
    pub severity: Severity,
    pub dim: bool,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn icons(readings: &[Reading], percentages: bool) -> Result<[TrayIcon; 2], ImageError> {
    let font: Option<Arc<[u8]>> = fs::read(FONT).ok().map(Arc::from);
    let draw = |dark| -> Result<TrayIcon, ImageError> {
        let (width, body) = if percentages && font.is_some() && !readings.is_empty() {
            numbers(readings, dark)
        } else {
            let (width, body) = levels(readings, dark, 0.15);
            let scale = HEIGHT / 16.0;
            (
                width * scale,
                format!(r#"<g transform="scale({scale})">{body}</g>"#),
            )
        };
        let (width, fill) = (width.ceil(), ink(dark));
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{HEIGHT}" viewBox="0 0 {width} {HEIGHT}" fill="{fill}">{body}</svg>"#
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
    };
    Ok([draw(false)?, draw(true)?])
}

fn ink(dark: bool) -> &'static str {
    if dark { "#fff" } else { "#000" }
}

fn numbers(readings: &[Reading], dark: bool) -> (f32, String) {
    let mut width = 0.0;
    let mut body = String::new();
    for (index, reading) in readings.iter().enumerate() {
        if index > 0 {
            width += 11.0;
        }
        let padding = if reading.severity == Severity::Fine {
            0.0
        } else {
            6.0
        };
        let start = width;
        width += padding;
        let on_dark = dark != (reading.severity == Severity::Out);
        let mut content = mark(reading, width, on_dark);
        width += LOGO + 4.0;
        for digit in reading.left.to_string().chars() {
            content += &glyph(digit, width + DIGIT / 2.0, 500);
            width += DIGIT;
        }
        width += padding;
        let pill = width - start;
        let shape = match reading.severity {
            Severity::Fine => String::new(),
            Severity::Short => format!(
                r#"<rect x="{}" y=".625" width="{}" height="15.75" rx="7.875" fill="none" stroke="{}" stroke-width="1.25"/>"#,
                start + 0.625,
                pill - 1.25,
                ink(dark),
            ),
            Severity::Out => {
                format!(r#"<rect x="{start}" width="{pill}" height="17" rx="8.5"/>"#)
            }
        };
        let fill = ink(on_dark);
        body += &dimmed(
            reading,
            &format!(r#"{shape}<g fill="{fill}">{content}</g>"#),
        );
    }
    (width, body)
}

fn dimmed(reading: &Reading, content: &str) -> String {
    let opacity = if reading.dim { 0.6 } else { 1.0 };
    format!(r#"<g opacity="{opacity}">{content}</g>"#)
}

fn mark(reading: &Reading, x: f32, dark: bool) -> String {
    match reading.brand {
        Some(brand) => {
            let color = brand.bar_color(dark).hex();
            brand.logo.body.replacen(
                "<svg",
                &format!(r#"<svg x="{x}" y="2" width="{LOGO}" height="{LOGO}" fill="{color}""#),
                1,
            )
        }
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

#[cfg(not(target_os = "macos"))]
pub fn tile(readings: &[Reading]) -> Result<TrayIcon, ImageError> {
    let (width, body) = levels(readings, true, 0.22);
    let scale = (16.0 / width).min(1.0);
    let x = (16.0 - width * scale) / 2.0 - 0.5;
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><rect width="16" height="16" rx="3.8" fill="#3d3d43"/><g transform="translate({x} 0) scale({scale} 1)">{body}</g></svg>"##
    );
    let raster = |size| svg_rgba_with_options(svg.as_bytes(), &SvgRasterOptions::new(size));
    let (w, h, pixels) = raster(16)?;
    [20, 24, 32, 40, 48]
        .into_iter()
        .try_fold(TrayIcon::rgba(w, h, pixels), |icon, size| {
            let (w, h, pixels) = raster(size)?;
            Ok(icon.with_rgba(w, h, pixels))
        })
}

fn levels(readings: &[Reading], dark: bool, track_opacity: f32) -> (f32, String) {
    let bars = if readings.is_empty() {
        3
    } else {
        readings.len()
    };
    let mut body = String::new();
    for index in 0..bars {
        let x = 2.5 + index as f32 * 4.0;
        let bar = |height: f32, fill: &str, opacity: f32| {
            let y = 13.0 - height;
            format!(
                r#"<rect x="{x}" y="{y}" width="3" height="{height}" rx=".8" fill="{fill}" opacity="{opacity}"/>"#
            )
        };
        let Some(reading) = readings.get(index) else {
            body += &bar(10.0, ink(dark), 0.35);
            continue;
        };
        let color = reading.severity.color(dark).hex();
        let track = match reading.severity {
            Severity::Out => bar(10.0, &color, 0.55),
            _ => bar(10.0, ink(dark), track_opacity),
        };
        let level = match reading.left {
            0 => String::new(),
            left => bar((f32::from(left) / 10.0).max(2.5), &color, 1.0),
        };
        body += &dimmed(reading, &(track + &level));
    }
    ((4 + 4 * bars) as f32, body)
}
