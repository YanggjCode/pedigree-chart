use std::collections::{HashMap, HashSet};

use crate::model::{Family, Sex};

pub const SYMBOL: f32 = 36.0;
pub const HALF: f32 = SYMBOL / 2.0;
const STEP: f32 = 1.5;

#[derive(Clone, Debug)]
pub struct Node {
    pub id: String,
    pub x: f32,
    pub y: f32,
    #[allow(dead_code)]
    pub gen: i32,
}

#[derive(Clone, Debug)]
pub struct Marriage {
    pub a: String,
    pub b: String,
    pub children: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Layout {
    pub nodes: Vec<Node>,
    pub marriages: Vec<Marriage>,
    #[allow(dead_code)]
    pub warnings: Vec<String>,
}

impl Layout {
    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }
}

pub fn layout_family(fam: &Family) -> Layout {
    let (gen, warnings) = generations(fam);
    let mut slots = assign_slots(fam, &gen);
    relax(&mut slots, fam, &gen);
    let min_slot = slots.values().copied().fold(f32::MAX, f32::min);
    let gap = 92.0;
    let origin = if min_slot.is_finite() { 70.0 - min_slot * gap } else { 70.0 };
    let mut nodes = Vec::new();
    for p in &fam.people {
        let g = gen.get(&p.id).copied().unwrap_or(0);
        let s = slots.get(&p.id).copied().unwrap_or(0.0);
        let (x, y) = fam.pin_of(&p.id).unwrap_or((origin + s * gap, 78.0 + g as f32 * 128.0));
        nodes.push(Node { id: p.id.clone(), x, y, gen: g });
    }
    let marriages = marriages_of(fam);
    Layout { nodes, marriages, warnings }
}

fn generations(fam: &Family) -> (HashMap<String, i32>, Vec<String>) {
    let mut warnings = Vec::new();
    let mut gen: HashMap<String, i32> = HashMap::new();
    let ids: HashSet<&str> = fam.people.iter().map(|p| p.id.as_str()).collect();
    let known_parent = |id: &Option<String>| id.as_ref().is_some_and(|s| ids.contains(s.as_str()));
    for p in &fam.people {
        if !known_parent(&p.father) && !known_parent(&p.mother) {
            gen.insert(p.id.clone(), 0);
        }
    }
    let mut guard = 0;
    loop {
        guard += 1;
        if guard > fam.people.len() + 4 {
            warnings.push("A parent loop was found, so the repeat was left undrawn.".into());
            break;
        }
        let mut changed = false;
        for p in &fam.people {
        let parents: Vec<&str> = [p.father.as_deref(), p.mother.as_deref()]
                .into_iter()
                .flatten()
                .filter(|id| ids.contains(id))
                .collect();
            if parents.is_empty() {
                continue;
            }
            if parents.iter().any(|id| !gen.contains_key(*id)) {
                continue;
            }
            let g = parents.iter().map(|id| gen[*id]).max().unwrap_or(0) + 1;
            if gen.get(&p.id) != Some(&g) {
                gen.insert(p.id.clone(), g);
                changed = true;
            }
        }
        for (a, b) in &fam.couples {
            match (gen.get(a).copied(), gen.get(b).copied()) {
                (Some(x), None) => {
                    gen.insert(b.clone(), x);
                    changed = true;
                }
                (None, Some(y)) => {
                    gen.insert(a.clone(), y);
                    changed = true;
                }
                (Some(x), Some(y)) if x != y => {
                    let m = x.max(y);
                    if x != m {
                        gen.insert(a.clone(), m);
                        changed = true;
                    }
                    if y != m {
                        gen.insert(b.clone(), m);
                        changed = true;
                    }
                }
                _ => {}
            }
        }
        if !changed {
            break;
        }
    }
    for p in &fam.people {
        gen.entry(p.id.clone()).or_insert(0);
    }
    (gen, warnings)
}

fn marriages_of(fam: &Family) -> Vec<Marriage> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for (a, b) in &fam.couples {
        let key = if a < b { (a.clone(), b.clone()) } else { (b.clone(), a.clone()) };
        if !seen.insert(key.clone()) {
            continue;
        }
        if fam.person(&key.0).is_none() || fam.person(&key.1).is_none() {
            continue;
        }
        let children = fam
            .people
            .iter()
            .filter(|p| {
                let f = p.father.as_deref();
                let m = p.mother.as_deref();
                (f == Some(a.as_str()) && m == Some(b.as_str()))
                    || (f == Some(b.as_str()) && m == Some(a.as_str()))
            })
            .map(|p| p.id.clone())
            .collect();
        let (left, right) = order_spouses(fam, a, b);
        out.push(Marriage { a: left, b: right, children });
    }
    out
}

fn twin_run(fam: &Family, kids: &[String], kid: &str) -> Vec<String> {
    let Some(group) = fam.twins.iter().find(|g| g.iter().any(|x| x == kid)) else {
        return vec![kid.to_string()];
    };
    let run: Vec<String> = kids.iter().filter(|id| group.iter().any(|x| x == *id)).cloned().collect();
    if run.len() < 2 { vec![kid.to_string()] } else { run }
}

fn child_spouses(marriages: &[Marriage], a: &str, b: &str, kid: &str) -> Vec<(String, String)> {
    marriages
        .iter()
        .filter(|m| m.a == kid || m.b == kid)
        .filter(|m| !((m.a == a && m.b == b) || (m.a == b && m.b == a)))
        .map(|m| (m.a.clone(), m.b.clone()))
        .collect()
}

fn order_spouses(fam: &Family, a: &str, b: &str) -> (String, String) {
    let sa = fam.person(a).map(|p| p.sex);
    let sb = fam.person(b).map(|p| p.sex);
    match (sa, sb) {
        (Some(Sex::Male), Some(Sex::Female)) => (a.into(), b.into()),
        (Some(Sex::Female), Some(Sex::Male)) => (b.into(), a.into()),
        _ if a <= b => (a.into(), b.into()),
        _ => (b.into(), a.into()),
    }
}

fn assign_slots(fam: &Family, gen: &HashMap<String, i32>) -> HashMap<String, f32> {
    let mut slots = HashMap::new();
    let mut cursor = 0.0f32;
    let mut done = HashSet::new();
    let marriages = marriages_of(fam);

    fn place(
        fam: &Family,
        marriages: &[Marriage],
        a: &str,
        b: &str,
        slots: &mut HashMap<String, f32>,
        cursor: &mut f32,
        done: &mut HashSet<(String, String)>,
        keep_order: bool,
    ) {
        let key = if a < b {
            (a.to_string(), b.to_string())
        } else {
            (b.to_string(), a.to_string())
        };
        if !done.insert(key) {
            return;
        }
        let kids = marriages
            .iter()
            .find(|m| (m.a == a && m.b == b) || (m.a == b && m.b == a))
            .map(|m| m.children.clone())
            .unwrap_or_default();
        let mut seen = HashSet::new();
        for kid in &kids {
            if !seen.insert(kid.clone()) {
                continue;
            }
            let run = twin_run(fam, &kids, kid);
            for id in &run {
                seen.insert(id.clone());
            }
            if run.len() < 2 {
                lay_child(fam, marriages, a, b, kid, slots, cursor, done);
                continue;
            }
            let mut married: Vec<(usize, String, Vec<(String, String)>)> = Vec::new();
            let mut single_at: Vec<(usize, String)> = Vec::new();
            for (index, id) in run.iter().enumerate() {
                let next = child_spouses(marriages, a, b, id);
                if next.is_empty() {
                    single_at.push((index, id.clone()));
                } else {
                    married.push((index, id.clone(), next));
                }
            }
            if married.is_empty() {
                for id in &run {
                    slots.entry(id.clone()).or_insert_with(|| {
                        let x = *cursor;
                        *cursor += STEP;
                        x
                    });
                }
                continue;
            }
            for (index, id, next) in &married {
                let before = *index > 0;
                let after = *index + 1 < run.len();
                let blood_on_left = before || !after;
                for (sa, sb) in next {
                    let spouse = if sa == id { sb } else { sa };
                    let (left, right) = if blood_on_left { (id.as_str(), spouse.as_str()) } else { (spouse.as_str(), id.as_str()) };
                    place(fam, marriages, left, right, slots, cursor, done, true);
                }
            }
            for (index, id) in &single_at {
                if slots.contains_key(id) {
                    continue;
                }
                let Some((near_i, near_s)) = run.iter().enumerate().filter_map(|(i, tid)| slots.get(tid).copied().map(|s| (i, s))).min_by_key(|(i, _)| (*i as i32 - *index as i32).abs()) else {
                    continue;
                };
                let hops = *index as i32 - near_i as i32;
                slots.insert(id.clone(), near_s + hops as f32 * STEP);
            }
        }
        let kid_pos: Vec<f32> = kids.iter().filter_map(|k| slots.get(k).copied()).collect();
        let (left, right) = if keep_order { (a.to_string(), b.to_string()) } else { order_spouses(fam, a, b) };
        if kid_pos.is_empty() {
            slots.entry(left).or_insert_with(|| {
                let x = *cursor;
                *cursor += STEP;
                x
            });
            slots.entry(right).or_insert_with(|| {
                let x = *cursor;
                *cursor += STEP;
                x
            });
        } else {
            let mid = kid_pos.iter().sum::<f32>() / kid_pos.len() as f32;
            slots.entry(left).or_insert(mid - STEP / 2.0);
            slots.entry(right).or_insert(mid + STEP / 2.0);
        }
    }

    fn lay_child(
        fam: &Family,
        marriages: &[Marriage],
        a: &str,
        b: &str,
        kid: &str,
        slots: &mut HashMap<String, f32>,
        cursor: &mut f32,
        done: &mut HashSet<(String, String)>,
    ) {
        let next = child_spouses(marriages, a, b, kid);
        if next.is_empty() {
            slots.entry(kid.to_string()).or_insert_with(|| {
                let x = *cursor;
                *cursor += STEP;
                x
            });
        } else {
            for (sa, sb) in next {
                place(fam, marriages, &sa, &sb, slots, cursor, done, false);
            }
        }
    }

    let founder_couples: Vec<(String, String)> = marriages
        .iter()
        .filter(|m| {
            let ga = gen.get(&m.a).copied().unwrap_or(0);
            let gb = gen.get(&m.b).copied().unwrap_or(0);
            ga == 0 && gb == 0
        })
        .map(|m| (m.a.clone(), m.b.clone()))
        .collect();
    let starters = if founder_couples.is_empty() {
        marriages.iter().map(|m| (m.a.clone(), m.b.clone())).collect()
    } else {
        founder_couples
    };
    for (a, b) in starters {
        place(fam, &marriages, &a, &b, &mut slots, &mut cursor, &mut done, false);
    }
    for p in &fam.people {
        slots.entry(p.id.clone()).or_insert_with(|| {
            let x = cursor;
            cursor += STEP;
            x
        });
    }
    slots
}

fn relax(slots: &mut HashMap<String, f32>, fam: &Family, gen: &HashMap<String, i32>) {
    let min_gap = STEP;
    for _ in 0..8 {
        let mut gens: Vec<i32> = gen.values().copied().collect();
        gens.sort_unstable();
        gens.dedup();
        for g in gens {
            let mut ids: Vec<String> = fam
                .people
                .iter()
                .filter(|p| gen.get(&p.id).copied() == Some(g))
                .map(|p| p.id.clone())
                .collect();
            ids.sort_by(|a, b| {
                slots.get(a).unwrap_or(&0.0)
                    .partial_cmp(slots.get(b).unwrap_or(&0.0))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            for i in 1..ids.len() {
                let prev = slots[&ids[i - 1]];
                let cur = slots[&ids[i]];
                if cur + 0.02 >= prev + min_gap {
                    continue;
                }
                let d = prev + min_gap - cur;
                let mut move_ids = HashSet::new();
                for id in &ids[i..] {
                    collect_descendants(fam, id, &mut move_ids);
                }
                for id in move_ids {
                    if let Some(v) = slots.get_mut(&id) {
                        *v += d;
                    }
                }
            }
        }
    }
}

fn collect_descendants(fam: &Family, id: &str, out: &mut HashSet<String>) {
    if !out.insert(id.to_string()) {
        return;
    }
    for p in &fam.people {
        if p.father.as_deref() == Some(id) || p.mother.as_deref() == Some(id) {
            collect_descendants(fam, &p.id, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::sample_carrier;

    #[test]
    fn children_are_below_parents() {
        let lay = layout_family(&sample_carrier());
        let n = |id: &str| lay.node(id).unwrap();
        assert!(n("3").y > n("1").y);
        assert!(n("10").y > n("3").y);
        assert!(n("21").y > n("19").y);
        assert!(n("2").x < n("1").x);
        let lay = layout_family(&crate::model::sample_deceased());
        let n = |id: &str| lay.node(id).unwrap();
        let parents = (n("w3").x + n("s3").x) / 2.0;
        assert!((parents - n("k6").x).abs() < 1.0);
        let parents = (n("s4").x + n("w4").x) / 2.0;
        let kids = (n("k7").x + n("k8").x + n("k9").x) / 3.0;
        assert!((parents - kids).abs() < 1.0);
        let sex = layout_family(&crate::model::sample_sex_colored());
        let s = |id: &str| sex.node(id).unwrap();
        let beside = 92.0 * 1.5;
        assert!((s("tw2").x - s("tw1").x - beside).abs() < 2.0, "{} {}", s("tw1").x, s("tw2").x);
        assert!(s("tw2").x < s("tm").x);
        assert!((s("h2").x - s("h1").x - beside).abs() < 2.0);
    }
}
