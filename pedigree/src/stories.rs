use crate::model::{ChartStyle, Family, Sex, Status};

fn add(f: &mut Family, id: &str, father: Option<&str>, mother: Option<&str>, sex: Sex, status: Status, name: &str) {
    f.people.push(crate::model::Person {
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

pub fn story(key: &str) -> Option<(Family, ChartStyle)> {
    let fam = match key {
        "honglou" => honglou(),
        "sanguo" => sanguo(),
        "ad" => autosomal_dominant(),
        "ar" => autosomal_recessive(),
        "xr" => x_recessive(),
        "xd" => x_dominant(),
        "mito" => mitochondrial(),
        "y" => y_linked(),
        "abo" => abo(),
        "dimple" => dimple(),
        "earlobe" => earlobe(),
        _ => return None,
    };
    let style = match key {
        "ar" | "xr" => ChartStyle::Numbered,
        _ => ChartStyle::SexColored,
    };
    Some((fam, style))
}

fn honglou() -> Family {
    let mut f = Family::new("红楼梦");
    let u = Status::Unaffected;
    add(&mut f, "xe_g", None, None, Sex::Male, u, "薛公");
    add(&mut f, "xe_m", None, None, Sex::Female, u, "薛母");
    add(&mut f, "xe_yi", Some("xe_g"), Some("xe_m"), Sex::Female, u, "薛姨妈");
    add(&mut f, "xe_yf", None, None, Sex::Male, u, "薛姨父");
    add(&mut f, "xe_pan", Some("xe_yf"), Some("xe_yi"), Sex::Male, u, "薛蟠");
    add(&mut f, "xe_chai", Some("xe_yf"), Some("xe_yi"), Sex::Female, u, "薛宝钗");
    add(&mut f, "xe_jiu", Some("xe_g"), Some("xe_m"), Sex::Male, u, "薛舅");
    add(&mut f, "xe_jm", None, None, Sex::Female, u, "薛舅母");
    add(&mut f, "xe_ke", Some("xe_jiu"), Some("xe_jm"), Sex::Male, u, "薛蝌");
    add(&mut f, "xe_qin", Some("xe_jiu"), Some("xe_jm"), Sex::Female, u, "薛宝琴");

    add(&mut f, "wa_g", None, None, Sex::Male, u, "王公");
    add(&mut f, "wa_m", None, None, Sex::Female, u, "王母");
    add(&mut f, "wa_teng", Some("wa_g"), Some("wa_m"), Sex::Male, u, "王子腾");
    add(&mut f, "wa_x", Some("wa_g"), Some("wa_m"), Sex::Male, u, "王兄");
    add(&mut f, "wa_xw", None, None, Sex::Female, u, "王氏");
    add(&mut f, "wa_feng", Some("wa_x"), Some("wa_xw"), Sex::Female, u, "王熙凤");
    add(&mut f, "wa_fu", Some("wa_g"), Some("wa_m"), Sex::Female, u, "王夫人");

    add(&mut f, "jia_ds", None, None, Sex::Male, u, "贾代善");
    add(&mut f, "shi", None, None, Sex::Female, u, "史太君");
    add(&mut f, "jia_she", Some("jia_ds"), Some("shi"), Sex::Male, u, "贾赦");
    add(&mut f, "xing", None, None, Sex::Female, u, "邢夫人");
    add(&mut f, "jia_lian", Some("jia_she"), Some("xing"), Sex::Male, u, "贾琏");
    add(&mut f, "jia_ying", Some("jia_she"), Some("xing"), Sex::Female, u, "贾迎春");
    add(&mut f, "jia_zheng", Some("jia_ds"), Some("shi"), Sex::Male, u, "贾政");
    add(&mut f, "jia_wang", None, None, Sex::Female, u, "王夫人");
    add(&mut f, "jia_zhu", Some("jia_zheng"), Some("jia_wang"), Sex::Male, u, "贾珠");
    add(&mut f, "li", None, None, Sex::Female, u, "李纨");
    add(&mut f, "jia_lan", Some("jia_zhu"), Some("li"), Sex::Male, u, "贾兰");
    add(&mut f, "jia_yuan", Some("jia_zheng"), Some("jia_wang"), Sex::Female, u, "贾元春");
    add(&mut f, "jia_bao", Some("jia_zheng"), Some("jia_wang"), Sex::Male, u, "贾宝玉");
    add(&mut f, "zhao", None, None, Sex::Female, u, "赵姨娘");
    add(&mut f, "jia_tan", Some("jia_zheng"), Some("zhao"), Sex::Female, u, "贾探春");
    add(&mut f, "jia_huan", Some("jia_zheng"), Some("zhao"), Sex::Male, u, "贾环");
    add(&mut f, "jia_min", Some("jia_ds"), Some("shi"), Sex::Female, u, "贾敏");
    add(&mut f, "lin", None, None, Sex::Male, u, "林如海");
    add(&mut f, "daiyu", Some("lin"), Some("jia_min"), Sex::Female, u, "林黛玉");
    add(&mut f, "jia_jing", Some("jia_ds"), Some("shi"), Sex::Male, u, "贾敬");

    for (a, b) in [
        ("xe_g", "xe_m"),
        ("wa_g", "wa_m"),
        ("jia_ds", "shi"),
        ("xe_yf", "xe_yi"),
        ("xe_jiu", "xe_jm"),
        ("wa_x", "wa_xw"),
        ("jia_she", "xing"),
        ("jia_zheng", "jia_wang"),
        ("jia_zhu", "li"),
        ("jia_zheng", "zhao"),
        ("lin", "jia_min"),
    ] {
        f.add_couple(a, b);
    }
    f
}

fn sanguo() -> Family {
    let mut f = Family::new("三国");
    let u = Status::Unaffected;
    add(&mut f, "cao_song", None, None, Sex::Male, u, "曹嵩");
    add(&mut f, "ding", None, None, Sex::Female, u, "丁夫人");
    add(&mut f, "cao_cao", Some("cao_song"), Some("ding"), Sex::Male, u, "曹操");
    add(&mut f, "bian", None, None, Sex::Female, u, "卞夫人");
    add(&mut f, "cao_pi", Some("cao_cao"), Some("bian"), Sex::Male, u, "曹丕");
    add(&mut f, "zhen", None, None, Sex::Female, u, "甄氏");
    add(&mut f, "cao_rui", Some("cao_pi"), Some("zhen"), Sex::Male, u, "曹叡");
    add(&mut f, "cao_zhang", Some("cao_cao"), Some("bian"), Sex::Male, u, "曹彰");
    add(&mut f, "cao_zhi", Some("cao_cao"), Some("bian"), Sex::Male, u, "曹植");

    add(&mut f, "liu_bei", None, None, Sex::Male, u, "刘备");
    add(&mut f, "gan", None, None, Sex::Female, u, "甘夫人");
    add(&mut f, "liu_shan", Some("liu_bei"), Some("gan"), Sex::Male, u, "刘禅");

    add(&mut f, "sun_jian", None, None, Sex::Male, u, "孙坚");
    add(&mut f, "wu", None, None, Sex::Female, u, "吴夫人");
    add(&mut f, "sun_ce", Some("sun_jian"), Some("wu"), Sex::Male, u, "孙策");
    add(&mut f, "sun_quan", Some("sun_jian"), Some("wu"), Sex::Male, u, "孙权");
    add(&mut f, "pan", None, None, Sex::Female, u, "潘夫人");
    add(&mut f, "sun_liang", Some("sun_quan"), Some("pan"), Sex::Male, u, "孙亮");

    for (a, b) in [
        ("cao_song", "ding"),
        ("liu_bei", "gan"),
        ("sun_jian", "wu"),
        ("cao_cao", "bian"),
        ("cao_pi", "zhen"),
        ("sun_quan", "pan"),
    ] {
        f.add_couple(a, b);
    }
    f
}

fn autosomal_dominant() -> Family {
    let mut f = Family::new("常染色体显性");
    let u = Status::Unaffected;
    let a = Status::Affected;
    add(&mut f, "fa", None, None, Sex::Male, a, "父");
    add(&mut f, "mo", None, None, Sex::Female, u, "母");
    add(&mut f, "s1", Some("fa"), Some("mo"), Sex::Male, a, "长子");
    add(&mut f, "d1", Some("fa"), Some("mo"), Sex::Female, u, "长女");
    add(&mut f, "s2", Some("fa"), Some("mo"), Sex::Male, a, "次子");
    add(&mut f, "d2", Some("fa"), Some("mo"), Sex::Female, u, "次女");
    add(&mut f, "w1", None, None, Sex::Female, u, "媳");
    add(&mut f, "gs", Some("s1"), Some("w1"), Sex::Male, a, "孙");
    add(&mut f, "gd", Some("s1"), Some("w1"), Sex::Female, u, "孙女");
    f.add_couple("fa", "mo");
    f.add_couple("s1", "w1");
    f
}

fn autosomal_recessive() -> Family {
    let mut f = Family::new("常染色体隐性");
    let u = Status::Unaffected;
    let c = Status::Carrier;
    let a = Status::Affected;
    add(&mut f, "fa", None, None, Sex::Male, c, "父");
    add(&mut f, "mo", None, None, Sex::Female, c, "母");
    add(&mut f, "s1", Some("fa"), Some("mo"), Sex::Male, u, "未携带");
    add(&mut f, "d1", Some("fa"), Some("mo"), Sex::Female, c, "携带女");
    add(&mut f, "s2", Some("fa"), Some("mo"), Sex::Male, a, "患者");
    add(&mut f, "d2", Some("fa"), Some("mo"), Sex::Female, c, "携带女");
    add(&mut f, "w", None, None, Sex::Female, u, "非携带");
    add(&mut f, "gs", Some("s2"), Some("w"), Sex::Male, c, "子");
    add(&mut f, "gd", Some("s2"), Some("w"), Sex::Female, c, "女");
    f.add_couple("fa", "mo");
    f.add_couple("s2", "w");
    f
}

fn x_recessive() -> Family {
    let mut f = Family::new("X连锁隐性");
    let u = Status::Unaffected;
    let c = Status::Carrier;
    let a = Status::Affected;
    add(&mut f, "fa", None, None, Sex::Male, u, "父");
    add(&mut f, "mo", None, None, Sex::Female, c, "母");
    add(&mut f, "s1", Some("fa"), Some("mo"), Sex::Male, a, "患病子");
    add(&mut f, "s2", Some("fa"), Some("mo"), Sex::Male, u, "健康子");
    add(&mut f, "d1", Some("fa"), Some("mo"), Sex::Female, c, "携带女");
    add(&mut f, "d2", Some("fa"), Some("mo"), Sex::Female, u, "健康女");
    add(&mut f, "w", None, None, Sex::Female, u, "妻");
    add(&mut f, "gd", Some("s1"), Some("w"), Sex::Female, c, "女");
    add(&mut f, "gs", Some("s1"), Some("w"), Sex::Male, u, "子");
    f.add_couple("fa", "mo");
    f.add_couple("s1", "w");
    f
}

fn x_dominant() -> Family {
    let mut f = Family::new("X连锁显性");
    let u = Status::Unaffected;
    let a = Status::Affected;
    add(&mut f, "fa", None, None, Sex::Male, a, "父");
    add(&mut f, "mo", None, None, Sex::Female, u, "母");
    add(&mut f, "d1", Some("fa"), Some("mo"), Sex::Female, a, "女");
    add(&mut f, "d2", Some("fa"), Some("mo"), Sex::Female, a, "女");
    add(&mut f, "s1", Some("fa"), Some("mo"), Sex::Male, u, "子");
    add(&mut f, "s2", Some("fa"), Some("mo"), Sex::Male, u, "子");
    add(&mut f, "fa2", None, None, Sex::Male, u, "父");
    add(&mut f, "mo2", None, None, Sex::Female, a, "母");
    add(&mut f, "s3", Some("fa2"), Some("mo2"), Sex::Male, a, "子");
    add(&mut f, "d3", Some("fa2"), Some("mo2"), Sex::Female, u, "女");
    f.add_couple("fa", "mo");
    f.add_couple("fa2", "mo2");
    f
}

fn mitochondrial() -> Family {
    let mut f = Family::new("线粒体遗传");
    let u = Status::Unaffected;
    let a = Status::Affected;
    add(&mut f, "fa", None, None, Sex::Male, u, "父");
    add(&mut f, "mo", None, None, Sex::Female, a, "母");
    add(&mut f, "s1", Some("fa"), Some("mo"), Sex::Male, a, "子");
    add(&mut f, "d1", Some("fa"), Some("mo"), Sex::Female, a, "女");
    add(&mut f, "fa2", None, None, Sex::Male, a, "父");
    add(&mut f, "mo2", None, None, Sex::Female, u, "母");
    add(&mut f, "s2", Some("fa2"), Some("mo2"), Sex::Male, u, "子");
    add(&mut f, "d2", Some("fa2"), Some("mo2"), Sex::Female, u, "女");
    f.add_couple("fa", "mo");
    f.add_couple("fa2", "mo2");
    f
}

fn y_linked() -> Family {
    let mut f = Family::new("Y连锁");
    let u = Status::Unaffected;
    let a = Status::Affected;
    add(&mut f, "fa", None, None, Sex::Male, a, "父");
    add(&mut f, "mo", None, None, Sex::Female, u, "母");
    add(&mut f, "s1", Some("fa"), Some("mo"), Sex::Male, a, "子");
    add(&mut f, "s2", Some("fa"), Some("mo"), Sex::Male, a, "子");
    add(&mut f, "d1", Some("fa"), Some("mo"), Sex::Female, u, "女");
    f.add_couple("fa", "mo");
    f
}

fn abo() -> Family {
    let mut f = Family::new("ABO血型");
    let u = Status::Unaffected;
    add(&mut f, "fa", None, None, Sex::Male, u, "A型");
    add(&mut f, "mo", None, None, Sex::Female, u, "B型");
    add(&mut f, "c1", Some("fa"), Some("mo"), Sex::Male, u, "A型");
    add(&mut f, "c2", Some("fa"), Some("mo"), Sex::Female, u, "B型");
    add(&mut f, "c3", Some("fa"), Some("mo"), Sex::Male, u, "AB型");
    add(&mut f, "c4", Some("fa"), Some("mo"), Sex::Female, u, "O型");
    f.add_couple("fa", "mo");
    f
}

fn dimple() -> Family {
    let mut f = Family::new("酒窝");
    let u = Status::Unaffected;
    let a = Status::Affected;
    add(&mut f, "fa", None, None, Sex::Male, a, "有酒窝");
    add(&mut f, "mo", None, None, Sex::Female, u, "无酒窝");
    add(&mut f, "c1", Some("fa"), Some("mo"), Sex::Female, a, "有酒窝");
    add(&mut f, "c2", Some("fa"), Some("mo"), Sex::Male, u, "无酒窝");
    add(&mut f, "c3", Some("fa"), Some("mo"), Sex::Female, a, "有酒窝");
    add(&mut f, "c4", Some("fa"), Some("mo"), Sex::Male, u, "无酒窝");
    f.add_couple("fa", "mo");
    f
}

fn earlobe() -> Family {
    let mut f = Family::new("游离耳垂");
    let u = Status::Unaffected;
    let a = Status::Affected;
    add(&mut f, "fa", None, None, Sex::Male, a, "游离");
    add(&mut f, "mo", None, None, Sex::Female, u, "附着");
    add(&mut f, "c1", Some("fa"), Some("mo"), Sex::Male, a, "游离");
    add(&mut f, "c2", Some("fa"), Some("mo"), Sex::Female, u, "附着");
    add(&mut f, "c3", Some("fa"), Some("mo"), Sex::Male, a, "游离");
    add(&mut f, "c4", Some("fa"), Some("mo"), Sex::Female, a, "游离");
    f.add_couple("fa", "mo");
    f
}

#[cfg(test)]
mod tests {
    use super::story;
    use crate::layout::layout_family;

    #[test]
    fn classic_and_inheritance_templates_place_everyone() {
        for key in ["honglou", "sanguo", "ad", "ar", "xr", "xd", "mito", "y", "abo", "dimple", "earlobe"] {
            let (fam, _) = story(key).unwrap();
            let lay = layout_family(&fam);
            assert_eq!(lay.nodes.len(), fam.people.len(), "{key}");
        }
        let (honglou, _) = story("honglou").unwrap();
        assert!(honglou.person("jia_bao").is_some());
        assert!(honglou.person("daiyu").is_some());
        assert!(honglou.person("xe_chai").is_some());
        let (sanguo, _) = story("sanguo").unwrap();
        assert!(sanguo.person("cao_cao").is_some());
        assert!(sanguo.person("liu_shan").is_some());
        assert!(sanguo.person("sun_quan").is_some());
    }
}
