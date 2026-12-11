use ab_glyph::{Font, FontVec, PxScale, ScaleFont, point};
use image::{Rgba, RgbaImage};

use crate::scene::{Align, Op, Rgb, Scene, PAPER};

pub fn scene_to_png<'a, F>(scene: &Scene, mut icon_pixels: F) -> Result<Vec<u8>, String>
where
    F: FnMut(&str) -> Option<(u32, u32, &'a [u8])>,
{
    let scale = 2.0f32;
    let w = (scene.width * scale).ceil().max(1.0) as u32;
    let h = (scene.height * scale).ceil().max(1.0) as u32;
    let mut img = RgbaImage::from_pixel(w, h, Rgba([PAPER.0, PAPER.1, PAPER.2, 255]));
    let font = load_font();
    for op in &scene.ops {
        match op {
            Op::Line { x1, y1, x2, y2, width, color } => {
                stroke_line(&mut img, *x1 * scale, *y1 * scale, *x2 * scale, *y2 * scale, (*width * scale).max(1.0), *color);
            }
            Op::Rect { x, y, w, h, fill, stroke } => {
                let x = *x * scale;
                let y = *y * scale;
                let w = *w * scale;
                let h = *h * scale;
                if let Some(c) = fill {
                    fill_rect(&mut img, x, y, w, h, *c);
                }
                if let Some(c) = stroke {
                    stroke_rect(&mut img, x, y, w, h, 1.4 * scale, *c);
                }
            }
            Op::Circle { x, y, r, fill, stroke } => {
                let (x, y, r) = (*x * scale, *y * scale, *r * scale);
                if let Some(c) = fill {
                    fill_circle(&mut img, x, y, r, *c);
                }
                if let Some(c) = stroke {
                    stroke_circle(&mut img, x, y, r, 1.4 * scale, *c);
                }
            }
            Op::Diamond { x, y, r, fill, stroke } => {
                let (x, y, r) = (*x * scale, *y * scale, *r * scale);
                if let Some(c) = fill {
                    fill_diamond(&mut img, x, y, r, *c);
                }
                if let Some(c) = stroke {
                    let t = 1.4 * scale;
                    stroke_line(&mut img, x, y - r, x + r, y, t, *c);
                    stroke_line(&mut img, x + r, y, x, y + r, t, *c);
                    stroke_line(&mut img, x, y + r, x - r, y, t, *c);
                    stroke_line(&mut img, x - r, y, x, y - r, t, *c);
                }
            }
            Op::Corner { x, y, r, round, fill } => {
                fill_corner(&mut img, *x * scale, *y * scale, *r * scale, *round, *fill);
            }
            Op::Text { x, y, size, text, align, color } => {
                if let Some(font) = &font {
                    draw_text(&mut img, font, text, *x * scale, *y * scale, *size * scale, *align, *color);
                }
            }
            Op::Icon { x, y, size: box_size, name } => {
                if let Some((iw, ih, px)) = icon_pixels(name) {
                    blit_icon(&mut img, px, iw, ih, *x * scale, *y * scale, *box_size * scale);
                }
            }
        }
    }
    let mut bytes = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut bytes);
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut cursor, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(bytes)
}

fn load_font() -> Option<FontVec> {
    let bytes = std::fs::read(r"C:\Windows\Fonts\simhei.ttf").ok()?;
    FontVec::try_from_vec(bytes).ok()
}

fn blit_icon(img: &mut RgbaImage, src: &[u8], sw: u32, sh: u32, cx: f32, cy: f32, size: f32) {
    let size_i = size.round().max(1.0) as i32;
    let x0 = (cx - size / 2.0).round() as i32;
    let y0 = (cy - size / 2.0).round() as i32;
    for dy in 0..size_i {
        for dx in 0..size_i {
            let sx = ((dx as f32 / size_i as f32) * sw as f32) as u32;
            let sy = ((dy as f32 / size_i as f32) * sh as f32) as u32;
            let sx = sx.min(sw.saturating_sub(1));
            let sy = sy.min(sh.saturating_sub(1));
            let i = ((sy * sw + sx) * 4) as usize;
            if i + 3 >= src.len() {
                continue;
            }
            let a = src[i + 3] as u16;
            if a == 0 {
                continue;
            }
            let x = x0 + dx;
            let y = y0 + dy;
            if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
                continue;
            }
            let dst = img.get_pixel(x as u32, y as u32).0;
            let inv = 255 - a;
            let mix = |s: u8, d: u8| (s as u16 + (d as u16 * inv) / 255).min(255) as u8;
            img.put_pixel(x as u32, y as u32, Rgba([mix(src[i], dst[0]), mix(src[i + 1], dst[1]), mix(src[i + 2], dst[2]), 255]));
        }
    }
}

fn put(img: &mut RgbaImage, x: i32, y: i32, c: Rgb) {
    if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
        return;
    }
    img.put_pixel(x as u32, y as u32, Rgba([c.0, c.1, c.2, 255]));
}

fn fill_rect(img: &mut RgbaImage, x: f32, y: f32, w: f32, h: f32, c: Rgb) {
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let x1 = (x + w).ceil() as i32;
    let y1 = (y + h).ceil() as i32;
    for yy in y0..y1 {
        for xx in x0..x1 {
            put(img, xx, yy, c);
        }
    }
}

fn stroke_rect(img: &mut RgbaImage, x: f32, y: f32, w: f32, h: f32, t: f32, color: Rgb) {
    stroke_line(img, x, y, x + w, y, t, color);
    stroke_line(img, x + w, y, x + w, y + h, t, color);
    stroke_line(img, x + w, y + h, x, y + h, t, color);
    stroke_line(img, x, y + h, x, y, t, color);
}

fn fill_circle(img: &mut RgbaImage, cx: f32, cy: f32, r: f32, c: Rgb) {
    let r2 = r * r;
    let x0 = (cx - r).floor() as i32;
    let y0 = (cy - r).floor() as i32;
    let x1 = (cx + r).ceil() as i32;
    let y1 = (cy + r).ceil() as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - cy;
            if dx * dx + dy * dy <= r2 {
                put(img, x, y, c);
            }
        }
    }
}

fn fill_corner(img: &mut RgbaImage, cx: f32, cy: f32, r: f32, round: bool, color: Rgb) {
    let x0 = cx.floor() as i32;
    let y0 = (cy - r).floor() as i32;
    let x1 = (cx + r).ceil() as i32;
    let y1 = cy.ceil() as i32;
    let r2 = r * r;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - cy;
            if dx < 0.0 || dy > 0.0 {
                continue;
            }
            if round && dx * dx + dy * dy > r2 {
                continue;
            }
            put(img, x, y, color);
        }
    }
}

fn stroke_circle(img: &mut RgbaImage, cx: f32, cy: f32, r: f32, t: f32, color: Rgb) {
    let outer = (r + t * 0.5) * (r + t * 0.5);
    let inner = (r - t * 0.5).max(0.0);
    let inner2 = inner * inner;
    let x0 = (cx - r - t).floor() as i32;
    let y0 = (cy - r - t).floor() as i32;
    let x1 = (cx + r + t).ceil() as i32;
    let y1 = (cy + r + t).ceil() as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - cy;
            let d = dx * dx + dy * dy;
            if d <= outer && d >= inner2 {
                put(img, x, y, color);
            }
        }
    }
}

fn fill_diamond(img: &mut RgbaImage, cx: f32, cy: f32, r: f32, c: Rgb) {
    let x0 = (cx - r).floor() as i32;
    let y0 = (cy - r).floor() as i32;
    let x1 = (cx + r).ceil() as i32;
    let y1 = (cy + r).ceil() as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let dx = (x as f32 + 0.5 - cx).abs();
            let dy = (y as f32 + 0.5 - cy).abs();
            if dx / r + dy / r <= 1.0 {
                put(img, x, y, c);
            }
        }
    }
}

fn stroke_line(img: &mut RgbaImage, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, color: Rgb) {
    let steps = ((x2 - x1).abs().max((y2 - y1).abs()) as i32).max(1);
    let r = width * 0.5;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let x = x1 + (x2 - x1) * t;
        let y = y1 + (y2 - y1) * t;
        fill_circle(img, x, y, r.max(0.6), color);
    }
}

fn draw_text(img: &mut RgbaImage, font: &FontVec, text: &str, x: f32, y: f32, size: f32, align: Align, color: Rgb) {
    let scale = PxScale::from(size.max(8.0));
    let scaled = font.as_scaled(scale);
    let width: f32 = text.chars().map(|ch| scaled.h_advance(scaled.glyph_id(ch))).sum();
    let mut pen_x = match align {
        Align::Center | Align::Middle => x - width / 2.0,
        Align::Left => x,
    };
    let pen_y = match align {
        Align::Middle => y + (scaled.ascent() - scaled.descent()) / 2.0,
        _ => y + scaled.ascent(),
    };
    for ch in text.chars() {
        let id = scaled.glyph_id(ch);
        let glyph = id.with_scale_and_position(scale, point(pen_x, pen_y));
        if let Some(outlined) = font.outline_glyph(glyph) {
            let bounds = outlined.px_bounds();
            outlined.draw(|dx, dy, cov| {
                if cov < 0.15 {
                    return;
                }
                put(img, bounds.min.x as i32 + dx as i32, bounds.min.y as i32 + dy as i32, color);
            });
        }
        pen_x += scaled.h_advance(id);
    }
}

pub fn scene_to_svg<'a, F>(scene: &Scene, mut icon_pixels: F) -> String
where
    F: FnMut(&str) -> Option<(u32, u32, &'a [u8])>,
{
    let mut out = format!(
        r##"<?xml version="1.0" encoding="UTF-8"?><svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><rect width="100%" height="100%" fill="#ffffff"/>"##,
        w = scene.width,
        h = scene.height
    );
    for op in &scene.ops {
        match op {
            Op::Line { x1, y1, x2, y2, width, color } => {
                out.push_str(&format!(
                    r#"<line x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}" stroke="{}" stroke-width="{width}" stroke-linecap="round"/>"#,
                    hex(*color)
                ));
            }
            Op::Rect { x, y, w, h, fill, stroke } => {
                out.push_str(&format!(
                    r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="{}" stroke="{}" stroke-width="1.4"/>"#,
                    paint(fill),
                    paint(stroke)
                ));
            }
            Op::Circle { x, y, r, fill, stroke } => {
                out.push_str(&format!(
                    r#"<circle cx="{x}" cy="{y}" r="{r}" fill="{}" stroke="{}" stroke-width="1.4"/>"#,
                    paint(fill),
                    paint(stroke)
                ));
            }
            Op::Diamond { x, y, r, fill, stroke } => {
                out.push_str(&format!(
                    r#"<polygon points="{},{} {},{} {},{} {},{}" fill="{}" stroke="{}" stroke-width="1.4"/>"#,
                    x,
                    y - r,
                    x + r,
                    y,
                    x,
                    y + r,
                    x - r,
                    y,
                    paint(fill),
                    paint(stroke)
                ));
            }
            Op::Corner { x, y, r, round, fill } => {
                if *round {
                    out.push_str(&format!(
                        r#"<path d="M {x},{y} L {},{y} A {r},{r} 0 0 0 {x},{} Z" fill="{}"/>"#,
                        x + r,
                        y - r,
                        hex(*fill)
                    ));
                } else {
                    out.push_str(&format!(r#"<rect x="{x}" y="{}" width="{r}" height="{r}" fill="{}"/>"#, y - r, hex(*fill)));
                }
            }
            Op::Text { x, y, size, text, align, color } => {
                let (anchor, baseline) = match align {
                    Align::Left => ("start", "text-before-edge"),
                    Align::Center => ("middle", "text-before-edge"),
                    Align::Middle => ("middle", "central"),
                };
                out.push_str(&format!(
                    r#"<text x="{x}" y="{y}" font-size="{size}" text-anchor="{anchor}" dominant-baseline="{baseline}" fill="{}" font-family="SimHei, sans-serif">{}</text>"#,
                    hex(*color),
                    xml_escape(text)
                ));
            }
            Op::Icon { x, y, size, name } => {
                if let Some((iw, ih, px)) = icon_pixels(name) {
                    if let Ok(png) = rgba_png(px, iw, ih) {
                        out.push_str(&format!(
                            r#"<image x="{}" y="{}" width="{size}" height="{size}" href="data:image/png;base64,{}"/>"#,
                            x - size / 2.0,
                            y - size / 2.0,
                            base64(&png)
                        ));
                    }
                }
            }
        }
    }
    out.push_str("</svg>");
    out
}

pub fn png_to_pdf(png: &[u8]) -> Result<Vec<u8>, String> {
    let img = image::load_from_memory(png).map_err(|e| e.to_string())?.to_rgb8();
    let (w, h) = img.dimensions();
    let rgb = img.into_raw();
    let mut stream = Vec::new();
    stream.extend(format!("q {w} 0 0 {h} 0 0 cm /Im Do Q\n").into_bytes());
    let content = stream;
    let mut image = Vec::new();
    image.extend(rgb);
    let objects = [
        format!("<< /Type /Catalog /Pages 2 0 R >>"),
        format!("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Contents 4 0 R /Resources << /XObject << /Im 5 0 R >> >> >>"),
        format!("<< /Length {} >>\nstream\n", content.len()),
        format!("<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Length {} >>\nstream\n", image.len()),
    ];
    let mut pdf = Vec::new();
    pdf.extend(b"%PDF-1.4\n");
    let mut offsets = Vec::new();
    offsets.push(pdf.len());
    pdf.extend(format!("1 0 obj\n{}\nendobj\n", objects[0]).into_bytes());
    offsets.push(pdf.len());
    pdf.extend(format!("2 0 obj\n{}\nendobj\n", objects[1]).into_bytes());
    offsets.push(pdf.len());
    pdf.extend(format!("3 0 obj\n{}\nendobj\n", objects[2]).into_bytes());
    offsets.push(pdf.len());
    pdf.extend(format!("4 0 obj\n{}", objects[3]).into_bytes());
    pdf.extend(&content);
    pdf.extend(b"\nendstream\nendobj\n");
    offsets.push(pdf.len());
    pdf.extend(format!("5 0 obj\n{}", objects[4]).into_bytes());
    pdf.extend(&image);
    pdf.extend(b"\nendstream\nendobj\n");
    let xref = pdf.len();
    pdf.extend(format!("xref\n0 6\n0000000000 65535 f \n").into_bytes());
    for off in offsets {
        pdf.extend(format!("{off:010} 00000 n \n").into_bytes());
    }
    pdf.extend(format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF").into_bytes());
    Ok(pdf)
}

fn paint(color: &Option<Rgb>) -> String {
    color.map(hex).unwrap_or_else(|| "none".into())
}

fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2)
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn rgba_png(px: &[u8], w: u32, h: u32) -> Result<Vec<u8>, String> {
    let img = RgbaImage::from_raw(w, h, px.to_vec()).ok_or("图标尺寸不对")?;
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(bytes)
}

fn base64(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let mut n = (chunk[0] as u32) << 16;
        if chunk.len() > 1 {
            n |= (chunk[1] as u32) << 8;
        }
        if chunk.len() > 2 {
            n |= chunk[2] as u32;
        }
        out.push(T[((n >> 18) & 63) as usize] as char);
        out.push(T[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { T[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[(n & 63) as usize] as char } else { '=' });
    }
    out
}
