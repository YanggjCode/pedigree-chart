use std::path::PathBuf;

use eframe::egui;

use crate::model::Lang;

pub struct Stamp {
    pub file: String,
    pub number: u32,
    pub tip_en: String,
    pub tip_zh: String,
    pub rgba: Vec<u8>,
    pub w: u32,
    pub h: u32,
    pub handle: egui::TextureHandle,
}

pub struct Library {
    pub stamps: Vec<Stamp>,
}

impl Library {
    pub fn get(&self, file: &str) -> Option<&Stamp> {
        self.stamps.iter().find(|s| s.file == file)
    }

}

pub fn load(ctx: &egui::Context) -> Library {
    let Some(dir) = palette_dir() else {
        return Library { stamps: Vec::new() };
    };
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".svg"))
        .collect();
    names.sort();
    let mut stamps = Vec::new();
    for name in names {
        let Ok(svg) = std::fs::read_to_string(dir.join(&name)) else { continue };
        let Some((w, h, rgba)) = rasterize(&svg) else { continue };
        let image = egui::ColorImage::from_rgba_premultiplied([w as usize, h as usize], &rgba);
        let handle = ctx.load_texture(&name, image, egui::TextureOptions::LINEAR);
        let stem = name.trim_end_matches(".svg");
        let label = stem.split_once('-').map(|(_, rest)| rest).unwrap_or(stem);
        stamps.push(Stamp {
            number: stem.split('-').next().unwrap_or("0").parse().unwrap_or(0),
            tip_en: translate(label),
            tip_zh: label.replace('-', " "),
            file: name,
            rgba,
            w,
            h,
            handle,
        });
    }
    Library { stamps }
}

fn palette_dir() -> Option<PathBuf> {
    let mut cands = vec![
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../icons/palette"),
        PathBuf::from(r"D:\softwarePackage\Family_pedigree\icons\palette"),
    ];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            cands.push(dir.join("icons/palette"));
            cands.push(dir.join("../icons/palette"));
            cands.push(dir.join("../../icons/palette"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        cands.push(cwd.join("icons/palette"));
        cands.push(cwd.join("../icons/palette"));
    }
    cands.into_iter().find(|p| p.is_dir())
}

fn rasterize(svg: &str) -> Option<(u32, u32, Vec<u8>)> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).ok()?;
    let size = 72u32;
    let mut pixmap = tiny_skia::Pixmap::new(size, size)?;
    let src = tree.size();
    let sx = size as f32 / src.width().max(1.0);
    let sy = size as f32 / src.height().max(1.0);
    resvg::render(&tree, tiny_skia::Transform::from_scale(sx, sy), &mut pixmap.as_mut());
    Some((size, size, pixmap.take()))
}

fn translate(label: &str) -> String {
    let mut text = label.to_string();
    const WORDS: &[(&str, &str)] = &[
        ("出生年与年龄", "birth year and age"),
        ("带生卒年", "birth and death"),
        ("上方标记", "mark above"),
        ("多色扇形", "colored sectors"),
        ("左右双色", "two colors"),
        ("左右分割", "left-right split"),
        ("十字分割", "cross split"),
        ("圆点箭头线", "dotted arrow"),
        ("黑色箭头线", "black arrow"),
        ("红色方框叉", "red boxed cross"),
        ("紫色密锯齿线", "purple dense zigzag"),
        ("紫色锯齿线", "purple zigzag"),
        ("紫色波浪线", "purple wave"),
        ("紫色细线", "purple thin line"),
        ("紫色实线", "purple solid"),
        ("红色锯齿线", "red zigzag"),
        ("红黑三线", "red-black triple"),
        ("红黑双线", "red-black double"),
        ("红色粗虚线", "red thick dash"),
        ("红色波浪线", "red wave"),
        ("红色点划线", "red dash-dot"),
        ("红色密虚线", "red dense dash"),
        ("红色密点线", "red dense dots"),
        ("绿色波浪线", "green wave"),
        ("绿色双圆连线", "green double circles"),
        ("绿色圆点连线", "green dotted link"),
        ("绿色双线", "green double line"),
        ("红色点线", "red dotted"),
        ("绿色实线", "green solid"),
        ("红色虚线", "red dashed"),
        ("房屋连线", "house link"),
        ("虚线内三角", "dashed inner triangle"),
        ("圆套方框", "circle around square"),
        ("方框套圆", "square around circle"),
        ("角标小圆", "corner dot"),
        ("左上点阵", "upper-left dots"),
        ("右下斜线", "lower-right hatch"),
        ("下半点阵", "lower dots"),
        ("下半斜线", "lower hatch"),
        ("左下竖线", "lower-left lines"),
        ("左半点阵", "left dots"),
        ("右半竖线", "right lines"),
        ("右下浅蓝", "lower-right pale blue"),
        ("右上浅蓝", "upper-right pale blue"),
        ("右下浅绿", "lower-right pale green"),
        ("右上红", "upper-right red"),
        ("右下绿", "lower-right green"),
        ("左下绿", "lower-left green"),
        ("左上蓝", "upper-left blue"),
        ("左上紫", "upper-left purple"),
        ("右上黄", "upper-right yellow"),
        ("左下蓝", "lower-left blue"),
        ("右上粉", "upper-right pink"),
        ("左下棕", "lower-left brown"),
        ("内三角", "inner triangle"),
        ("五边形", "pentagon"),
        ("双斜线", "double slash"),
        ("单斜线", "slash"),
        ("四色", "four colors"),
        ("四格", "four quadrants"),
        ("中心点", "center dot"),
        ("双标记", "two marks"),
        ("双侧", "both sides"),
        ("单侧", "one side"),
        ("两端", "both ends"),
        ("点线", "dotted"),
        ("虚线", "dashed"),
        ("实线", "solid"),
        ("横线", "line"),
        ("中点", "midpoint"),
        ("斜杠", "slash"),
        ("问号", "unknown"),
        ("角标", "corner mark"),
        ("三角形", "triangle"),
        ("菱形", "diamond"),
        ("圆形", "circle"),
        ("方框", "square"),
        ("小号", "small"),
        ("已故", "deceased"),
        ("带年龄", "with age"),
        ("男性", "male"),
        ("女性", "female"),
        ("双框", "double frame"),
        ("变体", "variant"),
    ];
    for (zh, en) in WORDS {
        text = text.replace(zh, en);
    }
    text.replace('-', " ")
}

pub fn tip<'a>(stamp: &'a Stamp, lang: Lang) -> &'a str {
    match lang {
        Lang::En => &stamp.tip_en,
        Lang::Zh => &stamp.tip_zh,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rasterizes_a_palette_icon() {
        let dir = palette_dir().expect("icons/palette");
        let svg = std::fs::read_to_string(dir.join("02-男性.svg")).unwrap();
        let (w, h, px) = rasterize(&svg).expect("svg");
        assert_eq!((w, h), (72, 72));
        assert!(px.chunks(4).any(|p| p[3] > 0 && p[0] < 40));
    }
}
