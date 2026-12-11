use std::collections::HashMap;

use crate::layout::{Layout, HALF, SYMBOL};
use crate::model::{AnnoKind, ChartStyle, Connector, Endpoint, Family, Lang, Person, Sex, Status};

#[derive(Clone, Copy)]
pub struct Rgb(pub u8, pub u8, pub u8);

pub const INK: Rgb = Rgb(30, 30, 30);
pub const PAPER: Rgb = Rgb(255, 255, 255);
pub const MALE_BLUE: Rgb = Rgb(0, 114, 198);
pub const FEMALE_RED: Rgb = Rgb(214, 39, 40);
pub const DIAB_GREEN: Rgb = Rgb(46, 160, 67);
pub const CARRIER_GRAY: Rgb = Rgb(128, 128, 128);

#[derive(Clone, Copy)]
pub enum Align {
    Center,
    Left,
    Middle,
}

pub enum Op {
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        width: f32,
        color: Rgb,
    },
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        fill: Option<Rgb>,
        stroke: Option<Rgb>,
    },
    Circle {
        x: f32,
        y: f32,
        r: f32,
        fill: Option<Rgb>,
        stroke: Option<Rgb>,
    },
    Diamond {
        x: f32,
        y: f32,
        r: f32,
        fill: Option<Rgb>,
        stroke: Option<Rgb>,
    },
    /// Top-right quadrant. `round` clips it to the circle; otherwise it fills the square's corner.
    Corner {
        x: f32,
        y: f32,
        r: f32,
        round: bool,
        fill: Rgb,
    },
    Text {
        x: f32,
        y: f32,
        size: f32,
        text: String,
        align: Align,
        color: Rgb,
    },
    Icon {
        x: f32,
        y: f32,
        size: f32,
        name: String,
    },
}

pub struct Scene {
    pub ops: Vec<Op>,
    pub width: f32,
    pub height: f32,
}

pub fn build_scene(fam: &Family, lay: &Layout, style: ChartStyle, lang: Lang) -> Scene {
    build_scene_placed(fam, lay, style, lang, true, &HashMap::new())
}

pub fn build_scene_placed(
    fam: &Family,
    lay: &Layout,
    style: ChartStyle,
    lang: Lang,
    legend: bool,
    extra: &HashMap<String, (f32, f32)>,
) -> Scene {
    let mut ops = Vec::new();
    for m in &lay.marriages {
        let Some(na) = lay.node(&m.a) else { continue };
        let Some(nb) = lay.node(&m.b) else { continue };
        let couple = fam.look_couple(&m.a, &m.b);
        let (left, right) = if na.x <= nb.x { (na, nb) } else { (nb, na) };
        ink(&mut ops, left.x + HALF, left.y, right.x - HALF, right.y, &couple);
        if m.children.is_empty() {
            continue;
        }
        let mid_x = (na.x + nb.x) / 2.0;
        let parent_y = na.y.max(nb.y);
        let kids: Vec<&crate::layout::Node> = m.children.iter().filter_map(|id| lay.node(id)).collect();
        if kids.is_empty() {
            continue;
        }
        let child_top = kids.iter().map(|n| n.y - HALF).fold(f32::MAX, f32::min);
        let bar_y = (parent_y + HALF + child_top) / 2.0;
        let mut left = kids.iter().map(|n| n.x).fold(f32::MAX, f32::min);
        let mut right = kids.iter().map(|n| n.x).fold(f32::MIN, f32::max);
        left = left.min(mid_x);
        right = right.max(mid_x);
        ink(&mut ops, mid_x, parent_y, mid_x, bar_y, &couple);
        if (right - left).abs() > 0.5 {
            ink(&mut ops, left, bar_y, right, bar_y, &couple);
        }
        let mut forked = Vec::new();
        for group in &fam.twins {
            let members: Vec<&&crate::layout::Node> = group.iter().filter_map(|id| kids.iter().find(|n| n.id == *id)).collect();
            if members.len() < 2 {
                continue;
            }
            let jx = members.iter().map(|n| n.x).sum::<f32>() / members.len() as f32;
            for n in &members {
                forked.push(n.id.clone());
                ink(&mut ops, jx, bar_y, n.x, n.y - HALF, &fam.look_child(&n.id));
            }
        }
        for c in &kids {
            if forked.iter().any(|id| id == &c.id) {
                continue;
            }
            ink(&mut ops, c.x, bar_y, c.x, c.y - HALF, &fam.look_child(&c.id));
        }
    }

    for p in &fam.people {
        let Some(n) = lay.node(&p.id) else { continue };
        draw_person(&mut ops, n.x, n.y, p, style);
    }

    for c in &fam.connectors {
        let Some(pts) = connector_poly(fam, lay, c, extra) else { continue };
        let style = if !c.style.is_empty() {
            c.style.clone()
        } else if c.dashed {
            "89-虚线.svg".to_string()
        } else {
            String::new()
        };
        for w in pts.windows(2) {
            ink(&mut ops, w[0].0, w[0].1, w[1].0, w[1].1, &style);
        }
    }

    for s in &fam.symbols {
        if s.icon.is_empty() {
            draw_anno(&mut ops, s.x, s.y, s.kind);
        } else {
            ops.push(Op::Icon { x: s.x, y: s.y, size: 44.0, name: s.icon.clone() });
        }
        if !s.text.is_empty() {
            text(&mut ops, s.x, s.y + HALF + 4.0, 13.0, s.text.clone(), Align::Center, INK);
        }
    }

    if legend {
        draw_legend(&mut ops, lay, style, fam, lang);
    }

    let (width, height) = bounds(&ops);
    Scene { ops, width, height }
}

/// Four pull-points around a block: left, right, top, bottom. They sit just outside the symbol.
pub(crate) fn ports(center: (f32, f32)) -> [(u8, (f32, f32)); 4] {
    let o = HALF + 14.0;
    [(1, (center.0 - o, center.1)), (2, (center.0 + o, center.1)), (3, (center.0, center.1 - o)), (4, (center.0, center.1 + o))]
}

pub(crate) fn connector_poly(fam: &Family, lay: &Layout, c: &Connector, extra: &HashMap<String, (f32, f32)>) -> Option<Vec<(f32, f32)>> {
    let a = endpoint(fam, lay, &c.from, extra)?;
    let b = endpoint(fam, lay, &c.to, extra)?;
    let from_free = is_free(&c.from);
    let to_free = is_free(&c.to);
    let am = if from_free { 0.0 } else { HALF };
    let bm = if to_free { 0.0 } else { HALF };
    let bar = c.bends.first().map(|p| p.1);
    if to_free && !from_free {
        return Some(elbow(a, am, c.from_side, b, 0.0, bar));
    }
    if from_free && !to_free {
        let mut pts = elbow(b, bm, c.to_side, a, 0.0, bar);
        pts.reverse();
        return Some(pts);
    }
    Some(elbow(a, am, c.from_side, b, bm, bar))
}

fn is_free(ep: &Endpoint) -> bool {
    matches!(ep, Endpoint::Point(_, _) | Endpoint::Couple(_, _))
}

/// Same row: one horizontal line. Same column: one vertical line.
/// Otherwise the pedigree drop: down, across on one bar, then down. Side 1 or 2 keeps a single sideways turn.
pub(crate) fn ortho_route(a: (f32, f32), a_side: u8, b: (f32, f32), _b_side: u8) -> Vec<(f32, f32)> {
    elbow(a, HALF, a_side, b, HALF, None)
}

/// Same rule, ending on a free point instead of a symbol.
pub(crate) fn ortho_to_point(a: (f32, f32), a_side: u8, p: (f32, f32)) -> Vec<(f32, f32)> {
    elbow(a, HALF, a_side, p, 0.0, None)
}

fn elbow(a: (f32, f32), a_margin: f32, a_side: u8, b: (f32, f32), b_margin: f32, bar: Option<f32>) -> Vec<(f32, f32)> {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    if dx.abs() <= 4.0 && dy.abs() <= 4.0 {
        return vec![a, b];
    }
    if dx.abs() <= 4.0 {
        let (top, bot, top_m, bot_m) = if a.1 <= b.1 { (a, b, a_margin, b_margin) } else { (b, a, b_margin, a_margin) };
        return vec![(top.0, top.1 + top_m), (bot.0, bot.1 - bot_m)];
    }
    if dy.abs() <= 4.0 {
        let (left, right, left_m, right_m) = if a.0 <= b.0 { (a, b, a_margin, b_margin) } else { (b, a, b_margin, a_margin) };
        return vec![(left.0 + left_m, left.1), (right.0 - right_m, right.1)];
    }
    if !matches!(a_side, 1 | 2) {
        let (top, bot, top_m, bot_m) = if a.1 <= b.1 { (a, b, a_margin, b_margin) } else { (b, a, b_margin, a_margin) };
        let top_y = top.1 + top_m;
        let bot_y = bot.1 - bot_m;
        let span = bot_y - top_y;
        let bar_y = if span > 16.0 {
            bar.unwrap_or((top_y + bot_y) / 2.0).clamp(top_y + 6.0, bot_y - 6.0)
        } else {
            (top_y + bot_y) / 2.0
        };
        let mut pts = vec![(top.0, top_y), (top.0, bar_y), (bot.0, bar_y), (bot.0, bot_y)];
        compact(&mut pts);
        return pts;
    }
    let start = if dx >= 0.0 { (a.0 + a_margin, a.1) } else { (a.0 - a_margin, a.1) };
    let end = if dy >= 0.0 { (b.0, b.1 - b_margin) } else { (b.0, b.1 + b_margin) };
    let mut pts = vec![start, (end.0, start.1), end];
    compact(&mut pts);
    pts
}

fn compact(pts: &mut Vec<(f32, f32)>) {
    let mut i = 1;
    while i < pts.len() {
        if (pts[i].0 - pts[i - 1].0).hypot(pts[i].1 - pts[i - 1].1) < 0.8 {
            pts.remove(i);
        } else {
            i += 1;
        }
    }
    let mut i = 1;
    while i + 1 < pts.len() {
        let a = pts[i - 1];
        let b = pts[i];
        let c = pts[i + 1];
        let same_x = (a.0 - b.0).abs() < 0.8 && (b.0 - c.0).abs() < 0.8;
        let same_y = (a.1 - b.1).abs() < 0.8 && (b.1 - c.1).abs() < 0.8;
        if same_x || same_y {
            pts.remove(i);
        } else {
            i += 1;
        }
    }
}

pub(crate) fn endpoint(fam: &Family, lay: &Layout, ep: &Endpoint, extra: &HashMap<String, (f32, f32)>) -> Option<(f32, f32)> {
    match ep {
        Endpoint::Person(id) => lay.node(id).map(|n| (n.x, n.y)).or_else(|| extra.get(id).copied()),
        Endpoint::Symbol(id) => fam.symbols.iter().find(|s| s.id == *id).map(|s| (s.x, s.y)),
        Endpoint::Point(x, y) => Some((*x, *y)),
        Endpoint::Couple(a, b) => {
            let na = lay.node(a).map(|n| (n.x, n.y)).or_else(|| extra.get(a).copied())?;
            let nb = lay.node(b).map(|n| (n.x, n.y)).or_else(|| extra.get(b).copied())?;
            Some(((na.0 + nb.0) / 2.0, (na.1 + nb.1) / 2.0))
        }
    }
}

fn draw_person(ops: &mut Vec<Op>, x: f32, y: f32, p: &Person, style: ChartStyle) {
    if !p.icon.is_empty() {
        ops.push(Op::Icon { x, y, size: SYMBOL, name: p.icon.clone() });
        let label = if p.name.is_empty() { p.id.clone() } else { p.name.clone() };
        if !label.is_empty() {
            text(ops, x, y + HALF + 6.0, 13.0, label, Align::Center, INK);
        }
        return;
    }
    match style {
        ChartStyle::BlackWhite => {
            let filled = p.status == Status::Affected;
            shape(ops, p.sex, x, y, filled, false, false, INK);
            if p.deceased {
                slash(ops, x, y);
            }
        }
        ChartStyle::Numbered => {
            match p.status {
                Status::Unaffected => shape(ops, p.sex, x, y, false, false, false, INK),
                Status::Affected => shape(ops, p.sex, x, y, true, false, false, INK),
                Status::Carrier => shape(ops, p.sex, x, y, false, true, false, INK),
                Status::Unknown => shape(ops, p.sex, x, y, false, false, true, INK),
            }
            let label = if p.name.is_empty() { p.id.clone() } else { p.name.clone() };
            if !label.is_empty() {
                text(ops, x, y + HALF + 4.0, 13.0, label, Align::Center, INK);
            }
        }
        ChartStyle::SexColored => {
            let affected = p.status == Status::Affected;
            let (fill, stroke) = match p.sex {
                Sex::Male => {
                    if affected {
                        (Some(MALE_BLUE), MALE_BLUE)
                    } else {
                        (Some(PAPER), MALE_BLUE)
                    }
                }
                Sex::Female => {
                    if affected {
                        (Some(FEMALE_RED), FEMALE_RED)
                    } else {
                        (Some(PAPER), FEMALE_RED)
                    }
                }
                Sex::Unknown => (Some(PAPER), INK),
            };
            shape_fill(ops, p.sex, x, y, fill, Some(stroke));
            if p.sex == Sex::Unknown && !p.name.is_empty() {
                text(ops, x, y, 14.0, p.name.clone(), Align::Middle, INK);
            }
        }
        ChartStyle::Diabetes => {
            shape_fill(ops, p.sex, x, y, Some(PAPER), None);
            if p.status == Status::Affected {
                ops.push(Op::Corner {
                    x,
                    y,
                    r: HALF,
                    round: p.sex == Sex::Female,
                    fill: DIAB_GREEN,
                });
            }
            shape_fill(ops, p.sex, x, y, None, Some(INK));
            if p.status == Status::Carrier {
                ops.push(Op::Circle {
                    x,
                    y,
                    r: 4.0,
                    fill: Some(CARRIER_GRAY),
                    stroke: None,
                });
            }
            if p.status == Status::Unknown {
                text(ops, x, y, 16.0, "?".into(), Align::Middle, INK);
            }
        }
    }
    if !matches!(style, ChartStyle::Numbered) && !(style == ChartStyle::SexColored && p.sex == Sex::Unknown) && !p.name.is_empty() {
        text(ops, x, y + HALF + 4.0, 13.0, p.name.clone(), Align::Center, INK);
    }
}

fn draw_anno(ops: &mut Vec<Op>, x: f32, y: f32, kind: AnnoKind) {
    match kind {
        AnnoKind::Square => shape(ops, Sex::Male, x, y, false, false, false, INK),
        AnnoKind::Circle => shape(ops, Sex::Female, x, y, false, false, false, INK),
        AnnoKind::Diamond => shape(ops, Sex::Unknown, x, y, false, false, false, INK),
        AnnoKind::SquareFilled => shape(ops, Sex::Male, x, y, true, false, false, INK),
        AnnoKind::CircleFilled => shape(ops, Sex::Female, x, y, true, false, false, INK),
        AnnoKind::SquareHatch => shape(ops, Sex::Male, x, y, false, true, false, INK),
        AnnoKind::CircleHatch => shape(ops, Sex::Female, x, y, false, true, false, INK),
        AnnoKind::SquareUnknown => shape(ops, Sex::Male, x, y, false, false, true, INK),
        AnnoKind::CircleUnknown => shape(ops, Sex::Female, x, y, false, false, true, INK),
        AnnoKind::SquareDeceased => {
            shape(ops, Sex::Male, x, y, false, false, false, INK);
            slash(ops, x, y);
        }
        AnnoKind::CircleDeceased => {
            shape(ops, Sex::Female, x, y, false, false, false, INK);
            slash(ops, x, y);
        }
    }
}

fn shape(ops: &mut Vec<Op>, sex: Sex, x: f32, y: f32, filled: bool, hatch: bool, unknown: bool, stroke: Rgb) {
    let fill = if filled { Some(stroke) } else { Some(PAPER) };
    shape_fill(ops, sex, x, y, fill, Some(stroke));
    if hatch {
        match sex {
            Sex::Male => hatch_rect(ops, x - HALF, y - HALF, SYMBOL, SYMBOL),
            Sex::Female => hatch_circle(ops, x, y, HALF),
            Sex::Unknown => {}
        }
    }
    if unknown {
        text(ops, x, y - 8.0, 16.0, "?".into(), Align::Center, INK);
    }
}

fn shape_fill(ops: &mut Vec<Op>, sex: Sex, x: f32, y: f32, fill: Option<Rgb>, stroke: Option<Rgb>) {
    match sex {
        Sex::Male => ops.push(Op::Rect { x: x - HALF, y: y - HALF, w: SYMBOL, h: SYMBOL, fill, stroke }),
        Sex::Female => ops.push(Op::Circle { x, y, r: HALF, fill, stroke }),
        Sex::Unknown => ops.push(Op::Diamond { x, y, r: HALF, fill, stroke }),
    }
}

fn text(ops: &mut Vec<Op>, x: f32, y: f32, size: f32, label: String, align: Align, color: Rgb) {
    ops.push(Op::Text { x, y, size, text: label, align, color });
}

fn slash(ops: &mut Vec<Op>, x: f32, y: f32) {
    line(ops, x - HALF - 4.0, y + HALF + 4.0, x + HALF + 4.0, y - HALF - 4.0, false);
}

fn hatch_rect(ops: &mut Vec<Op>, x: f32, y: f32, w: f32, h: f32) {
    let mut d = -h;
    while d < w {
        let x1 = (x + d).clamp(x, x + w);
        let y1 = if d < 0.0 { y - d } else { y };
        let x2 = (x + d + h).clamp(x, x + w);
        let y2 = if d + h > w { y + h - (d + h - w) } else { y + h };
        if (x2 - x1).abs() > 1.0 {
            ops.push(Op::Line { x1, y1, x2, y2, width: 1.0, color: INK });
        }
        d += 5.0;
    }
}

fn hatch_circle(ops: &mut Vec<Op>, cx: f32, cy: f32, r: f32) {
    let mut d = -r * 2.0;
    while d < r * 2.0 {
        let x1 = cx - r;
        let y1 = cy + d;
        let x2 = cx + r;
        let y2 = cy + d - 2.0 * r;
        if let Some((a, b)) = clip_segment_circle(x1, y1, x2, y2, cx, cy, r - 1.0) {
            ops.push(Op::Line { x1: a.0, y1: a.1, x2: b.0, y2: b.1, width: 1.0, color: INK });
        }
        d += 5.0;
    }
}

fn clip_segment_circle(x1: f32, y1: f32, x2: f32, y2: f32, cx: f32, cy: f32, r: f32) -> Option<((f32, f32), (f32, f32))> {
    let dx = x2 - x1;
    let dy = y2 - y1;
    let fx = x1 - cx;
    let fy = y1 - cy;
    let a = dx * dx + dy * dy;
    if a < 0.001 {
        return None;
    }
    let b = 2.0 * (fx * dx + fy * dy);
    let c = fx * fx + fy * fy - r * r;
    let disc = b * b - 4.0 * a * c;
    if disc < 0.0 {
        return None;
    }
    let s = disc.sqrt();
    let t1 = ((-b - s) / (2.0 * a)).clamp(0.0, 1.0);
    let t2 = ((-b + s) / (2.0 * a)).clamp(0.0, 1.0);
    if (t2 - t1).abs() < 0.02 {
        return None;
    }
    Some(((x1 + dx * t1, y1 + dy * t1), (x1 + dx * t2, y1 + dy * t2)))
}

fn line(ops: &mut Vec<Op>, x1: f32, y1: f32, x2: f32, y2: f32, dashed: bool) {
    ink(ops, x1, y1, x2, y2, if dashed { "89-虚线.svg" } else { "" });
}

#[derive(Clone, Copy)]
enum Mid {
    None,
    Dot,
    Slash,
    TwoSlash,
    Circle,
    TwoCircle,
    Box,
    Ticks,
}

struct Stroke {
    color: Rgb,
    width: f32,
    dash: f32,
    gap: f32,
    rails: i32,
    wave: f32,
    zig: f32,
    arrow: bool,
    mid: Mid,
}

fn ink(ops: &mut Vec<Op>, x1: f32, y1: f32, x2: f32, y2: f32, file: &str) {
    let stroke = stroke_for(file);
    let dx = x2 - x1;
    let dy = y2 - y1;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1.0 {
        return;
    }
    let ux = dx / len;
    let uy = dy / len;
    let nx = -uy;
    let ny = ux;
    let rails = stroke.rails.max(1);
    for i in 0..rails {
        let off = (i as f32 - (rails - 1) as f32 / 2.0) * 3.6;
        trace(ops, x1 + nx * off, y1 + ny * off, ux, uy, len, &stroke);
    }
    let mx = (x1 + x2) / 2.0;
    let my = (y1 + y2) / 2.0;
    match stroke.mid {
        Mid::None => {}
        Mid::Dot => ops.push(Op::Circle { x: mx, y: my, r: 2.6, fill: Some(stroke.color), stroke: None }),
        Mid::Slash => slash_at(ops, mx, my, ux, uy, 11.0, stroke.color),
        Mid::TwoSlash => {
            slash_at(ops, mx - ux * 6.0, my - uy * 6.0, ux, uy, 11.0, stroke.color);
            slash_at(ops, mx + ux * 6.0, my + uy * 6.0, ux, uy, 11.0, stroke.color);
        }
        Mid::Circle => ops.push(Op::Circle { x: mx, y: my, r: 4.5, fill: Some(PAPER), stroke: Some(stroke.color) }),
        Mid::TwoCircle => {
            ops.push(Op::Circle { x: mx - ux * 6.0, y: my - uy * 6.0, r: 3.4, fill: Some(PAPER), stroke: Some(stroke.color) });
            ops.push(Op::Circle { x: mx + ux * 6.0, y: my + uy * 6.0, r: 3.4, fill: Some(PAPER), stroke: Some(stroke.color) });
        }
        Mid::Box => {
            ops.push(Op::Rect { x: mx - 5.0, y: my - 5.0, w: 10.0, h: 10.0, fill: Some(PAPER), stroke: Some(stroke.color) });
            slash_at(ops, mx, my, ux, uy, 8.0, stroke.color);
            slash_at(ops, mx, my, uy, -ux, 8.0, stroke.color);
        }
        Mid::Ticks => {
            tick(ops, x1 + ux * len * 0.12, y1 + uy * len * 0.12, nx, ny, stroke.color);
            tick(ops, x1 + ux * len * 0.88, y1 + uy * len * 0.88, nx, ny, stroke.color);
        }
    }
    if stroke.arrow {
        let tip_x = x2;
        let tip_y = y2;
        let back = 16.0;
        let side = 7.0;
        ops.push(Op::Line {
            x1: tip_x,
            y1: tip_y,
            x2: tip_x - ux * back + nx * side,
            y2: tip_y - uy * back + ny * side,
            width: stroke.width,
            color: stroke.color,
        });
        ops.push(Op::Line {
            x1: tip_x,
            y1: tip_y,
            x2: tip_x - ux * back - nx * side,
            y2: tip_y - uy * back - ny * side,
            width: stroke.width,
            color: stroke.color,
        });
    }
}

fn slash_at(ops: &mut Vec<Op>, x: f32, y: f32, ux: f32, uy: f32, len: f32, color: Rgb) {
    let sx = (ux + uy) * 0.7;
    let sy = (uy - ux) * 0.7;
    let norm = (sx * sx + sy * sy).sqrt().max(0.01);
    let sx = sx / norm;
    let sy = sy / norm;
    ops.push(Op::Line { x1: x - sx * len, y1: y - sy * len, x2: x + sx * len, y2: y + sy * len, width: 1.4, color });
}

fn tick(ops: &mut Vec<Op>, x: f32, y: f32, nx: f32, ny: f32, color: Rgb) {
    ops.push(Op::Line { x1: x - nx * 6.0, y1: y - ny * 6.0, x2: x + nx * 6.0, y2: y + ny * 6.0, width: 1.4, color });
}

fn trace(ops: &mut Vec<Op>, x: f32, y: f32, ux: f32, uy: f32, len: f32, stroke: &Stroke) {
    let step = 4.0;
    let mut t = 0.0;
    let mut drawing = true;
    let mut drawn = 0.0;
    while t < len - 0.5 {
        let t2 = (t + step).min(len);
        if drawing {
            let (x1, y1) = along(x, y, ux, uy, t, stroke);
            let (x2, y2) = along(x, y, ux, uy, t2, stroke);
            ops.push(Op::Line { x1, y1, x2, y2, width: stroke.width, color: stroke.color });
        }
        t = t2;
        drawn += step;
        if stroke.dash > 0.0 {
            let limit = if drawing { stroke.dash } else { stroke.gap };
            if drawn >= limit {
                drawing = !drawing;
                drawn = 0.0;
            }
        }
    }
}

fn along(x: f32, y: f32, ux: f32, uy: f32, t: f32, stroke: &Stroke) -> (f32, f32) {
    let nx = -uy;
    let ny = ux;
    let off = if stroke.wave > 0.0 {
        (t / 14.0).sin() * stroke.wave
    } else if stroke.zig > 0.0 {
        let phase = (t / stroke.zig).fract();
        (if phase < 0.5 { phase } else { 1.0 - phase } * 2.0 - 1.0) * 4.5
    } else {
        0.0
    };
    (x + ux * t + nx * off, y + uy * t + ny * off)
}

fn stroke_for(file: &str) -> Stroke {
    let n: u32 = file.split(['-', '.']).next().unwrap_or("0").parse().unwrap_or(0);
    let red = Rgb(214, 39, 40);
    let green = Rgb(46, 160, 67);
    let purple = Rgb(128, 0, 160);
    let mut s = Stroke { color: INK, width: 1.6, dash: 0.0, gap: 0.0, rails: 1, wave: 0.0, zig: 0.0, arrow: false, mid: Mid::None };
    match n {
        85 => { s.dash = 1.6; s.gap = 4.0; }
        86 => s.mid = Mid::Dot,
        87 => s.mid = Mid::Slash,
        88 => s.mid = Mid::TwoSlash,
        89 => { s.dash = 7.0; s.gap = 5.0; }
        90 => s.mid = Mid::Ticks,
        93 => s.rails = 2,
        94 => { s.color = red; s.dash = 7.0; s.gap = 5.0; }
        95 => s.color = green,
        96 => { s.color = red; s.dash = 1.6; s.gap = 4.0; }
        97 => { s.color = green; s.mid = Mid::Circle; }
        98 => { s.color = green; s.mid = Mid::TwoCircle; }
        99 => { s.color = green; s.rails = 2; }
        100 => { s.color = green; s.wave = 3.5; }
        101 => { s.color = red; s.dash = 1.2; s.gap = 2.4; }
        102 => { s.color = red; s.dash = 3.0; s.gap = 2.2; }
        103 => { s.color = red; s.dash = 8.0; s.gap = 3.0; }
        104 => { s.color = red; s.wave = 3.5; }
        105 => { s.color = red; s.width = 3.2; s.dash = 8.0; s.gap = 5.0; }
        106 => { s.color = red; s.rails = 2; }
        107 => { s.color = red; s.rails = 3; }
        108 => { s.color = red; s.zig = 12.0; }
        109 => { s.color = purple; s.wave = 3.5; }
        110 => { s.color = purple; s.zig = 12.0; }
        111 => s.color = purple,
        112 => { s.color = purple; s.zig = 6.0; }
        113 => { s.color = purple; s.width = 1.0; }
        114 => s.color = red,
        115 => { s.color = red; s.mid = Mid::Box; }
        116 => s.arrow = true,
        117 => { s.dash = 1.6; s.gap = 4.0; s.arrow = true; }
        _ => {}
    }
    s
}

fn draw_legend(ops: &mut Vec<Op>, lay: &Layout, style: ChartStyle, fam: &Family, lang: Lang) {
    let mut bottom = lay.nodes.iter().map(|n| n.y).fold(80.0f32, f32::max);
    bottom = bottom.max(fam.symbols.iter().map(|s| s.y).fold(0.0, f32::max));
    let y0 = bottom + 78.0;
    let x0 = 70.0;
    match style {
        ChartStyle::BlackWhite => {
            let items: &[(_, _, _, &str)] = match lang {
                Lang::Zh => &[
                    (Sex::Male, false, false, "男"),
                    (Sex::Female, false, false, "女"),
                    (Sex::Male, true, false, "患病男"),
                    (Sex::Female, true, false, "患病女"),
                    (Sex::Male, false, true, "已故男"),
                    (Sex::Female, false, true, "已故女"),
                ],
                Lang::En => &[
                    (Sex::Male, false, false, "Male"),
                    (Sex::Female, false, false, "Female"),
                    (Sex::Male, true, false, "Affected male"),
                    (Sex::Female, true, false, "Affected female"),
                    (Sex::Male, false, true, "Deceased male"),
                    (Sex::Female, false, true, "Deceased female"),
                ],
            };
            let col_w = if lang == Lang::En { 210.0 } else { 150.0 };
            for (i, (sex, filled, dead, label)) in items.iter().enumerate() {
                let col = i % 3;
                let row = i / 3;
                let x = x0 + col as f32 * col_w;
                let y = y0 + row as f32 * 46.0;
                shape(ops, *sex, x, y, *filled, false, false, INK);
                if *dead {
                    slash(ops, x, y);
                }
                text(ops, x + HALF + 8.0, y - 8.0, 14.0, (*label).into(), Align::Left, INK);
            }
        }
        ChartStyle::Numbered => {
            let items: &[(_, &str)] = match lang {
                Lang::Zh => &[
                    (Status::Unaffected, "未患病"),
                    (Status::Affected, "患病"),
                    (Status::Carrier, "携带"),
                    (Status::Unknown, "未知"),
                ],
                Lang::En => &[
                    (Status::Unaffected, "Unaffected"),
                    (Status::Affected, "Affected"),
                    (Status::Carrier, "Carrier"),
                    (Status::Unknown, "Unknown"),
                ],
            };
            let step = if lang == Lang::En { 220.0 } else { 170.0 };
            for (i, (status, label)) in items.iter().enumerate() {
                let x = x0 + i as f32 * step;
                let y = y0;
                let dummy = Person {
                    id: String::new(),
                    father: None,
                    mother: None,
                    sex: Sex::Female,
                    status: *status,
                    deceased: false,
                    name: String::new(),
                    icon: String::new(),
                };
                draw_person(ops, x, y, &dummy, ChartStyle::Numbered);
                let dummy_m = Person { sex: Sex::Male, ..dummy };
                draw_person(ops, x + 42.0, y, &dummy_m, ChartStyle::Numbered);
                text(ops, x + 70.0, y - 8.0, 14.0, (*label).into(), Align::Left, INK);
            }
        }
        ChartStyle::SexColored => {
            let items: &[(_, bool, &str, &str)] = &[
                (Sex::Male, false, "Male", "男"),
                (Sex::Female, false, "Female", "女"),
                (Sex::Male, true, "Affected male", "患病男"),
                (Sex::Female, true, "Affected female", "患病女"),
            ];
            let col_w = if lang == Lang::En { 180.0 } else { 140.0 };
            for (i, (sex, affected, en, zh)) in items.iter().enumerate() {
                let x = x0 + i as f32 * col_w;
                let person = Person {
                    id: String::new(),
                    father: None,
                    mother: None,
                    sex: *sex,
                    status: if *affected { Status::Affected } else { Status::Unaffected },
                    deceased: false,
                    name: String::new(),
                    icon: String::new(),
                };
                draw_person(ops, x, y0, &person, ChartStyle::SexColored);
                let label = if lang == Lang::Zh { *zh } else { *en };
                text(ops, x + HALF + 8.0, y0 - 8.0, 14.0, label.into(), Align::Left, INK);
            }
            let diamond = Person {
                id: String::new(),
                father: None,
                mother: None,
                sex: Sex::Unknown,
                status: Status::Unaffected,
                deceased: false,
                name: "3".into(),
                icon: String::new(),
            };
            let x = x0;
            let y = y0 + 52.0;
            draw_person(ops, x, y, &diamond, ChartStyle::SexColored);
            text(
                ops,
                x + HALF + 8.0,
                y - 8.0,
                14.0,
                if lang == Lang::Zh { "多人".into() } else { "Several people".into() },
                Align::Left,
                INK,
            );
        }
        ChartStyle::Diabetes => {
            let items: &[(_, &str, &str)] = &[
                (Status::Unaffected, "Unaffected", "未患病"),
                (Status::Affected, "Affected", "患病"),
                (Status::Carrier, "Carrier", "携带"),
            ];
            let step = if lang == Lang::En { 220.0 } else { 170.0 };
            for (i, (status, en, zh)) in items.iter().enumerate() {
                let x = x0 + i as f32 * step;
                let female = Person {
                    id: String::new(),
                    father: None,
                    mother: None,
                    sex: Sex::Female,
                    status: *status,
                    deceased: false,
                    name: String::new(),
                    icon: String::new(),
                };
                draw_person(ops, x, y0, &female, ChartStyle::Diabetes);
                let male = Person { sex: Sex::Male, ..female };
                draw_person(ops, x + 42.0, y0, &male, ChartStyle::Diabetes);
                let label = if lang == Lang::Zh { *zh } else { *en };
                text(ops, x + 70.0, y0 - 8.0, 14.0, label.into(), Align::Left, INK);
            }
        }
    }
}

fn bounds(ops: &[Op]) -> (f32, f32) {
    let mut max_x = 400.0f32;
    let mut max_y = 300.0f32;
    for op in ops {
        match op {
            Op::Line { x1, y1, x2, y2, .. } => {
                max_x = max_x.max(x1 + 20.0).max(x2 + 20.0);
                max_y = max_y.max(y1 + 20.0).max(y2 + 20.0);
            }
            Op::Rect { x, y, w, h, .. } => {
                max_x = max_x.max(x + w + 40.0);
                max_y = max_y.max(y + h + 30.0);
            }
            Op::Circle { x, y, r, .. } | Op::Diamond { x, y, r, .. } | Op::Corner { x, y, r, .. } => {
                max_x = max_x.max(x + r + 80.0);
                max_y = max_y.max(y + r + 40.0);
            }
            Op::Text { x, y, text, .. } => {
                max_x = max_x.max(x + text.chars().count() as f32 * 14.0);
                max_y = max_y.max(y + 24.0);
            }
            Op::Icon { x, y, size, .. } => {
                max_x = max_x.max(x + size);
                max_y = max_y.max(y + size);
            }
        }
    }
    (max_x + 40.0, max_y + 40.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::layout_family;
    use crate::model::{sample_diabetes, sample_sex_colored};

    #[test]
    fn sex_colored_twins_fork_and_diabetes_marks_a_corner() {
        let sex = sample_sex_colored();
        let lay = layout_family(&sex);
        let scene = build_scene(&sex, &lay, ChartStyle::SexColored, Lang::En);
        let tw1 = lay.node("tw1").unwrap();
        let tw2 = lay.node("tw2").unwrap();
        let fork = scene.ops.iter().any(|op| match op {
            Op::Line { x1, y1, x2, y2, .. } => {
                let hits_tw1 = (*x2 - tw1.x).abs() < 0.5 && (*y2 - (tw1.y - HALF)).abs() < 0.5;
                let hits_tw2 = (*x2 - tw2.x).abs() < 0.5 && (*y2 - (tw2.y - HALF)).abs() < 0.5;
                (hits_tw1 || hits_tw2) && (*x1 - *x2).abs() > 1.0 && (*y1 - *y2).abs() > 1.0
            }
            _ => false,
        });
        assert!(fork, "twins should meet the sibling bar on a diagonal");
        assert!(scene.ops.iter().any(|op| matches!(op, Op::Text { text, .. } if text == "3")));

        let diabetes = sample_diabetes();
        let lay = layout_family(&diabetes);
        let scene = build_scene(&diabetes, &lay, ChartStyle::Diabetes, Lang::Zh);
        assert!(scene.ops.iter().any(|op| matches!(op, Op::Corner { fill, .. } if fill.1 > 100)));
        assert!(scene.ops.iter().any(|op| matches!(op, Op::Circle { r, fill: Some(c), .. } if *r < 8.0 && c.0 == c.1)));
    }

    #[test]
    fn twin_checkbox_keeps_one_group() {
        let mut fam = sample_sex_colored();
        fam.set_twin("tw1", "mid", true);
        let partners = fam.twin_partners("tw1");
        assert!(partners.iter().any(|id| id == "mid"));
        assert!(partners.iter().any(|id| id == "tw2"));
        fam.set_twin("tw1", "tw2", false);
        assert!(!fam.twin_partners("tw1").iter().any(|id| id == "tw2"));
    }

    #[test]
    fn added_lines_turn_corners_instead_of_cutting_across() {
        let drop = ortho_route((0.0, 0.0), 0, (200.0, 80.0), 0);
        assert_eq!(drop.len(), 4, "an offset line drops, crosses once, then drops");
        assert!((drop[0].0 - drop[1].0).abs() < 0.5 && (drop[1].1 - drop[2].1).abs() < 0.5 && (drop[2].0 - drop[3].0).abs() < 0.5);
        assert!((drop[3].0 - 200.0).abs() < 0.5);
        for pair in drop.windows(2) {
            let dx = (pair[1].0 - pair[0].0).abs();
            let dy = (pair[1].1 - pair[0].1).abs();
            assert!(dx < 0.5 || dy < 0.5, "segment should be horizontal or vertical");
        }

        let flat = ortho_route((0.0, 0.0), 0, (200.0, 1.0), 0);
        assert_eq!(flat.len(), 2, "people on one row stay on one horizontal line");
    }
}
