use crate::model::{Family, Lang, Person, Sex, Status};

pub fn parse_pedigree(text: &str, lang: Lang) -> (Vec<Family>, Vec<String>) {
    let mut warnings = Vec::new();
    let mut rows: Vec<Person> = Vec::new();
    let mut fam_of: Vec<String> = Vec::new();
    let mut twin_of: Vec<String> = Vec::new();
    let mut header: Option<Vec<String>> = None;

    for (line_no, raw) in text.lines().enumerate() {
        let line = raw.trim().trim_start_matches('\u{feff}');
        if line.is_empty() {
            continue;
        }
        if line.starts_with('#') || line.starts_with('!') || line.starts_with('/') {
            continue;
        }
        let cells = split_row(line);
        if cells.is_empty() {
            continue;
        }
        let head = cells[0].trim_start_matches('*').to_ascii_lowercase();
        if head == "family" || head == "fam" || head == "家系" {
            header = Some(cells.iter().map(|s| s.trim_start_matches('*').to_string()).collect());
            continue;
        }
        if line.starts_with('*') {
            continue;
        }
        if cells.len() < 6 {
            warnings.push(match lang {
                Lang::En => format!("line {} has fewer than 6 columns and was skipped", line_no + 1),
                Lang::Zh => format!("第 {} 行不足 6 列，已跳过", line_no + 1),
            });
            continue;
        }
        let (fam, id, father, mother, sex_s, aff_s, deceased) = if let Some(h) = &header {
            let get = |names: &[&str]| -> String {
                h.iter()
                    .position(|c| names.iter().any(|n| c.eq_ignore_ascii_case(n)))
                    .and_then(|i| cells.get(i))
                    .cloned()
                    .unwrap_or_default()
            };
            (
                get(&["family", "fam", "fid", "家系"]),
                get(&["person", "id", "individual", "个体", "编号"]),
                get(&["father", "pat", "父亲"]),
                get(&["mother", "mat", "母亲"]),
                get(&["gender", "sex", "性别"]),
                get(&["affection", "affected", "status", "患病", "病例"]),
                get(&["is_deceased", "deceased", "已故"]) == "1" || get(&["is_deceased", "deceased", "已故"]) == "是",
            )
        } else {
            let deceased = cells.len() == 7 && (cells[6] == "0" || cells[6] == "1") && cells[6] == "1";
            (
                cells[0].clone(),
                cells[1].clone(),
                cells[2].clone(),
                cells[3].clone(),
                cells[4].clone(),
                cells[5].clone(),
                deceased,
            )
        };
        if id.is_empty() {
            warnings.push(match lang {
                Lang::En => format!("line {} has no person id and was skipped", line_no + 1),
                Lang::Zh => format!("第 {} 行没有个体编号，已跳过", line_no + 1),
            });
            continue;
        }
        let (sex, sex_warn) = parse_sex(&sex_s);
        if sex_warn {
            warnings.push(match lang {
                Lang::En => format!("{id}: sex was not recognized and was set to unknown"),
                Lang::Zh => format!("{id} 的性别无法识别，当作未知"),
            });
        }
        let (status, st_warn) = parse_status(&aff_s);
        if st_warn {
            warnings.push(match lang {
                Lang::En => format!("{id}: affection code was not recognized and was set to unknown"),
                Lang::Zh => format!("{id} 的患病编码无法识别，当作未知"),
            });
        }
        let (name, icon, twin) = if let Some(h) = &header {
            let get = |names: &[&str]| -> String {
                h.iter()
                    .position(|c| names.iter().any(|n| c.eq_ignore_ascii_case(n)))
                    .and_then(|i| cells.get(i))
                    .cloned()
                    .unwrap_or_default()
            };
            (
                get(&["name", "名称", "lower_symbol_text1"]),
                get(&["icon", "symbol", "符号"]),
                get(&["are_twins", "twins", "双胞胎"]),
            )
        } else {
            (String::new(), String::new(), String::new())
        };
        rows.push(Person {
            id,
            father: empty_parent(&father),
            mother: empty_parent(&mother),
            sex,
            status,
            deceased,
            name,
            icon,
        });
        fam_of.push(if fam.is_empty() { "F1".into() } else { fam });
        twin_of.push(twin);
    }

    let mut families: Vec<Family> = Vec::new();
    let mut twin_rows: Vec<(String, String, String)> = Vec::new();
    for ((person, fam), twin) in rows.into_iter().zip(fam_of).zip(twin_of) {
        let family = if let Some(f) = families.iter_mut().find(|f| f.id == fam) {
            f
        } else {
            families.push(Family::new(fam.clone()));
            families.last_mut().unwrap()
        };
        if family.person(&person.id).is_some() {
            warnings.push(match lang {
                Lang::En => format!("{} person {} is duplicated; the first row was kept", family.id, person.id),
                Lang::Zh => format!("{} 的个体 {} 重复，保留第一行", family.id, person.id),
            });
            continue;
        }
        if !twin.is_empty() && twin != "0" {
            twin_rows.push((fam, person.id.clone(), twin));
        }
        family.people.push(person);
    }

    for family in &mut families {
        let ids: Vec<String> = family.people.iter().map(|p| p.id.clone()).collect();
        for p in &mut family.people {
            if let Some(f) = &p.father {
                if !ids.iter().any(|id| id == f) {
                    warnings.push(match lang {
                        Lang::En => format!("{} father {f} is not in the family", p.id),
                        Lang::Zh => format!("{} 的父亲 {f} 不在家系中", p.id),
                    });
                    p.father = None;
                }
            }
            if let Some(m) = &p.mother {
                if !ids.iter().any(|id| id == m) {
                    warnings.push(match lang {
                        Lang::En => format!("{} mother {m} is not in the family", p.id),
                        Lang::Zh => format!("{} 的母亲 {m} 不在家系中", p.id),
                    });
                    p.mother = None;
                }
            }
        }
        let pairs: Vec<(String, String)> = family
            .people
            .iter()
            .filter_map(|p| match (&p.father, &p.mother) {
                (Some(f), Some(m)) => Some((f.clone(), m.clone())),
                _ => None,
            })
            .collect();
        for (f, m) in pairs {
            family.add_couple(&f, &m);
        }
        let mut groups: Vec<(String, Vec<String>)> = Vec::new();
        for (fam, id, key) in twin_rows.iter().filter(|(f, _, _)| f == &family.id) {
            let _ = fam;
            if let Some(group) = groups.iter_mut().find(|(k, _)| k == key) {
                group.1.push(id.clone());
            } else {
                groups.push((key.clone(), vec![id.clone()]));
            }
        }
        for (_, ids) in groups {
            if ids.len() >= 2 {
                family.twins.push(ids);
            }
        }
    }

    if families.is_empty() {
        warnings.push(match lang {
            Lang::En => "No people were read from the file.".into(),
            Lang::Zh => "文件里没有读到个体".into(),
        });
    }
    (families, warnings)
}

fn split_row(line: &str) -> Vec<String> {
    if line.contains('\t') {
        line.split('\t').map(|s| s.trim().to_string()).collect()
    } else if line.contains(',') && !line.contains("  ") {
        line.split(',').map(|s| s.trim().to_string()).collect()
    } else {
        line.split_whitespace().map(|s| s.to_string()).collect()
    }
}

fn empty_parent(s: &str) -> Option<String> {
    let t = s.trim();
    if t.is_empty() || t == "0" || t == "0.0" {
        None
    } else {
        Some(t.to_string())
    }
}

fn parse_sex(s: &str) -> (Sex, bool) {
    match s.trim().to_ascii_lowercase().as_str() {
        "1" | "m" | "male" | "男" => (Sex::Male, false),
        "2" | "f" | "female" | "女" => (Sex::Female, false),
        "0" | "" | "u" | "unknown" | "未知" => (Sex::Unknown, false),
        _ => (Sex::Unknown, true),
    }
}

fn parse_status(s: &str) -> (Status, bool) {
    let t = s.trim();
    if let Ok(n) = t.parse::<i32>() {
        return match n {
            0 | -9 => (Status::Unknown, false),
            1 => (Status::Unaffected, false),
            3 => (Status::Carrier, false),
            n if n >= 2 => (Status::Affected, false),
            _ => (Status::Unknown, false),
        };
    }
    match t.to_ascii_lowercase().as_str() {
        "unaffected" | "未患病" => (Status::Unaffected, false),
        "affected" | "患病" => (Status::Affected, false),
        "carrier" | "携带" => (Status::Carrier, false),
        "" | "x" | "unknown" | "未知" => (Status::Unknown, false),
        _ => (Status::Unknown, true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Lang;

    #[test]
    fn parses_linkage_rows() {
        let text = "\
F1 I1 0 0 1 2
F1 I2 0 0 2 1
F1 II1 I1 I2 1 2
";
        let (fams, warnings) = parse_pedigree(text, Lang::En);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(fams.len(), 1);
        assert_eq!(fams[0].people.len(), 3);
        assert_eq!(fams[0].people[2].father.as_deref(), Some("I1"));
        assert_eq!(fams[0].people[0].status, Status::Affected);
        assert!(fams[0].couples.len() == 1);
    }

    #[test]
    fn reads_haplopainter_examples() {
        let (ex1, w1) = parse_pedigree(include_str!("../examples/example1.pre"), Lang::Zh);
        assert!(w1.is_empty(), "{w1:?}");
        assert_eq!(ex1[0].people.len(), 12);
        assert!(ex1[0].person("9701").unwrap().status == Status::Affected);
        let (fam, w) = parse_pedigree(include_str!("../examples/family1.csv"), Lang::Zh);
        assert!(fam[0].person("2").unwrap().deceased);
        assert_eq!(fam[0].person("1").unwrap().name, "один");
        assert!(fam[0].twins.iter().any(|g| g.len() >= 2), "{:?}", fam[0].twins);
        assert!(w.iter().all(|m| !m.contains("不足")), "{w:?}");
        let (suite, _) = parse_pedigree(include_str!("../examples/testsuite.ped"), Lang::Zh);
        assert!(suite.len() > 20, "{}", suite.len());
    }
}
