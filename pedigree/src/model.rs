use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Zh,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sex {
    Male,
    Female,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    Unaffected,
    Affected,
    Carrier,
    Unknown,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Person {
    pub id: String,
    pub father: Option<String>,
    pub mother: Option<String>,
    pub sex: Sex,
    pub status: Status,
    pub deceased: bool,
    pub name: String,
    /// Palette file, such as `61-女性-左下绿.svg`. Empty means the chart draws the usual symbol.
    #[serde(default)]
    pub icon: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnnoKind {
    Square,
    Circle,
    Diamond,
    SquareFilled,
    CircleFilled,
    SquareHatch,
    CircleHatch,
    SquareUnknown,
    CircleUnknown,
    SquareDeceased,
    CircleDeceased,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AnnoSymbol {
    pub id: u64,
    pub kind: AnnoKind,
    pub x: f32,
    pub y: f32,
    pub text: String,
    /// Palette file name, such as `02-男性.svg`. Empty means draw `kind` instead.
    #[serde(default)]
    pub icon: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Endpoint {
    Person(String),
    Symbol(u64),
    /// A free point on the sheet, used as the tail or tip of an arrow.
    Point(f32, f32),
    /// The middle of the marriage line between these two people.
    Couple(String, String),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Connector {
    pub id: u64,
    pub from: Endpoint,
    pub to: Endpoint,
    pub bends: Vec<(f32, f32)>,
    /// 0 lets the line choose a side. 1 left, 2 right, 3 top, 4 bottom.
    #[serde(default)]
    pub from_side: u8,
    #[serde(default)]
    pub to_side: u8,
    pub dashed: bool,
    /// Palette line file, such as `94-红色虚线.svg`. Empty keeps the plain solid or dashed stroke.
    #[serde(default)]
    pub style: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pin {
    pub id: String,
    pub x: f32,
    pub y: f32,
}

/// Look of one kinship line. `kind` is `couple` or `child`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EdgeLook {
    pub kind: String,
    pub a: String,
    pub b: String,
    pub style: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Family {
    pub id: String,
    pub people: Vec<Person>,
    /// 配偶对。有子女的父母对也会写进来。
    pub couples: Vec<(String, String)>,
    pub symbols: Vec<AnnoSymbol>,
    pub connectors: Vec<Connector>,
    pub next_anno: u64,
    /// Each inner list is one twin (or triplet) set. Members share one fork on the sibling bar.
    #[serde(default)]
    pub twins: Vec<Vec<String>>,
    /// People placed by hand stay at these coordinates. Automatic layout fills anyone missing here.
    #[serde(default)]
    pub pins: Vec<Pin>,
    /// Style overrides for marriage lines and parent lines. Empty means the plain stroke.
    #[serde(default)]
    pub edge_looks: Vec<EdgeLook>,
    /// Temporary shifts caused by one inserted person. Removing that person moves these ids back.
    #[serde(default)]
    pub nudges: Vec<Nudge>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Nudge {
    pub cause: String,
    pub ids: Vec<String>,
    pub dx: f32,
}

impl Family {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            people: Vec::new(),
            couples: Vec::new(),
            symbols: Vec::new(),
            connectors: Vec::new(),
            next_anno: 1,
            twins: Vec::new(),
            pins: Vec::new(),
            edge_looks: Vec::new(),
            nudges: Vec::new(),
        }
    }

    pub fn pin_of(&self, id: &str) -> Option<(f32, f32)> {
        self.pins.iter().find(|p| p.id == id).map(|p| (p.x, p.y))
    }

    pub fn set_pin(&mut self, id: &str, x: f32, y: f32) {
        if let Some(pin) = self.pins.iter_mut().find(|p| p.id == id) {
            pin.x = x;
            pin.y = y;
        } else {
            self.pins.push(Pin { id: id.to_string(), x, y });
        }
    }

    pub fn freeze_from(&mut self, nodes: &[(String, f32, f32)]) {
        for (id, x, y) in nodes {
            if self.pin_of(id).is_none() {
                self.set_pin(id, *x, *y);
            }
        }
    }

    pub fn look_couple(&self, a: &str, b: &str) -> String {
        let (a, b) = couple_key(a, b);
        self.edge_looks
            .iter()
            .find(|e| e.kind == "couple" && e.a == a && e.b == b)
            .map(|e| e.style.clone())
            .unwrap_or_default()
    }

    pub fn set_look_couple(&mut self, a: &str, b: &str, style: &str) {
        let (a, b) = couple_key(a, b);
        if let Some(edge) = self.edge_looks.iter_mut().find(|e| e.kind == "couple" && e.a == a && e.b == b) {
            edge.style = style.to_string();
        } else {
            self.edge_looks.push(EdgeLook { kind: "couple".into(), a, b, style: style.into() });
        }
    }

    pub fn look_child(&self, id: &str) -> String {
        self.edge_looks.iter().find(|e| e.kind == "child" && e.a == id).map(|e| e.style.clone()).unwrap_or_default()
    }

    pub fn set_look_child(&mut self, id: &str, style: &str) {
        if let Some(edge) = self.edge_looks.iter_mut().find(|e| e.kind == "child" && e.a == id) {
            edge.style = style.to_string();
        } else {
            self.edge_looks.push(EdgeLook { kind: "child".into(), a: id.into(), b: String::new(), style: style.into() });
        }
    }

    pub fn twin_partners(&self, id: &str) -> Vec<String> {
        self.twins
            .iter()
            .find(|g| g.iter().any(|x| x == id))
            .map(|g| g.iter().filter(|x| x.as_str() != id).cloned().collect())
            .unwrap_or_default()
    }

    /// `on` puts `other` in the same twin set as `id`. A person stays in at most one set.
    pub fn set_twin(&mut self, id: &str, other: &str, on: bool) {
        if id.is_empty() || other.is_empty() || id == other {
            return;
        }
        for group in &mut self.twins {
            group.retain(|x| x != other);
        }
        if on {
            if let Some(group) = self.twins.iter_mut().find(|g| g.iter().any(|x| x == id)) {
                group.push(other.to_string());
            } else {
                self.twins.push(vec![id.to_string(), other.to_string()]);
            }
        }
        self.twins.retain(|g| g.len() >= 2);
    }

    pub fn person(&self, id: &str) -> Option<&Person> {
        self.people.iter().find(|p| p.id == id)
    }

    pub fn person_mut(&mut self, id: &str) -> Option<&mut Person> {
        self.people.iter_mut().find(|p| p.id == id)
    }

    pub fn add_couple(&mut self, a: &str, b: &str) {
        if a.is_empty() || b.is_empty() || a == b {
            return;
        }
        if self.couples.iter().any(|(x, y)| (x == a && y == b) || (x == b && y == a)) {
            return;
        }
        self.couples.push((a.to_string(), b.to_string()));
    }

    pub fn unlink_couple(&mut self, a: &str, b: &str) {
        self.couples.retain(|(x, y)| !((x == a && y == b) || (x == b && y == a)));
        for person in &mut self.people {
            let linked = (person.father.as_deref() == Some(a) && person.mother.as_deref() == Some(b))
                || (person.father.as_deref() == Some(b) && person.mother.as_deref() == Some(a));
            if linked {
                person.father = None;
                person.mother = None;
            }
        }
    }

    pub fn clear_parents(&mut self, id: &str) {
        if let Some(person) = self.person_mut(id) {
            person.father = None;
            person.mother = None;
        }
    }

    /// Fills the empty parent places above this person. Returns a new parent to edit, if one was added.
    pub fn add_parent_above(&mut self, id: &str) -> Option<String> {
        let (has_father, has_mother) = {
            let person = self.person(id)?;
            (person.father.is_some(), person.mother.is_some())
        };
        if has_father && has_mother {
            return None;
        }
        let mut created = None;
        if !has_father {
            let fid = self.fresh_id();
            self.people.push(blank_person(fid.clone(), Sex::Male, None, None));
            if let Some(person) = self.person_mut(id) {
                person.father = Some(fid.clone());
            }
            created = Some(fid);
        }
        if !has_mother {
            let mid = self.fresh_id();
            self.people.push(blank_person(mid.clone(), Sex::Female, None, None));
            if let Some(person) = self.person_mut(id) {
                person.mother = Some(mid.clone());
            }
            if created.is_none() {
                created = Some(mid);
            }
        }
        let (father, mother) = self.person(id).map(|p| (p.father.clone(), p.mother.clone())).unwrap_or((None, None));
        if let (Some(father), Some(mother)) = (father, mother) {
            self.add_couple(&father, &mother);
        }
        created
    }

    /// Inserts a sibling immediately before `id`, so the layout puts the new person on the left.
    #[cfg(test)]
    pub fn add_sibling_left(&mut self, id: &str) -> Option<String> {
        if self.person(id).is_none() {
            return None;
        }
        self.add_parent_above(id);
        let (father, mother) = {
            let person = self.person(id)?;
            if person.father.is_none() || person.mother.is_none() {
                return None;
            }
            (person.father.clone(), person.mother.clone())
        };
        let sid = self.fresh_id();
        let index = self.people.iter().position(|p| p.id == id).unwrap_or(self.people.len());
        self.people.insert(index, blank_person(sid.clone(), Sex::Unknown, father, mother));
        Some(sid)
    }

    /// Same generation becomes a couple. The person in the upper generation becomes a parent.
    pub fn link_people(&mut self, a: &str, b: &str, gen_a: i32, gen_b: i32) -> bool {
        if a == b || self.person(a).is_none() || self.person(b).is_none() {
            return false;
        }
        if gen_a == gen_b {
            self.add_couple(a, b);
            return true;
        }
        let (parent, child) = if gen_a < gen_b { (a, b) } else { (b, a) };
        self.attach_parent(child, parent);
        true
    }

    pub fn attach_parent(&mut self, child: &str, parent: &str) {
        let sex = self.person(parent).map(|p| p.sex).unwrap_or(Sex::Unknown);
        if let Some(person) = self.person_mut(child) {
            match sex {
                Sex::Male => person.father = Some(parent.to_string()),
                Sex::Female => person.mother = Some(parent.to_string()),
                Sex::Unknown => {
                    if person.father.is_none() {
                        person.father = Some(parent.to_string());
                    } else {
                        person.mother = Some(parent.to_string());
                    }
                }
            }
        }
        let parents = self.person(child).map(|p| (p.father.clone(), p.mother.clone()));
        if let Some((Some(father), Some(mother))) = parents {
            self.add_couple(&father, &mother);
        }
    }

    pub fn spouses_of(&self, id: &str) -> Vec<String> {
        let mut out = Vec::new();
        for (a, b) in &self.couples {
            if a == id && self.person(b).is_some() {
                out.push(b.clone());
            } else if b == id && self.person(a).is_some() {
                out.push(a.clone());
            }
        }
        for p in &self.people {
            if p.father.as_deref() == Some(id) {
                if let Some(m) = &p.mother {
                    if m != id && !out.iter().any(|s| s == m) && self.person(m).is_some() {
                        out.push(m.clone());
                    }
                }
            }
            if p.mother.as_deref() == Some(id) {
                if let Some(f) = &p.father {
                    if f != id && !out.iter().any(|s| s == f) && self.person(f).is_some() {
                        out.push(f.clone());
                    }
                }
            }
        }
        out
    }

    pub fn fresh_id(&self) -> String {
        let mut n = self.people.len() + 1;
        loop {
            let id = format!("N{n}");
            if self.person(&id).is_none() {
                return id;
            }
            n += 1;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChartStyle {
    BlackWhite,
    Numbered,
    SexColored,
    Diabetes,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Document {
    pub families: Vec<Family>,
    pub current: String,
    pub style: ChartStyle,
}

impl Document {
    pub fn current_family(&self) -> Option<&Family> {
        self.families.iter().find(|f| f.id == self.current)
            .or_else(|| self.families.first())
    }

    pub fn current_family_mut(&mut self) -> Option<&mut Family> {
        let id = if self.families.iter().any(|f| f.id == self.current) {
            self.current.clone()
        } else {
            self.families.first().map(|f| f.id.clone()).unwrap_or_default()
        };
        self.current = id.clone();
        self.families.iter_mut().find(|f| f.id == id)
    }
}

fn couple_key(a: &str, b: &str) -> (String, String) {
    if a <= b { (a.to_string(), b.to_string()) } else { (b.to_string(), a.to_string()) }
}

fn blank_person(id: String, sex: Sex, father: Option<String>, mother: Option<String>) -> Person {
    Person {
        id,
        father,
        mother,
        sex,
        status: Status::Unaffected,
        deceased: false,
        name: String::new(),
        icon: String::new(),
    }
}

pub fn sample_carrier() -> Family {
    let mut f = Family::new("携带示例");
    let rows = [
        ("1", None, None, Sex::Female, Status::Carrier, "1"),
        ("2", None, None, Sex::Male, Status::Unaffected, "2"),
        ("3", Some("2"), Some("1"), Sex::Female, Status::Carrier, "3"),
        ("4", Some("2"), Some("1"), Sex::Male, Status::Affected, "4"),
        ("5", Some("2"), Some("1"), Sex::Female, Status::Carrier, "5"),
        ("6", Some("2"), Some("1"), Sex::Female, Status::Unaffected, "6"),
        ("7", None, None, Sex::Male, Status::Unaffected, "7"),
        ("8", None, None, Sex::Female, Status::Unaffected, "8"),
        ("9", None, None, Sex::Male, Status::Unaffected, "9"),
        ("10", Some("7"), Some("3"), Sex::Female, Status::Carrier, "10"),
        ("11", Some("7"), Some("3"), Sex::Female, Status::Carrier, "11"),
        ("12", Some("4"), Some("8"), Sex::Female, Status::Carrier, "12"),
        ("13", Some("9"), Some("6"), Sex::Female, Status::Unaffected, "13"),
        ("14", Some("9"), Some("6"), Sex::Male, Status::Unaffected, "14"),
        ("15", Some("9"), Some("6"), Sex::Female, Status::Unaffected, "15"),
        ("16", None, None, Sex::Male, Status::Affected, "16"),
        ("17", None, None, Sex::Male, Status::Unaffected, "17"),
        ("18", Some("16"), Some("10"), Sex::Female, Status::Unknown, "18"),
        ("19", Some("16"), Some("10"), Sex::Female, Status::Affected, "19"),
        ("20", None, None, Sex::Male, Status::Unknown, "20"),
        ("21", Some("20"), Some("19"), Sex::Female, Status::Unknown, "21"),
        ("22", Some("20"), Some("19"), Sex::Male, Status::Unknown, "22"),
        ("23", Some("20"), Some("19"), Sex::Male, Status::Unknown, "23"),
    ];
    for (id, father, mother, sex, status, name) in rows {
        f.people.push(Person {
            id: id.into(),
            father: father.map(str::to_string),
            mother: mother.map(str::to_string),
            sex,
            status,
            deceased: false,
            name: name.into(),
            icon: String::new(),
        });
    }
    for (a, b) in [("1", "2"), ("3", "7"), ("4", "8"), ("6", "9"), ("10", "16"), ("12", "17"), ("19", "20")] {
        f.add_couple(a, b);
    }
    f
}

pub fn sample_deceased() -> Family {
    let mut f = Family::new("已故示例");
    let rows = [
        ("g1m", None, None, Sex::Male, Status::Unaffected, true),
        ("g1f", None, None, Sex::Female, Status::Unaffected, true),
        ("s1", Some("g1m"), Some("g1f"), Sex::Male, Status::Affected, false),
        ("w1", None, None, Sex::Female, Status::Unaffected, true),
        ("k1", Some("s1"), Some("w1"), Sex::Male, Status::Affected, false),
        ("k2", Some("s1"), Some("w1"), Sex::Male, Status::Unaffected, false),
        ("k3", Some("s1"), Some("w1"), Sex::Female, Status::Unaffected, false),
        ("s2", Some("g1m"), Some("g1f"), Sex::Male, Status::Unaffected, true),
        ("w2", None, None, Sex::Female, Status::Unaffected, true),
        ("k4", Some("s2"), Some("w2"), Sex::Male, Status::Affected, false),
        ("k5", Some("s2"), Some("w2"), Sex::Female, Status::Unaffected, false),
        ("s3", Some("g1m"), Some("g1f"), Sex::Female, Status::Unaffected, true),
        ("w3", None, None, Sex::Male, Status::Affected, false),
        ("k6", Some("w3"), Some("s3"), Sex::Female, Status::Unaffected, false),
        ("s4", Some("g1m"), Some("g1f"), Sex::Male, Status::Unaffected, true),
        ("w4", None, None, Sex::Female, Status::Unaffected, true),
        ("k7", Some("s4"), Some("w4"), Sex::Male, Status::Affected, false),
        ("k8", Some("s4"), Some("w4"), Sex::Male, Status::Affected, false),
        ("k9", Some("s4"), Some("w4"), Sex::Female, Status::Unaffected, false),
    ];
    for (id, father, mother, sex, status, deceased) in rows {
        f.people.push(Person {
            id: id.into(),
            father: father.map(str::to_string),
            mother: mother.map(str::to_string),
            sex,
            status,
            deceased,
            name: String::new(),
            icon: String::new(),
        });
    }
    for (a, b) in [("g1m", "g1f"), ("s1", "w1"), ("s2", "w2"), ("s3", "w3"), ("s4", "w4")] {
        f.add_couple(a, b);
    }
    f
}

fn add_person(f: &mut Family, id: &str, father: Option<&str>, mother: Option<&str>, sex: Sex, status: Status, name: &str) {
    f.people.push(Person {
        id: id.into(),
        father: father.map(str::to_string),
        mother: mother.map(str::to_string),
        sex,
        status,
        deceased: false,
        name: name.into(),
        icon: String::new(),
    });
}

/// Sex-colored chart: red female outline, blue male outline, solid means affected,
/// a diamond shows a head-count, and listed pairs are twins.
pub fn sample_sex_colored() -> Family {
    let mut f = Family::new("性别着色示例");
    let u = Status::Unaffected;
    let a = Status::Affected;
    add_person(&mut f, "gf", None, None, Sex::Male, u, "");
    add_person(&mut f, "gm", None, None, Sex::Female, u, "");
    add_person(&mut f, "b1", Some("gf"), Some("gm"), Sex::Male, u, "");
    add_person(&mut f, "bw1", None, None, Sex::Female, u, "");
    add_person(&mut f, "tw1", Some("gf"), Some("gm"), Sex::Female, a, "");
    add_person(&mut f, "tw2", Some("gf"), Some("gm"), Sex::Female, a, "");
    add_person(&mut f, "tm", None, None, Sex::Male, u, "");
    add_person(&mut f, "mid", Some("gf"), Some("gm"), Sex::Female, a, "");
    add_person(&mut f, "b2", Some("gf"), Some("gm"), Sex::Male, u, "");
    add_person(&mut f, "bw2", None, None, Sex::Female, u, "");

    add_person(&mut f, "c1", Some("b1"), Some("bw1"), Sex::Female, u, "");
    add_person(&mut f, "cm", None, None, Sex::Male, u, "");
    add_person(&mut f, "c2", Some("b1"), Some("bw1"), Sex::Male, a, "");
    add_person(&mut f, "c3", Some("b1"), Some("bw1"), Sex::Male, u, "");
    add_person(&mut f, "d1", Some("tm"), Some("tw2"), Sex::Female, a, "");
    add_person(&mut f, "dm", None, None, Sex::Male, u, "");
    add_person(&mut f, "d2", Some("tm"), Some("tw2"), Sex::Male, u, "");
    add_person(&mut f, "d3", Some("tm"), Some("tw2"), Sex::Female, a, "");
    add_person(&mut f, "dm3", None, None, Sex::Male, u, "");
    add_person(&mut f, "e1", Some("b2"), Some("bw2"), Sex::Female, u, "");
    add_person(&mut f, "e2", Some("b2"), Some("bw2"), Sex::Male, u, "");
    add_person(&mut f, "ew", None, None, Sex::Female, u, "");
    add_person(&mut f, "et1", Some("b2"), Some("bw2"), Sex::Female, u, "");
    add_person(&mut f, "et2", Some("b2"), Some("bw2"), Sex::Male, u, "");
    add_person(&mut f, "e3", Some("b2"), Some("bw2"), Sex::Unknown, u, "3");

    add_person(&mut f, "f1", Some("cm"), Some("c1"), Sex::Male, u, "");
    add_person(&mut f, "ft1", Some("cm"), Some("c1"), Sex::Male, a, "");
    add_person(&mut f, "ft2", Some("cm"), Some("c1"), Sex::Female, u, "");
    add_person(&mut f, "g3", Some("dm"), Some("d1"), Sex::Unknown, u, "3");
    add_person(&mut f, "g2", Some("dm"), Some("d1"), Sex::Female, a, "");
    add_person(&mut f, "g5", Some("dm"), Some("d1"), Sex::Unknown, u, "5");
    add_person(&mut f, "h1", Some("e2"), Some("ew"), Sex::Female, u, "");
    add_person(&mut f, "h2", Some("e2"), Some("ew"), Sex::Female, u, "");
    add_person(&mut f, "h3", Some("e2"), Some("ew"), Sex::Male, u, "");
    add_person(&mut f, "h4", Some("e2"), Some("ew"), Sex::Female, u, "");

    for (a, b) in [
        ("gf", "gm"),
        ("b1", "bw1"),
        ("tw2", "tm"),
        ("b2", "bw2"),
        ("c1", "cm"),
        ("d1", "dm"),
        ("d3", "dm3"),
        ("e2", "ew"),
    ] {
        f.add_couple(a, b);
    }
    f.twins = vec![
        vec!["tw1".into(), "tw2".into()],
        vec!["et1".into(), "et2".into()],
        vec!["ft1".into(), "ft2".into()],
        vec!["h1".into(), "h2".into()],
    ];
    f
}

/// Diabetes chart: affected is a green corner, carrier is a gray center dot.
pub fn sample_diabetes() -> Family {
    let mut f = Family::new("糖尿病示例");
    let u = Status::Unaffected;
    let a = Status::Affected;
    let c = Status::Carrier;
    add_person(&mut f, "gf", None, None, Sex::Male, u, "");
    add_person(&mut f, "gm", None, None, Sex::Female, c, "");
    add_person(&mut f, "s1", Some("gf"), Some("gm"), Sex::Male, a, "");
    add_person(&mut f, "w1", None, None, Sex::Female, u, "");
    add_person(&mut f, "s2", Some("gf"), Some("gm"), Sex::Female, c, "");
    add_person(&mut f, "w2", None, None, Sex::Male, u, "");
    add_person(&mut f, "s3", Some("gf"), Some("gm"), Sex::Female, u, "");
    add_person(&mut f, "w3", None, None, Sex::Male, c, "");
    add_person(&mut f, "s4", Some("gf"), Some("gm"), Sex::Male, u, "");
    add_person(&mut f, "w4", None, None, Sex::Female, a, "");
    add_person(&mut f, "k1", Some("s1"), Some("w1"), Sex::Female, c, "");
    add_person(&mut f, "k2", Some("s1"), Some("w1"), Sex::Male, u, "");
    add_person(&mut f, "k3", Some("w2"), Some("s2"), Sex::Male, a, "");
    add_person(&mut f, "k4", Some("w3"), Some("s3"), Sex::Female, u, "");
    add_person(&mut f, "k5", Some("w3"), Some("s3"), Sex::Male, u, "");
    add_person(&mut f, "k6", Some("s4"), Some("w4"), Sex::Female, c, "");
    for (a, b) in [("gf", "gm"), ("s1", "w1"), ("s2", "w2"), ("s3", "w3"), ("s4", "w4")] {
        f.add_couple(a, b);
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn left_sibling_and_parents_above_share_a_place() {
        let mut fam = Family::new("t");
        fam.people.push(blank_person("c".into(), Sex::Male, None, None));
        let sib = fam.add_sibling_left("c").unwrap();
        let child = fam.person("c").unwrap();
        let sibling = fam.person(&sib).unwrap();
        assert_eq!(sibling.father, child.father);
        assert_eq!(sibling.mother, child.mother);
        assert!(child.father.is_some() && child.mother.is_some());
        let sib_at = fam.people.iter().position(|p| p.id == sib).unwrap();
        let child_at = fam.people.iter().position(|p| p.id == "c").unwrap();
        assert!(sib_at < child_at);
        assert!(fam.add_parent_above("c").is_none());
    }

    #[test]
    fn linking_same_generation_makes_a_couple() {
        let mut fam = Family::new("t");
        fam.people.push(blank_person("a".into(), Sex::Male, None, None));
        fam.people.push(blank_person("b".into(), Sex::Female, None, None));
        assert!(fam.link_people("a", "b", 0, 0));
        assert_eq!(fam.couples, vec![("a".into(), "b".into())]);
        fam.unlink_couple("a", "b");
        assert!(fam.couples.is_empty());
    }
}
