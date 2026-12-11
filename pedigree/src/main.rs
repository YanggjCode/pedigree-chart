#![windows_subsystem = "windows"]

mod exchange;
mod icons;
mod layout;
mod model;
mod parse;
mod png_export;
mod scene;
mod stories;

use std::fs;
use std::path::Path;
use std::sync::Arc;

use eframe::egui::{self, Align2, Color32, FontData, FontDefinitions, FontFamily, Pos2, Rect, Sense, Stroke, Vec2};
use model::{ChartStyle, Connector, Document, Endpoint, Family, Lang, Person, Sex, Status};
use scene::{Align, Op, Scene};

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(path) = args.iter().position(|a| a == "--export").and_then(|i| args.get(i + 1)) {
        export_demo(path);
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 820.0])
            .with_title("Pedigree")
            .with_icon(window_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "Pedigree",
        options,
        Box::new(|cc| {
            install_font(&cc.egui_ctx);
            Ok(Box::new(App::from_sample_carrier()))
        }),
    )
}

fn export_demo(path: &str) {
    let numbered = App::from_sample_carrier();
    let mut deceased = App::from_family(model::sample_deceased(), ChartStyle::BlackWhite);
    if let Some(fam) = deceased.doc.current_family_mut() {
        fam.symbols.push(model::AnnoSymbol {
            id: 1,
            kind: model::AnnoKind::CircleUnknown,
            x: 40.0,
            y: 40.0,
            text: "note".into(),
            icon: String::new(),
        });
        fam.connectors.push(model::Connector {
            id: 2,
            from: model::Endpoint::Person("g1f".into()),
            to: model::Endpoint::Symbol(1),
            bends: vec![(20.0, 20.0)],
            from_side: 0,
            to_side: 0,
            dashed: true,
            style: String::new(),
        });
    }
    write_png(&numbered.scene(), path);
    let bw = path.replace(".png", "_bw.png");
    let bw = if bw == path { format!("{path}_bw.png") } else { bw };
    write_png(&deceased.scene(), &bw);
    let sex = App::from_family(model::sample_sex_colored(), ChartStyle::SexColored);
    write_png(&sex.scene(), &path.replace(".png", "_sex.png"));
    let diabetes = App::from_family(model::sample_diabetes(), ChartStyle::Diabetes);
    write_png(&diabetes.scene(), &path.replace(".png", "_diabetes.png"));
}

fn write_png(scene: &Scene, path: &str) {
    match png_export::scene_to_png(scene, |_| None) {
        Ok(bytes) => {
            match fs::write(path, bytes) {
                Ok(()) => println!("wrote {path}"),
                Err(err) => eprintln!("{err}"),
            }
        }
        Err(err) => eprintln!("{err}"),
    }
}

fn install_font(ctx: &egui::Context) {
    let Ok(bytes) = fs::read(r"C:\Windows\Fonts\simhei.ttf") else {
        return;
    };
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("simhei".to_owned(), FontData::from_owned(bytes).into());
    fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "simhei".to_owned());
    fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "simhei".to_owned());
    ctx.set_fonts(fonts);
}

struct App {
    doc: Document,
    warnings: Vec<String>,
    selected_person: Option<String>,
    selected_symbol: Option<u64>,
    selected_mark: Option<Mark>,
    tool: Tool,
    line_style: String,
    draft: Option<Draft>,
    pan: Vec2,
    zoom: f32,
    fit: bool,
    drag: Drag,
    message: String,
    lang: Lang,
    icons: Option<icons::Library>,
    show_templates: bool,
    auto_align: bool,
    free_move: bool,
    adapt_spacing: bool,
    connect_nearby: bool,
    extra_family: bool,
    undo: Vec<Document>,
    clipboard: Option<Person>,
    text_undo: bool,
}

#[derive(Clone)]
enum Tool {
    Select,
    Line { dashed: bool },
}

struct Draft {
    from: Endpoint,
    bends: Vec<(f32, f32)>,
}

#[derive(Clone)]
enum Drag {
    None,
    Pan,
    Symbol(u64),
    Person(String),
    /// A line being pulled out by hand. `side` is the port it leaves from: 0 auto, 1 left, 2 right, 3 top, 4 bottom.
    Wire { from: Endpoint, at: (f32, f32), side: u8 },
    /// Drag an added line to choose its one turn: horizontal first, or vertical first.
    Turn(u64),
}

#[derive(Clone)]
enum TemplateAction {
    Style(ChartStyle),
    Story(&'static str),
}

#[derive(Clone)]
enum Mark {
    Couple(String, String),
    Child(String),
    Anno(u64),
}

impl App {
    fn from_family(fam: Family, style: ChartStyle) -> Self {
        let id = fam.id.clone();
        Self {
            doc: Document { families: vec![fam], current: id, style },
            warnings: Vec::new(),
            selected_person: None,
            selected_symbol: None,
            selected_mark: None,
            tool: Tool::Select,
            line_style: String::new(),
            draft: None,
            pan: Vec2::new(16.0, 16.0),
            zoom: 1.0,
            fit: true,
            drag: Drag::None,
            message: "Sample loaded. Generated people stay where the layout puts them. Drag a symbol from the left onto the chart.".into(),
            lang: Lang::En,
            icons: None,
            show_templates: false,
            auto_align: true,
            free_move: false,
            adapt_spacing: true,
            connect_nearby: false,
            extra_family: false,
            undo: Vec::new(),
            clipboard: None,
            text_undo: true,
        }
    }

    fn tr(&self, en: &str, zh: &str) -> String {
        match self.lang {
            Lang::En => en.to_string(),
            Lang::Zh => zh.to_string(),
        }
    }

    fn say(&mut self, en: &str, zh: &str) {
        self.message = self.tr(en, zh);
    }

    fn keep_ui(mut self, lang: Lang, icons: Option<icons::Library>) -> Self {
        self.lang = lang;
        self.icons = icons;
        self
    }

    fn from_sample_carrier() -> Self {
        Self::from_family(model::sample_carrier(), ChartStyle::Numbered)
    }

    fn scene(&self) -> Scene {
        if self.doc.families.is_empty() {
            return Scene { ops: Vec::new(), width: 400.0, height: 300.0 };
        }
        let layouts: Vec<layout::Layout> = self.doc.families.iter().map(layout::layout_family).collect();
        let mut pos = std::collections::HashMap::new();
        for lay in &layouts {
            for n in &lay.nodes {
                pos.insert(n.id.clone(), (n.x, n.y));
            }
        }
        let mut ops = Vec::new();
        let mut width = 400.0f32;
        let mut height = 300.0f32;
        let mut drew_legend = false;
        for (fam, lay) in self.doc.families.iter().zip(layouts.iter()) {
            let legend = fam.id == self.doc.current && !drew_legend;
            if legend {
                drew_legend = true;
            }
            let part = scene::build_scene_placed(fam, lay, self.doc.style, self.lang, legend, &pos);
            width = width.max(part.width);
            height = height.max(part.height);
            ops.extend(part.ops);
        }
        Scene { ops, width, height }
    }

    fn layout_now(&self) -> layout::Layout {
        self.doc.current_family().map(layout::layout_family).unwrap_or(layout::Layout {
            nodes: Vec::new(),
            marriages: Vec::new(),
            warnings: Vec::new(),
        })
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.icons.is_none() {
            self.icons = Some(icons::load(ctx));
            if self.icons.as_ref().map(|l| l.stamps.is_empty()).unwrap_or(true) {
                self.say("Symbol images were not found in icons/palette.", "没有找到 icons/palette 里的符号图。");
            }
        }
        let typing = ctx.memory(|m| m.focused().is_some());
        if !typing {
            let (cmd, c, v, z, del) = ctx.input(|i| {
                (
                    i.modifiers.command,
                    i.key_pressed(egui::Key::C),
                    i.key_pressed(egui::Key::V),
                    i.key_pressed(egui::Key::Z),
                    i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace),
                )
            });
            if cmd && c {
                self.copy_selection();
            } else if cmd && v {
                self.paste_selection();
            } else if cmd && z {
                self.undo_cmd();
            } else if del {
                if self.selected_mark.is_some() {
                    self.cancel_mark();
                } else if let Some(id) = self.selected_person.clone() {
                    self.delete_person(&id);
                } else if let Some(id) = self.selected_symbol {
                    self.delete_symbol(id);
                }
            }
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(self.tr("Pedigree", "家系图")));
        self.toolbar(ctx);
        self.palette(ctx);
        self.inspector(ctx);
        self.canvas(ctx);
        if self.show_templates {
            self.template_window(ctx);
        }
    }
}

impl App {
    fn toolbar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.menu_button(self.tr("File", "文件"), |ui| {
                    if ui.button(self.tr("Open pedigree", "打开家系")).clicked() {
                        ui.close_menu();
                        self.open_pedigree();
                    }
                    ui.menu_button(self.tr("Examples", "样例"), |ui| {
                        let examples = [
                            ("example1", "example1 Genehunter", "example1 基因猎人"),
                            ("example2", "example2 Simwalk", "example2 Simwalk"),
                            ("example3", "example3 Merlin", "example3 Merlin"),
                            ("example4", "example4 Allegro", "example4 Allegro"),
                            ("family1", "family-1 names and twins", "family-1 姓名与双胞胎"),
                            ("testsuite", "linkage test suite", "连锁测试集"),
                        ];
                        for (key, en, zh) in examples {
                            if ui.button(self.tr(en, zh)).clicked() {
                                ui.close_menu();
                                self.open_builtin_example(key);
                            }
                        }
                    });
                    ui.separator();
                    if ui.button(self.tr("Import data", "导入数据")).clicked() {
                        ui.close_menu();
                        self.import_data();
                    }
                    if ui.button(self.tr("Export JSON", "导出 JSON")).clicked() {
                        ui.close_menu();
                        self.save_document();
                    }
                    if ui.button(self.tr("Export TXT table", "导出 TXT 表格")).clicked() {
                        ui.close_menu();
                        self.export_table("txt");
                    }
                    if ui.button(self.tr("Export CSV", "导出 CSV")).clicked() {
                        ui.close_menu();
                        self.export_table("csv");
                    }
                    if ui.button(self.tr("Export Excel", "导出 Excel")).clicked() {
                        ui.close_menu();
                        self.export_table("xlsx");
                    }
                    ui.separator();
                    if ui.button(self.tr("Export PNG", "导出 PNG")).clicked() {
                        ui.close_menu();
                        self.export_png();
                    }
                    if ui.button(self.tr("Export SVG", "导出 SVG")).clicked() {
                        ui.close_menu();
                        self.export_svg();
                    }
                    if ui.button(self.tr("Export PDF", "导出 PDF")).clicked() {
                        ui.close_menu();
                        self.export_pdf();
                    }
                });
                if ui.button(self.tr("Templates", "模板")).clicked() {
                    self.show_templates = true;
                }
                if ui.button(self.tr("Space the whole chart", "全图调整间距")).clicked() {
                    self.space_chart();
                }
                let snap = self.tr("Snap into place", "自动回正");
                let free = self.tr("Free move", "自由移动");
                ui.checkbox(&mut self.auto_align, snap);
                ui.checkbox(&mut self.free_move, free);
                ui.menu_button(self.tr("Settings", "设置"), |ui| {
                    if ui.button(self.tr("Fit", "适应窗口")).clicked() {
                        self.fit = true;
                        ui.close_menu();
                    }
                    if ui.button(if self.lang == Lang::En { "中文" } else { "English" }).clicked() {
                        self.lang = if self.lang == Lang::En { Lang::Zh } else { Lang::En };
                        ui.close_menu();
                    }
                    ui.separator();
                    let align = self.tr("Snap into place", "自动回正");
                    let free = self.tr("Free move", "自由移动");
                    let spacing = self.tr("Adapt the position", "自适应调整位置");
                    let connect = self.tr("Connect to a nearby person", "自动连接到附近");
                    let extra = self.tr("Start another family", "建立额外家系");
                    ui.checkbox(&mut self.auto_align, align);
                    ui.checkbox(&mut self.free_move, free);
                    ui.checkbox(&mut self.adapt_spacing, spacing);
                    ui.checkbox(&mut self.connect_nearby, connect);
                    ui.checkbox(&mut self.extra_family, extra);
                });
                if self.doc.families.len() > 1 {
                    let ids: Vec<String> = self.doc.families.iter().map(|f| f.id.clone()).collect();
                    let current = self.doc.current.clone();
                    egui::ComboBox::from_id_salt("family")
                        .selected_text(&current)
                        .show_ui(ui, |ui| {
                            for id in ids {
                                if ui.selectable_label(current == id, &id).clicked() {
                                    self.doc.current = id.clone();
                                    self.selected_person = None;
                                }
                            }
                        });
                }
            });
            if !self.message.is_empty() {
                ui.label(&self.message);
            }
        });
    }

    fn load_sample(&mut self, fam: Family, style: ChartStyle) {
        let lang = self.lang;
        let icons = self.icons.take();
        let align = self.auto_align;
        let free = self.free_move;
        let spacing = self.adapt_spacing;
        let connect = self.connect_nearby;
        let extra = self.extra_family;
        *self = App::from_family(fam, style).keep_ui(lang, icons);
        self.auto_align = align;
        self.free_move = free;
        self.adapt_spacing = spacing;
        self.connect_nearby = connect;
        self.extra_family = extra;
        self.say(
            "Sample loaded. Generated people stay where the layout puts them. Drag a symbol from the left onto the chart.",
            "已载入示例。自动生成的人不能拖动。从左侧把符号拖到图上。",
        );
    }

    fn template_window(&mut self, ctx: &egui::Context) {
        let mut open = true;
        let title = self.tr("Templates", "模板");
        egui::Window::new(title)
            .collapsible(false)
            .resizable(true)
            .default_width(640.0)
            .default_height(640.0)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .open(&mut open)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.label(self.tr(
                        "Pick a drawing style, a classic family, or an inheritance pattern.",
                        "可选画法、经典家系，或一种遗传方式。",
                    ));
                    ui.add_space(6.0);
                    ui.strong(self.tr("Drawing styles", "画法"));
                    let rows = [
                        (ChartStyle::BlackWhite, "Black and white", "黑白已故图", "Hollow or solid. A slash means the person died.", "空心或实心，斜杠表示已故。"),
                        (ChartStyle::Numbered, "IDs, carrier, unknown", "编号、携带、未知", "A number under each symbol. Hatch means carrier, a question mark means unknown.", "符号下写编号。斜线是携带，问号是未知。"),
                        (ChartStyle::SexColored, "Sex colors", "按性别着色", "Red circle, blue square. Solid means affected. A diamond shows how many people.", "女红男蓝，实心表示患病。菱形里写人数。"),
                        (ChartStyle::Diabetes, "Diabetes", "糖尿病扇形", "A green corner means affected. A gray dot means carrier.", "右上角绿色表示患病，中心灰点表示携带。"),
                    ];
                    for (style, en, zh, detail_en, detail_zh) in rows {
                        self.template_row(ui, en, zh, detail_en, detail_zh, TemplateAction::Style(style));
                    }
                    ui.add_space(8.0);
                    ui.strong(self.tr("Classic families", "经典家系"));
                    let classic = [
                        ("honglou", "Dream of the Red Chamber", "红楼梦", "The Xue, Wang, and Jia households, including Jia Baoyu and Lin Daiyu.", "薛府、王府、贾府。含贾宝玉、林黛玉。"),
                        ("sanguo", "Three Kingdoms", "三国", "Cao Wei, Shu Han, and Eastern Wu.", "曹魏、蜀汉、东吴。"),
                    ];
                    for (key, en, zh, detail_en, detail_zh) in classic {
                        self.template_row(ui, en, zh, detail_en, detail_zh, TemplateAction::Story(key));
                    }
                    ui.add_space(8.0);
                    ui.strong(self.tr("Disease inheritance", "致病遗传"));
                    let disease = [
                        ("ad", "Autosomal dominant", "常染色体显性", "An affected parent. Children of both sexes can be affected. Solid means affected.", "父母一方患病。子女不论男女都可能患病。实心表示患病。"),
                        ("ar", "Autosomal recessive", "常染色体隐性", "Both parents are carriers. Hatch means carrier, solid means affected.", "父母都是携带者。斜线是携带，实心是患病。"),
                        ("xr", "X-linked recessive", "X连锁隐性", "A carrier mother can have affected sons. An affected father passes it to daughters as carriers.", "携带者母亲可有患病儿子。患病父亲把携带传给女儿。"),
                        ("xd", "X-linked dominant", "X连锁显性", "An affected father passes it to every daughter and to no son.", "患病父亲传给所有女儿，不传给儿子。"),
                        ("mito", "Mitochondrial", "线粒体遗传", "An affected mother passes it to every child. An affected father passes it to none.", "患病母亲传给所有子女。患病父亲不传。"),
                        ("y", "Y-linked", "Y连锁", "An affected father passes it to every son and to no daughter.", "患病父亲传给所有儿子，不传给女儿。"),
                    ];
                    for (key, en, zh, detail_en, detail_zh) in disease {
                        self.template_row(ui, en, zh, detail_en, detail_zh, TemplateAction::Story(key));
                    }
                    ui.add_space(8.0);
                    ui.strong(self.tr("Common traits, not diseases", "常见非致病遗传"));
                    let benign = [
                        ("abo", "ABO blood type", "ABO血型", "A parent and a B parent can have A, B, AB, and O children. The name is the type.", "A型与B型的子女可以是 A、B、AB、O。名称就是血型。"),
                        ("dimple", "Dimples", "酒窝", "A common dominant trait. Solid means the person has dimples. This is not a disease.", "常见显性性状。实心表示有酒窝，不是疾病。"),
                        ("earlobe", "Free earlobes", "游离耳垂", "A common dominant trait. Solid means free earlobes, hollow means attached.", "常见显性性状。实心是游离耳垂，空心是附着。"),
                    ];
                    for (key, en, zh, detail_en, detail_zh) in benign {
                        self.template_row(ui, en, zh, detail_en, detail_zh, TemplateAction::Story(key));
                    }
                });
            });
        self.show_templates = open && self.show_templates;
    }

    fn template_row(&mut self, ui: &mut egui::Ui, en: &str, zh: &str, detail_en: &str, detail_zh: &str, action: TemplateAction) {
        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.strong(if self.lang == Lang::Zh { zh } else { en });
                    ui.label(if self.lang == Lang::Zh { detail_zh } else { detail_en });
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match action {
                    TemplateAction::Style(style) => {
                        if ui.button(self.tr("Load sample", "载入示例")).clicked() {
                            self.use_template(style, true);
                        }
                        if ui.button(self.tr("Use this style", "用这个样式")).clicked() {
                            self.use_template(style, false);
                        }
                    }
                    TemplateAction::Story(key) => {
                        if ui.button(self.tr("Open", "打开")).clicked() {
                            self.use_story(key);
                        }
                    }
                });
            });
        });
    }

    fn use_story(&mut self, key: &str) {
        let Some((fam, style)) = stories::story(key) else { return };
        self.load_sample(fam, style);
        self.say(
            "Template opened. Names sit under the symbols. Solid or hatch follows that inheritance pattern.",
            "已打开模板。名字写在符号下面。实心或斜线按这种遗传方式来画。",
        );
    }

    fn use_template(&mut self, style: ChartStyle, sample: bool) {
        if sample || self.doc.families.is_empty() {
            let fam = match style {
                ChartStyle::BlackWhite => model::sample_deceased(),
                ChartStyle::Numbered => model::sample_carrier(),
                ChartStyle::SexColored => model::sample_sex_colored(),
                ChartStyle::Diabetes => model::sample_diabetes(),
            };
            self.load_sample(fam, style);
            return;
        }
        self.doc.style = style;
        self.fit = true;
        self.show_templates = false;
        self.say("This style now draws the current family.", "当前这家人已按这个样式来画。");
    }

    fn palette(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("palette").resizable(true).default_width(196.0).show(ctx, |ui| {
            ui.heading(self.tr("Symbols", "符号"));
            ui.label(self.tr("Drag a picture onto the chart.", "把图像拖到图上。"));
            if ui.selectable_label(matches!(self.tool, Tool::Select), self.tr("Select", "选择")).clicked() {
                self.tool = Tool::Select;
                self.draft = None;
            }
            let lang = self.lang;
            egui::ScrollArea::vertical().drag_to_scroll(false).show(ui, |ui| {
                ui.label(self.tr("People and marks", "人和标记"));
                self.icon_grid(ui, lang, false);
                ui.separator();
                ui.label(self.tr("Lines", "线条"));
                self.icon_grid(ui, lang, true);
            });
            ui.separator();
            ui.label(self.tr("Connectors", "连接线"));
            if ui.selectable_label(matches!(self.tool, Tool::Line { dashed: false }) && self.line_style.is_empty(), self.tr("Solid", "实线")).clicked() {
                self.tool = Tool::Line { dashed: false };
                self.line_style.clear();
                self.draft = None;
            }
            if ui.selectable_label(matches!(self.tool, Tool::Line { dashed: true }) && self.line_style.is_empty(), self.tr("Dashed", "虚线")).clicked() {
                self.tool = Tool::Line { dashed: true };
                self.line_style.clear();
                self.draft = None;
            }
            if ui.selectable_label(self.arrow_armed(), self.tr("Arrow", "箭头")).clicked() {
                self.tool = Tool::Line { dashed: false };
                self.line_style = "116-黑色箭头线.svg".into();
                self.draft = None;
                self.say(
                    "Click the tail, then click the person or the empty spot the arrow points at.",
                    "先点箭头的尾，再点箭头指向的人或空白处。",
                );
            }
            ui.label(self.tr(
                "Drag from a person to pull a line. New line is optional. Same row stays horizontal. Up or down drops, crosses once, then drops.",
                "直接从人身上拖就能拉线，不必先点新增线段。同一排是横线。上下则先垂下，再拉一条横杠，再垂下。",
            ));
        });
    }

    fn icon_grid(&mut self, ui: &mut egui::Ui, lang: Lang, lines: bool) {
        let files: Vec<(String, String)> = {
            let Some(lib) = self.icons.as_ref() else {
                ui.label(self.tr("Loading…", "正在载入…"));
                return;
            };
            lib.stamps
                .iter()
                .filter(|s| (s.number >= 84) == lines)
                .map(|s| (s.file.clone(), icons::tip(s, lang).to_string()))
                .collect()
        };
        if files.is_empty() {
            ui.label(self.tr("No images.", "没有图像。"));
            return;
        }
        let columns = 3;
        egui::Grid::new(if lines { "line-icons" } else { "symbol-icons" }).spacing([6.0, 8.0]).show(ui, |ui| {
            for (i, (file, tip)) in files.iter().enumerate() {
                let handle = self.icons.as_ref().and_then(|lib| lib.get(file)).map(|s| s.handle.clone());
                if let Some(handle) = handle {
                    let file_for_drag = file.clone();
                    let caption = tip.clone();
                    ui.vertical(|ui| {
                        ui.dnd_drag_source(egui::Id::new(("stamp", file)), file_for_drag, |ui| {
                            ui.add(egui::Image::new(&handle).max_size(Vec2::splat(44.0)));
                        });
                        ui.add(egui::Label::new(egui::RichText::new(caption).size(10.0)).truncate());
                    });
                }
                if (i + 1) % columns == 0 {
                    ui.end_row();
                }
            }
        });
    }

    fn inspector(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("inspector").exact_width(270.0).show(ctx, |ui| {
            ui.heading(self.tr("Properties", "属性"));
            self.sample_list(ui);
            ui.separator();
            if let Some(mark) = self.selected_mark.clone() {
                if self.selected_person.is_none() && self.selected_symbol.is_none() {
                    ui.label(match &mark {
                        Mark::Couple(_, _) => self.tr("Marriage line", "配偶线"),
                        Mark::Child(_) => self.tr("Parent line", "亲子线"),
                        Mark::Anno(_) => self.tr("Added line", "后加线段"),
                    });
                    ui.label(self.tr("Change this line", "变换线型"));
                    self.style_choices(ui);
                    if ui.button(self.tr("Remove this line", "取消这条线段")).clicked() {
                        self.cancel_mark();
                    }
                    return;
                }
            }
            if let Some(id) = self.selected_symbol {
                let mut text = self.doc.current_family().and_then(|f| f.symbols.iter().find(|s| s.id == id)).map(|s| s.text.clone()).unwrap_or_default();
                let icon_name = self.doc.current_family().and_then(|f| f.symbols.iter().find(|s| s.id == id)).map(|s| s.icon.clone()).unwrap_or_default();
                ui.label(self.tr(&format!("Added symbol {id}"), &format!("后加符号 {id}")));
                if let Some(handle) = self.icons.as_ref().and_then(|lib| lib.get(&icon_name)).map(|s| s.handle.clone()) {
                    ui.add(egui::Image::new(&handle).max_size(Vec2::splat(48.0)));
                }
                ui.label(self.tr("Caption", "文字"));
                if ui.text_edit_multiline(&mut text).changed() {
                    if let Some(s) = self.doc.current_family_mut().and_then(|f| f.symbols.iter_mut().find(|s| s.id == id)) {
                        s.text = text;
                    }
                }
                if ui.button(self.tr("Delete this symbol", "删除这个符号")).clicked() {
                    self.delete_symbol(id);
                }
                return;
            }
            let Some(pid) = self.selected_person.clone() else {
                ui.label(self.tr("Click a person, or a symbol you added.", "点一个人，或点后加的符号。"));
                if !self.warnings.is_empty() {
                    ui.separator();
                    ui.label(self.tr("Import notes", "读入提示"));
                    for w in &self.warnings {
                        ui.label(w);
                    }
                }
                return;
            };
            let Some(mut person) = self.doc.current_family().and_then(|f| f.person(&pid)).cloned() else {
                return;
            };
            ui.horizontal(|ui| {
                ui.label(self.tr(&format!("Person {}", person.id), &format!("个体 {}", person.id)));
                if ui.button(self.tr("Spacing", "间距")).clicked() {
                    let id = person.id.clone();
                    self.space_one(&id);
                }
            });
            ui.label(self.tr("Name", "名称"));
            let name_edit = ui.text_edit_singleline(&mut person.name);
            if !name_edit.has_focus() {
                self.text_undo = true;
            }
            if self.doc.style == ChartStyle::SexColored && person.sex == Sex::Unknown {
                ui.label(self.tr("On this chart the name is the number inside the diamond.", "这张图里，显示名写在菱形中间，用来表示人数。"));
            }
            ui.horizontal(|ui| {
                ui.label(self.tr("Sex", "性别"));
                ui.selectable_value(&mut person.sex, Sex::Male, self.tr("Male", "男"));
                ui.selectable_value(&mut person.sex, Sex::Female, self.tr("Female", "女"));
                ui.selectable_value(&mut person.sex, Sex::Unknown, self.tr("Unknown", "未知"));
            });
            ui.label(self.tr("Symbol", "符号"));
            ui.label(self.tr(
                "Sex is only male, female, or unknown. The symbol can be any picture from the left list.",
                "性别只有男、女、未知。符号可以换成左侧的每一种。",
            ));
            let choices: Vec<(String, String, egui::TextureHandle)> = self
                .icons
                .as_ref()
                .map(|lib| {
                    lib.stamps
                        .iter()
                        .filter(|s| s.number < 84)
                        .map(|s| (s.file.clone(), icons::tip(s, self.lang).to_string(), s.handle.clone()))
                        .collect()
                })
                .unwrap_or_default();
            egui::ScrollArea::vertical().id_salt("pick-symbol").max_height(220.0).show(ui, |ui| {
                for (file, tip, handle) in &choices {
                    let on = person.icon == *file;
                    ui.horizontal(|ui| {
                        ui.add(egui::Image::new(handle).max_size(Vec2::splat(32.0)));
                        if ui.selectable_label(on, tip).clicked() {
                            person.icon = file.clone();
                            person.sex = sex_of_icon(file);
                        }
                    });
                }
            });
            ui.label(self.tr("Condition", "病例"));
            ui.horizontal_wrapped(|ui| {
                for status in [Status::Unaffected, Status::Affected, Status::Carrier, Status::Unknown] {
                    ui.selectable_value(&mut person.status, status, status_label(status, self.lang));
                }
            });
            ui.checkbox(&mut person.deceased, self.tr("Deceased", "已故"));
            let ids: Vec<String> = self.doc.current_family().map(|f| f.people.iter().map(|p| p.id.clone()).filter(|id| id != &pid).collect()).unwrap_or_default();
            let none = self.tr("None", "无");
            let father = self.tr("Father", "父亲");
            let mother = self.tr("Mother", "母亲");
            let old_father = person.father.clone();
            let old_mother = person.mother.clone();
            parent_combo(ui, &father, &mut person.father, &ids, &none);
            parent_combo(ui, &mother, &mut person.mother, &ids, &none);
            let parents_changed = person.father != old_father || person.mother != old_mother;
            let new_parents = (person.father.clone(), person.mother.clone());
            let stored = self.doc.current_family().and_then(|f| f.person(&pid)).cloned();
            let changed = stored.as_ref().is_some_and(|s| {
                s.name != person.name || s.sex != person.sex || s.status != person.status || s.deceased != person.deceased || s.father != person.father || s.mother != person.mother || s.icon != person.icon
            });
            let text_only = stored.as_ref().is_some_and(|s| s.name != person.name && s.sex == person.sex && s.status == person.status && s.deceased == person.deceased && s.father == person.father && s.mother == person.mother && s.icon == person.icon);
            if changed && (!text_only || self.text_undo) {
                self.checkpoint();
                if text_only {
                    self.text_undo = false;
                }
            }
            if let Some(dst) = self.doc.current_family_mut().and_then(|f| f.person_mut(&pid)) {
                *dst = person.clone();
            }
            if self.person_is_loose(&pid) || self.linked_to_person(&pid) {
                ui.separator();
                ui.label(self.tr("Nearby line", "附近连接线"));
                if ui.button(self.tr("Connect to nearby", "自动连接到附近")).clicked() {
                    if let Some(near) = self.nearest_to(&pid) {
                        self.checkpoint();
                        self.connect_people(&pid, &near);
                    } else {
                        self.say("Nobody is nearby.", "附近没有可以连接的人。");
                    }
                }
                if ui.button(self.tr("Do not connect", "不连接")).clicked() {
                    self.checkpoint();
                    self.disconnect_person(&pid);
                }
            }
            if parents_changed {
                if let (Some(a), Some(b)) = new_parents {
                    if let Some(fam) = self.doc.current_family_mut() {
                        fam.add_couple(&a, &b);
                    }
                }
            }
            let siblings = self.doc.current_family().map(|f| {
                let me = f.person(&pid);
                let father = me.and_then(|p| p.father.clone());
                let mother = me.and_then(|p| p.mother.clone());
                match (father, mother) {
                    (Some(father), Some(mother)) => f
                        .people
                        .iter()
                        .filter(|p| p.id != pid && p.father.as_deref() == Some(father.as_str()) && p.mother.as_deref() == Some(mother.as_str()))
                        .map(|p| p.id.clone())
                        .collect::<Vec<_>>(),
                    _ => Vec::new(),
                }
            }).unwrap_or_default();
            if !siblings.is_empty() {
                ui.separator();
                ui.label(self.tr("Twins share one fork.", "双胎从同一点分出。"));
                let partners = self.doc.current_family().map(|f| f.twin_partners(&pid)).unwrap_or_default();
                for sib in &siblings {
                    let mut on = partners.iter().any(|p| p == sib);
                    if ui.checkbox(&mut on, sib).changed() {
                        if let Some(fam) = self.doc.current_family_mut() {
                            fam.set_twin(&pid, sib, on);
                        }
                    }
                }
            }
            ui.separator();
            if ui.button(self.tr("New line", "新增线段")).clicked() {
                self.tool = Tool::Line { dashed: false };
                self.draft = Some(Draft { from: Endpoint::Person(pid.clone()), bends: Vec::new() });
                self.say(
                    "Drag from this person to someone above or beside them. The line stays horizontal, or turns once.",
                    "从这个人拉到上面或旁边的人。线只走横向，或只拐一次直角。",
                );
            }
            if ui.button(self.tr("Add spouse", "添加配偶")).clicked() {
                self.add_spouse(&pid);
            }
            if ui.button(self.tr("Add child", "添加子女")).clicked() {
                self.add_child(&pid);
            }
            if ui.button(self.tr("Delete this person", "删除这个人")).clicked() {
                self.delete_person(&pid);
            }
        });
    }

    fn canvas(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| {
            let rect = ui.max_rect();
            let response = ui.interact(rect, ui.id().with("canvas"), Sense::click_and_drag());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 0.0, Color32::WHITE);
            let scene = self.scene();
            if self.fit {
                let zx = (rect.width() - 28.0) / scene.width.max(1.0);
                let zy = (rect.height() - 28.0) / scene.height.max(1.0);
                self.zoom = zx.min(zy).clamp(0.15, 1.8);
                self.pan = Vec2::new(14.0, 14.0);
                self.fit = false;
            }
            let zoom = self.zoom;
            let pan = self.pan;
            let to_screen = |x: f32, y: f32| -> Pos2 { rect.min + pan + Vec2::new(x, y) * zoom };
            for op in &scene.ops {
                paint_op(&painter, op, zoom, to_screen, self.icons.as_ref());
            }
            if let Some(file) = response.dnd_hover_payload::<String>() {
                if stamp_number(&file) < 84 && self.auto_align {
                    if let Some(pos) = ui.input(|i| i.pointer.hover_pos()) {
                        let world = screen_to_world(pos, rect, pan, zoom);
                        let plan = plan_place(&self.node_list(None), world, None, true, self.adapt_spacing);
                        let c = to_screen(plan.x, plan.y);
                        painter.circle_stroke(c, (18.0 * zoom).max(12.0), Stroke::new(1.6_f32, Color32::from_rgb(140, 40, 180)));
                    }
                }
            }
            if let Some(file) = response.dnd_release_payload::<String>() {
                if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                    let world = screen_to_world(pos, rect, self.pan, self.zoom);
                    self.drop_palette(&file, world);
                }
            }
            if response.hovered() {
                let scroll = ui.input(|i| i.smooth_scroll_delta.y);
                if scroll.abs() > 0.0 {
                    self.zoom = (self.zoom * (1.0 + scroll * 0.001)).clamp(0.35, 2.4);
                }
            }
            if response.drag_started() {
                if let Some(pos) = response.interact_pointer_pos() {
                    let world = screen_to_world(pos, rect, pan, zoom);
                    self.drag = if let Some((from, side)) = self.hit_port(world) {
                        Drag::Wire { from, at: world, side }
                    } else if let Some(id) = self.hit_any_person(world) {
                        if self.free_move || self.person_is_loose(&id) {
                            self.checkpoint();
                            if self.free_move {
                                self.freeze_all();
                            }
                            self.focus_person(&id);
                            Drag::Person(id)
                        } else {
                            let from = Endpoint::Person(id);
                            let side = self.side_of(&from, world);
                            Drag::Wire { from, at: world, side }
                        }
                    } else if matches!(self.tool, Tool::Line { .. }) {
                        let from = if let Some(id) = hit_symbol(self.doc.current_family(), world) {
                            Endpoint::Symbol(id)
                        } else if let Some(id) = self.hit_any_person(world) {
                            Endpoint::Person(id)
                        } else if let Some(draft) = &self.draft {
                            draft.from.clone()
                        } else {
                            Endpoint::Point(world.0, world.1)
                        };
                        let side = self.side_of(&from, world);
                        Drag::Wire { from, at: world, side }
                    } else if let Some((_, Mark::Anno(id))) = self.hit_any_line(world) {
                        self.begin_pull(id, world)
                    } else if let Some(id) = hit_symbol(self.doc.current_family(), world) {
                        self.checkpoint();
                        Drag::Symbol(id)
                    } else {
                        Drag::Pan
                    };
                }
            }
            if response.dragged() {
                let delta = response.drag_delta();
                let drag = self.drag.clone();
                match drag {
                    Drag::Pan => self.pan += delta,
                    Drag::Symbol(id) => {
                        if let Some(s) = self.doc.current_family_mut().and_then(|f| f.symbols.iter_mut().find(|s| s.id == id)) {
                            s.x += delta.x / self.zoom;
                            s.y += delta.y / self.zoom;
                        }
                    }
                    Drag::Person(id) => {
                        let fid = self.family_id_of(&id);
                        if let Some(fid) = fid {
                            if let Some(fam) = self.doc.families.iter_mut().find(|f| f.id == fid) {
                                if let Some((x, y)) = fam.pin_of(&id) {
                                    fam.set_pin(&id, x + delta.x / self.zoom, y + delta.y / self.zoom);
                                }
                            }
                        }
                    }
                    Drag::Wire { from, side, .. } => {
                        if let Some(pos) = response.interact_pointer_pos() {
                            let at = screen_to_world(pos, rect, pan, zoom);
                            self.drag = Drag::Wire { from, at, side };
                        }
                    }
                    Drag::Turn(id) => {
                        if let Some(pos) = response.interact_pointer_pos() {
                            let at = screen_to_world(pos, rect, pan, zoom);
                            self.choose_turn(id, at);
                        }
                    }
                    Drag::None => {}
                }
            }
            let mut pulled = false;
            if response.drag_stopped() {
                match self.drag.clone() {
                    Drag::Person(id) => {
                        if self.free_move {
                            self.say("Moved freely. Turn Free move off when the chart should stay arranged.", "已自由移动。需要保持排列时，关掉自由移动。");
                        } else {
                            self.settle_person(&id);
                        }
                    }
                    Drag::Wire { from, at, side } => {
                        let start = self.endpoint_xy(&from).unwrap_or(at);
                        if dist(start, at) > 8.0 {
                            let dashed = matches!(self.tool, Tool::Line { dashed: true });
                            self.finish_wire(from, at, side, dashed);
                            pulled = true;
                        }
                    }
                    _ => {}
                }
                self.drag = Drag::None;
            }
            if response.clicked() && !pulled {
                if let Some(pos) = response.interact_pointer_pos() {
                    let world = screen_to_world(pos, rect, self.pan, self.zoom);
                    self.on_click(world);
                }
            }
            let wire = if let Drag::Wire { from, at, side } = &self.drag { Some((from.clone(), *at, *side)) } else { None };
            if let Some((from, at, side)) = wire {
                let preview = self.wire_preview(&from, at, side);
                if preview.len() >= 2 {
                    let pts: Vec<Pos2> = preview.iter().map(|p| to_screen(p.0, p.1)).collect();
                    painter.add(egui::Shape::line(pts, Stroke::new((2.2 * zoom).max(1.6), Color32::from_rgb(140, 40, 180))));
                }
            }
            self.paint_ports(&painter, &to_screen, zoom);
            self.paint_edit_guides(&painter, &to_screen, zoom);
        });
    }

    fn paint_edit_guides(&self, painter: &egui::Painter, to_screen: &impl Fn(f32, f32) -> Pos2, zoom: f32) {
        let Some(mark) = &self.selected_mark else { return };
        let pos = self.sheet_pos();
        let stroke = Stroke::new((3.2 * zoom).max(2.0), Color32::from_rgb(140, 40, 180));
        for fam in &self.doc.families {
            let lay = layout::layout_family(fam);
            for seg in line_segments(fam, &lay, &pos) {
                if marks_match(&seg.mark, mark) {
                    painter.line_segment([to_screen(seg.a.0, seg.a.1), to_screen(seg.b.0, seg.b.1)], stroke);
                }
            }
        }
        if let Mark::Anno(id) = mark {
            if let Some(pts) = self.anno_poly(*id) {
                if pts.len() >= 4 {
                    let mid = ((pts[1].0 + pts[2].0) / 2.0, (pts[1].1 + pts[2].1) / 2.0);
                    let rect = Rect::from_center_size(to_screen(mid.0, mid.1), Vec2::splat((8.0 * zoom).max(6.0)));
                    painter.rect_filled(rect, 1.0, Color32::from_rgb(20, 120, 220));
                }
            }
        }
    }

    fn paint_ports(&self, painter: &egui::Painter, to_screen: &impl Fn(f32, f32) -> Pos2, zoom: f32) {
        let Some(center) = self.selected_center() else { return };
        let color = Color32::from_rgb(20, 140, 220);
        let rect = Rect::from_center_size(to_screen(center.0, center.1), Vec2::splat((layout::SYMBOL + 16.0) * zoom));
        painter.rect_stroke(rect, 2.0, Stroke::new(1.3_f32, color), egui::StrokeKind::Outside);
        for (_, p) in scene::ports(center) {
            painter.circle_filled(to_screen(p.0, p.1), (5.5 * zoom).max(4.0), color);
        }
        for mid in self.marriage_middles_of_selected() {
            painter.circle_filled(to_screen(mid.0, mid.1), (6.5 * zoom).max(5.0), color);
        }
    }

    fn selected_center(&self) -> Option<(f32, f32)> {
        if let Some(id) = &self.selected_person {
            return self.pin_of_any(id);
        }
        if let Some(id) = self.selected_symbol {
            return self.endpoint_xy(&Endpoint::Symbol(id));
        }
        None
    }

    fn hit_port(&self, world: (f32, f32)) -> Option<(Endpoint, u8)> {
        let mut best: Option<(f32, Endpoint, u8)> = None;
        let consider = |best: &mut Option<(f32, Endpoint, u8)>, d: f32, ep: Endpoint, side: u8| {
            if d <= 14.0 && best.as_ref().map(|(bd, _, _)| d < *bd).unwrap_or(true) {
                *best = Some((d, ep, side));
            }
        };
        for fam in &self.doc.families {
            let lay = layout::layout_family(fam);
            for n in &lay.nodes {
                for (side, p) in scene::ports((n.x, n.y)) {
                    consider(&mut best, dist(p, world), Endpoint::Person(n.id.clone()), side);
                }
            }
            for m in &lay.marriages {
                let Some(na) = lay.node(&m.a) else { continue };
                let Some(nb) = lay.node(&m.b) else { continue };
                let mid = ((na.x + nb.x) / 2.0, (na.y + nb.y) / 2.0);
                consider(&mut best, dist(mid, world), Endpoint::Couple(m.a.clone(), m.b.clone()), 0);
            }
            for s in &fam.symbols {
                for (side, p) in scene::ports((s.x, s.y)) {
                    consider(&mut best, dist(p, world), Endpoint::Symbol(s.id), side);
                }
            }
        }
        best.map(|(_, ep, side)| (ep, side))
    }

    fn selected_marriage_ports(&self) -> Vec<(Endpoint, (f32, f32))> {
        let Some(id) = &self.selected_person else { return Vec::new() };
        let mut out = Vec::new();
        for fam in &self.doc.families {
            if fam.person(id).is_none() {
                continue;
            }
            let lay = layout::layout_family(fam);
            for m in &lay.marriages {
                if &m.a != id && &m.b != id {
                    continue;
                }
                let Some(na) = lay.node(&m.a) else { continue };
                let Some(nb) = lay.node(&m.b) else { continue };
                out.push((Endpoint::Couple(m.a.clone(), m.b.clone()), ((na.x + nb.x) / 2.0, (na.y + nb.y) / 2.0)));
            }
        }
        out
    }

    fn marriage_middles_of_selected(&self) -> Vec<(f32, f32)> {
        self.selected_marriage_ports().into_iter().map(|(_, p)| p).collect()
    }

    /// The open stretch between two spouses, where a child line normally drops.
    fn hit_couple_middle(&self, world: (f32, f32)) -> Option<Endpoint> {
        let mut best: Option<(f32, Endpoint)> = None;
        for fam in &self.doc.families {
            let lay = layout::layout_family(fam);
            for m in &lay.marriages {
                let Some(na) = lay.node(&m.a) else { continue };
                let Some(nb) = lay.node(&m.b) else { continue };
                let (left, right) = if na.x <= nb.x { (na, nb) } else { (nb, na) };
                let mid = ((left.x + right.x) / 2.0, (left.y + right.y) / 2.0);
                let gap = right.x - left.x > layout::SYMBOL + 4.0
                    && world.0 >= left.x + layout::HALF - 4.0
                    && world.0 <= right.x - layout::HALF + 4.0
                    && (world.1 - mid.1).abs() <= 24.0;
                let d = dist(world, mid);
                if (gap || d <= 16.0) && best.as_ref().map(|(bd, _)| d < *bd).unwrap_or(true) {
                    best = Some((d, Endpoint::Couple(m.a.clone(), m.b.clone())));
                }
            }
        }
        best.map(|(_, ep)| ep)
    }

    fn side_of(&self, end: &Endpoint, world: (f32, f32)) -> u8 {
        let Some(center) = self.endpoint_xy(end) else { return 0 };
        if matches!(end, Endpoint::Point(_, _) | Endpoint::Couple(_, _)) {
            return 0;
        }
        scene::ports(center)
            .into_iter()
            .min_by(|a, b| dist(a.1, world).partial_cmp(&dist(b.1, world)).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(side, _)| side)
            .unwrap_or(0)
    }

    fn aimed_side(&self, end: &Endpoint, world: (f32, f32)) -> u8 {
        let Some(center) = self.endpoint_xy(end) else { return 0 };
        scene::ports(center).into_iter().find(|(_, p)| dist(*p, world) <= 18.0).map(|(side, _)| side).unwrap_or(0)
    }

    fn wire_preview(&self, from: &Endpoint, at: (f32, f32), side: u8) -> Vec<(f32, f32)> {
        let Some(start) = self.endpoint_xy(from) else { return Vec::new() };
        if let Some(id) = hit_symbol(self.doc.current_family(), at) {
            if !matches!(from, Endpoint::Symbol(s) if *s == id) {
                if let Some(end) = self.endpoint_xy(&Endpoint::Symbol(id)) {
                    let to_side = self.aimed_side(&Endpoint::Symbol(id), at);
                    return scene::ortho_route(start, side, end, to_side);
                }
            }
        }
        if self.hit_any_person(at).is_none() {
            if let Some(ep) = self.hit_couple_middle(at) {
                if !matches!((from, &ep), (Endpoint::Couple(a, b), Endpoint::Couple(c, d)) if (a == c && b == d) || (a == d && b == c)) {
                    if let Some(end) = self.endpoint_xy(&ep) {
                        return if matches!(from, Endpoint::Point(_, _) | Endpoint::Couple(_, _)) {
                            vec![start, end]
                        } else {
                            scene::ortho_to_point(start, side, end)
                        };
                    }
                }
            }
        }
        if let Some(id) = self.hit_any_person_pad(at, 36.0) {
            if !matches!(from, Endpoint::Person(p) if p == &id) {
                if let Some(end) = self.pin_of_any(&id) {
                    let to_side = self.aimed_side(&Endpoint::Person(id), at);
                    return scene::ortho_route(start, side, end, to_side);
                }
            }
        }
        scene::ortho_to_point(start, side, at)
    }

    fn on_click(&mut self, world: (f32, f32)) {
        if self.hit_port(world).is_some() {
            return;
        }
        let symbol = hit_symbol(self.doc.current_family(), world);
        let person = if matches!(self.tool, Tool::Line { .. }) {
            self.hit_any_person_pad(world, 22.0)
        } else {
            self.hit_any_person(world)
        };
        match self.tool.clone() {
            Tool::Select => {
                if let Some(id) = symbol {
                    self.selected_symbol = Some(id);
                    self.selected_person = None;
                    self.selected_mark = None;
                } else if let Some(id) = person {
                    self.focus_person(&id);
                } else if let Some((fid, mark)) = self.hit_any_line(world) {
                    self.doc.current = fid;
                    self.selected_mark = Some(mark);
                    self.selected_person = None;
                    self.selected_symbol = None;
                } else {
                    self.selected_person = None;
                    self.selected_symbol = None;
                    self.selected_mark = None;
                }
            }
            Tool::Line { dashed } => {
                let arrow = self.arrow_armed();
                let target = if let Some(id) = symbol {
                    Some(Endpoint::Symbol(id))
                } else if let Some(id) = person {
                    Some(Endpoint::Person(id))
                } else if let Some(ep) = self.hit_couple_middle(world) {
                    Some(ep)
                } else if arrow {
                    Some(Endpoint::Point(world.0, world.1))
                } else {
                    None
                };
                if self.draft.is_none() {
                    if let Some(from) = target {
                        self.draft = Some(Draft { from, bends: Vec::new() });
                        self.say(
                            if arrow {
                                "Tail saved. Click the person or the spot the arrow points at."
                            } else {
                                "Start saved. Click the other person. The line stays horizontal, or turns once."
                            },
                            if arrow { "已记下箭尾。再点箭头指向的人或位置。" } else { "已记下起点。再点另一个人。线只走横向，或只拐一次直角。" },
                        );
                    } else {
                        self.say("Click a person or an added symbol first.", "请先点一个人或后加的符号作为起点。");
                    }
                } else if let Some(end) = target {
                    let draft = self.draft.take().unwrap();
                    if let (Endpoint::Person(a), Endpoint::Person(b)) = (&draft.from, &end) {
                        if a != b {
                            let style = self.active_style(dashed);
                            self.checkpoint();
                            self.connect_people_ex(a, b, &style, draft.bends.clone(), 0, 0);
                            self.tool = Tool::Select;
                            self.line_style.clear();
                            self.say(
                                "Line attached. You can change its style or cancel it. People stay where they are.",
                                "已连上附近的人。可以变换线型，也可以取消。人的位置不动。",
                            );
                        }
                    } else if self.doc.current_family().is_some() {
                        self.checkpoint();
                        let style = self.active_style(dashed);
                        let id = {
                            let fam = self.doc.current_family_mut().unwrap();
                            let id = fam.next_anno;
                            fam.next_anno += 1;
                            fam.connectors.push(Connector { id, from: draft.from, to: end, bends: draft.bends, from_side: 0, to_side: 0, dashed: style.is_empty() && dashed, style });
                            id
                        };
                        self.selected_mark = Some(Mark::Anno(id));
                        self.selected_person = None;
                        self.selected_symbol = None;
                        self.tool = Tool::Select;
                        self.line_style.clear();
                        self.say(if arrow { "Arrow added. Select it and press Delete to remove it." } else { "Line added." }, if arrow { "已加上箭头。选中后按 Delete 可删除。" } else { "已新增线段。" });
                    }
                } else {
                    self.say("Click the other person. Extra corners are not added.", "请点另一个人。不会再加多余的拐点。");
                }
            }
        }
    }

    fn endpoint_xy(&self, ep: &Endpoint) -> Option<(f32, f32)> {
        match ep {
            Endpoint::Person(id) => self.pin_of_any(id),
            Endpoint::Symbol(id) => self.doc.families.iter().find_map(|f| f.symbols.iter().find(|s| s.id == *id).map(|s| (s.x, s.y))),
            Endpoint::Point(x, y) => Some((*x, *y)),
            Endpoint::Couple(a, b) => {
                let pa = self.pin_of_any(a)?;
                let pb = self.pin_of_any(b)?;
                Some(((pa.0 + pb.0) / 2.0, (pa.1 + pb.1) / 2.0))
            }
        }
    }

    fn finish_wire(&mut self, from: Endpoint, at: (f32, f32), side: u8, dashed: bool) {
        let end = if let Some(id) = hit_symbol(self.doc.current_family(), at) {
            Endpoint::Symbol(id)
        } else if let Some(id) = self.hit_any_person(at) {
            Endpoint::Person(id)
        } else if let Some(ep) = self.hit_couple_middle(at) {
            ep
        } else if let Some(id) = self.hit_any_person_pad(at, 36.0) {
            Endpoint::Person(id)
        } else {
            Endpoint::Point(at.0, at.1)
        };
        let to_side = self.aimed_side(&end, at);
        if let (Endpoint::Person(a), Endpoint::Person(b)) = (&from, &end) {
            if a == b {
                return;
            }
            let style = self.active_style(dashed);
            self.checkpoint();
            self.connect_people_ex(a, b, &style, Vec::new(), side, to_side);
            self.tool = Tool::Select;
            self.line_style.clear();
            self.draft = None;
            self.say(
                "Line attached. It bends around to meet that person. Select it and press Delete to remove it.",
                "线已接上。它会拐弯过去，而不是斜着直连。选中后按 Delete 可删除。",
            );
            return;
        }
        if self.doc.current_family().is_none() {
            return;
        }
        self.checkpoint();
        let style = self.active_style(dashed);
        let id = {
            let fam = self.doc.current_family_mut().unwrap();
            let id = fam.next_anno;
            fam.next_anno += 1;
            fam.connectors.push(Connector {
                id,
                from,
                to: end,
                bends: Vec::new(),
                from_side: side,
                to_side,
                dashed: style.is_empty() && dashed,
                style,
            });
            id
        };
        self.selected_mark = Some(Mark::Anno(id));
        self.selected_person = None;
        self.selected_symbol = None;
        self.tool = Tool::Select;
        self.line_style.clear();
        self.draft = None;
        self.say("Line pulled out. It turns a corner instead of running straight. Select it and press Delete to remove it.", "线已拉出来，走的是拐角而不是斜线。选中后按 Delete 可删除。");
    }

    fn arrow_armed(&self) -> bool {
        matches!(self.tool, Tool::Line { .. }) && matches!(stamp_number(&self.line_style), 116 | 117)
    }

    fn active_style(&self, dashed: bool) -> String {
        if !self.line_style.is_empty() {
            self.line_style.clone()
        } else if dashed {
            "89-虚线.svg".to_string()
        } else {
            String::new()
        }
    }

    fn checkpoint(&mut self) {
        self.undo.push(self.doc.clone());
        if self.undo.len() > 40 {
            self.undo.remove(0);
        }
    }

    fn undo_cmd(&mut self) {
        let Some(prev) = self.undo.pop() else {
            self.say("Nothing to undo.", "没有可以撤销的操作。");
            return;
        };
        self.doc = prev;
        self.selected_person = None;
        self.selected_symbol = None;
        self.selected_mark = None;
        self.say("Undone.", "已撤销。");
    }

    fn copy_selection(&mut self) {
        let Some(id) = self.selected_person.clone() else {
            self.say("Select a person, then copy.", "先选中一个人，再复制。");
            return;
        };
        let Some(person) = self.family_of(&id).and_then(|f| f.person(&id)).cloned() else { return };
        self.clipboard = Some(person);
        self.say("Copied. Ctrl+V pastes a copy of this person only.", "已复制。Ctrl+V 只粘贴这一个。");
    }

    fn paste_selection(&mut self) {
        let Some(src) = self.clipboard.clone() else {
            self.say("Nothing to paste.", "没有可粘贴的内容。");
            return;
        };
        self.checkpoint();
        let (x, y) = self.pin_of_any(&src.id).unwrap_or((120.0, 120.0));
        let id = self.fresh_sheet_id();
        self.insert_person(&id, src.sex, src.deceased, x + 36.0, y + 36.0, &src.icon);
        if let Some(fam) = self.family_of_mut_id(&id) {
            if let Some(person) = fam.person_mut(&id) {
                person.name = src.name;
                person.status = src.status;
            }
        }
        self.focus_person(&id);
        self.say("Pasted. Only this copy moved. It is not connected.", "已粘贴。只多了这一个，没有连线。");
    }

    fn sheet_pos(&self) -> std::collections::HashMap<String, (f32, f32)> {
        let mut pos = std::collections::HashMap::new();
        for (id, x, y) in self.node_list(None) {
            pos.insert(id, (x, y));
        }
        pos
    }

    fn node_list(&self, skip: Option<&str>) -> Vec<(String, f32, f32)> {
        let mut nodes = Vec::new();
        for fam in &self.doc.families {
            let lay = layout::layout_family(fam);
            for n in lay.nodes {
                if skip == Some(n.id.as_str()) {
                    continue;
                }
                nodes.push((n.id, n.x, n.y));
            }
        }
        nodes
    }

    fn family_id_of(&self, id: &str) -> Option<String> {
        self.doc.families.iter().find(|f| f.person(id).is_some()).map(|f| f.id.clone())
    }

    fn family_of(&self, id: &str) -> Option<&model::Family> {
        self.doc.families.iter().find(|f| f.person(id).is_some())
    }

    fn family_of_mut_id(&mut self, id: &str) -> Option<&mut model::Family> {
        self.doc.families.iter_mut().find(|f| f.person(id).is_some())
    }

    fn pin_of_any(&self, id: &str) -> Option<(f32, f32)> {
        self.family_of(id).and_then(|f| f.pin_of(id)).or_else(|| {
            self.node_list(None).into_iter().find(|(n, _, _)| n == id).map(|(_, x, y)| (x, y))
        })
    }

    fn focus_person(&mut self, id: &str) {
        if let Some(fid) = self.family_id_of(id) {
            self.doc.current = fid;
        }
        self.selected_person = Some(id.to_string());
        self.selected_symbol = None;
        self.selected_mark = None;
        self.text_undo = true;
    }

    fn hit_any_person(&self, world: (f32, f32)) -> Option<String> {
        self.hit_any_person_pad(world, 4.0)
    }

    fn hit_any_person_pad(&self, world: (f32, f32), pad: f32) -> Option<String> {
        let mut found = None;
        for fam in &self.doc.families {
            let lay = layout::layout_family(fam);
            if let Some(id) = hit_person_pad(&lay, world, pad) {
                found = Some(id);
            }
        }
        found
    }

    fn hit_any_line(&self, world: (f32, f32)) -> Option<(String, Mark)> {
        let pos = self.sheet_pos();
        let mut best: Option<(f32, String, Mark)> = None;
        for fam in &self.doc.families {
            let lay = layout::layout_family(fam);
            for seg in line_segments(fam, &lay, &pos) {
                let d = dist_seg(world, seg.a, seg.b);
                if d <= 8.0 && best.as_ref().map(|(bd, _, _)| d < *bd).unwrap_or(true) {
                    best = Some((d, fam.id.clone(), seg.mark));
                }
            }
        }
        best.map(|(_, fid, mark)| (fid, mark))
    }

    fn fresh_sheet_id(&self) -> String {
        let mut n = 1i32;
        for fam in &self.doc.families {
            n = n.max(fam.people.len() as i32 + 1);
            for person in &fam.people {
                if let Some(rest) = person.id.strip_prefix('N') {
                    if let Ok(value) = rest.parse::<i32>() {
                        n = n.max(value + 1);
                    }
                }
            }
        }
        loop {
            let id = format!("N{n}");
            if self.doc.families.iter().all(|f| f.person(&id).is_none()) {
                return id;
            }
            n += 1;
        }
    }

    fn next_family_id(&self) -> String {
        let mut n = self.doc.families.len() + 1;
        loop {
            let id = format!("F{n}");
            if self.doc.families.iter().all(|f| f.id != id) {
                return id;
            }
            n += 1;
        }
    }

    fn freeze_all(&mut self) {
        let snaps: Vec<(String, Vec<(String, f32, f32)>)> = self
            .doc
            .families
            .iter()
            .map(|f| {
                let lay = layout::layout_family(f);
                (f.id.clone(), lay.nodes.iter().map(|n| (n.id.clone(), n.x, n.y)).collect())
            })
            .collect();
        for (fid, nodes) in snaps {
            if let Some(fam) = self.doc.families.iter_mut().find(|f| f.id == fid) {
                fam.freeze_from(&nodes);
            }
        }
    }

    fn apply_push(&mut self, cause: &str, plan: &Place) {
        if plan.push_dx <= 0.5 || plan.push_ids.is_empty() {
            return;
        }
        let mut ids = Vec::new();
        for id in &plan.push_ids {
            self.collect_branch(id, &mut ids);
        }
        ids.sort();
        ids.dedup();
        ids.retain(|id| id != cause);
        let mut groups: Vec<(String, Vec<String>)> = Vec::new();
        for id in ids {
            let Some(fid) = self.family_id_of(&id) else { continue };
            if let Some(group) = groups.iter_mut().find(|(f, _)| f == &fid) {
                group.1.push(id);
            } else {
                groups.push((fid, vec![id]));
            }
        }
        let dx = plan.push_dx;
        for (fid, members) in groups {
            let Some(fam) = self.doc.families.iter_mut().find(|f| f.id == fid) else { continue };
            let shifts: Vec<(String, f32, f32)> = members.iter().filter_map(|id| fam.pin_of(id).map(|(x, y)| (id.clone(), x, y))).collect();
            for (id, x, y) in shifts {
                fam.set_pin(&id, x + dx, y);
            }
            fam.nudges.push(model::Nudge { cause: cause.to_string(), ids: members, dx });
        }
    }

    fn release_nudge(&mut self, cause: &str) {
        let found: Vec<(String, Vec<String>, f32)> = self
            .doc
            .families
            .iter()
            .flat_map(|f| f.nudges.iter().filter(|n| n.cause == cause).map(|n| (f.id.clone(), n.ids.clone(), n.dx)))
            .collect();
        for (fid, ids, dx) in found {
            let Some(fam) = self.doc.families.iter_mut().find(|f| f.id == fid) else { continue };
            let back: Vec<(String, f32, f32)> = ids.iter().filter_map(|id| fam.pin_of(id).map(|(x, y)| (id.clone(), x, y))).collect();
            for (id, x, y) in back {
                fam.set_pin(&id, x - dx, y);
            }
            fam.nudges.retain(|n| n.cause != cause);
        }
    }

    fn collect_branch(&self, id: &str, out: &mut Vec<String>) {
        if out.iter().any(|x| x == id) {
            return;
        }
        out.push(id.to_string());
        for fam in &self.doc.families {
            for person in &fam.people {
                if person.father.as_deref() == Some(id) || person.mother.as_deref() == Some(id) {
                    self.collect_branch(&person.id, out);
                }
            }
        }
    }

    fn nearest_to(&self, id: &str) -> Option<String> {
        let (x, y) = self.pin_of_any(id)?;
        self.node_list(Some(id))
            .into_iter()
            .min_by(|a, b| dist((x, y), (a.1, a.2)).partial_cmp(&dist((x, y), (b.1, b.2))).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(n, _, _)| n)
    }

    fn already_linked(&self, a: &str, b: &str) -> bool {
        self.doc.families.iter().any(|f| {
            f.connectors.iter().any(|c| {
                let ends = match (&c.from, &c.to) {
                    (Endpoint::Person(p), Endpoint::Person(q)) => (p.as_str(), q.as_str()),
                    _ => return false,
                };
                (ends.0 == a && ends.1 == b) || (ends.0 == b && ends.1 == a)
            })
        })
    }

    fn linked_to_person(&self, id: &str) -> bool {
        self.doc.families.iter().any(|f| {
            f.connectors.iter().any(|c| matches!(&c.from, Endpoint::Person(p) if p == id) || matches!(&c.to, Endpoint::Person(p) if p == id))
        })
    }

    fn connect_people(&mut self, a: &str, b: &str) {
        let style = self.line_style.clone();
        self.connect_people_ex(a, b, &style, Vec::new(), 0, 0);
    }

    fn connect_people_ex(&mut self, a: &str, b: &str, style: &str, bends: Vec<(f32, f32)>, from_side: u8, to_side: u8) {
        let Some(fid) = self.family_id_of(a).or_else(|| self.family_id_of(b)) else { return };
        let id = self.doc.families.iter().flat_map(|f| f.connectors.iter().map(|c| c.id).chain(f.symbols.iter().map(|s| s.id))).max().unwrap_or(0) + 1;
        if let Some(fam) = self.doc.families.iter_mut().find(|f| f.id == fid) {
            fam.next_anno = fam.next_anno.max(id + 1);
            fam.connectors.push(Connector {
                id,
                from: Endpoint::Person(a.to_string()),
                to: Endpoint::Person(b.to_string()),
                bends,
                from_side,
                to_side,
                dashed: false,
                style: style.to_string(),
            });
        }
        self.doc.current = fid;
        self.selected_mark = Some(Mark::Anno(id));
        self.selected_person = None;
        self.selected_symbol = None;
    }

    fn disconnect_person(&mut self, id: &str) {
        for fam in &mut self.doc.families {
            fam.connectors.retain(|c| !matches!(&c.from, Endpoint::Person(p) if p == id) && !matches!(&c.to, Endpoint::Person(p) if p == id));
        }
        self.selected_mark = None;
        self.say("Nearby line removed. This person stays where they are.", "已取消附近的连接线。这一位留在原地。");
    }

    fn freeze_current(&mut self) {
        let lay = self.layout_now();
        let nodes: Vec<(String, f32, f32)> = lay.nodes.iter().map(|n| (n.id.clone(), n.x, n.y)).collect();
        if let Some(fam) = self.doc.current_family_mut() {
            fam.freeze_from(&nodes);
        }
    }

    fn drop_palette(&mut self, file: &str, world: (f32, f32)) {
        if stamp_number(file) >= 84 {
            if let Some((fid, mark)) = self.hit_any_line(world) {
                self.doc.current = fid;
                self.selected_mark = Some(mark);
                self.selected_person = None;
                self.selected_symbol = None;
                self.apply_style(file);
            } else {
                self.line_style = file.to_string();
                self.tool = Tool::Line { dashed: false };
                self.draft = None;
                self.say(
                    "Line style selected. Click a start, then an end. The line can be cancelled.",
                    "已选这种线。先点起点再点终点。这条线之后可以取消。",
                );
            }
            return;
        }
        self.drop_person(file, world);
    }

    fn drop_person(&mut self, file: &str, world: (f32, f32)) {
        let sex = sex_of_icon(file);
        let deceased = file.contains("已故");
        self.checkpoint();
        let plan = plan_place(&self.node_list(None), world, None, self.auto_align, self.adapt_spacing);
        self.freeze_all();
        let id = self.fresh_sheet_id();
        if self.adapt_spacing {
            self.apply_push(&id, &plan);
        }
        self.insert_person(&id, sex, deceased, plan.x, plan.y, file);
        if self.connect_nearby {
            if let Some(near) = plan.near.clone() {
                self.connect_people(&id, &near);
            }
        }
        self.focus_person(&id);
        self.tool = Tool::Select;
        self.say(
            "Placed. Alignment, spacing, nearby connection, and a separate family follow the settings. Ctrl+Z undoes this.",
            "已放下。对齐、间距、是否连到附近、是否另建家系，都按设置。Ctrl+Z 可以撤销。",
        );
    }

    fn settle_person(&mut self, id: &str) {
        self.release_nudge(id);
        if !self.auto_align {
            self.say("Left where you put it. Turn Snap into place on when you want it aligned again.", "已留在你放下的位置。需要对齐时再打开自动回正。");
            return;
        }
        let Some((x, y)) = self.pin_of_any(id) else { return };
        let plan = plan_place(&self.node_list(Some(id)), (x, y), Some(id), self.auto_align, self.adapt_spacing);
        self.freeze_all();
        if self.adapt_spacing {
            self.apply_push(id, &plan);
        }
        let fid = self.family_id_of(id);
        if let Some(fid) = fid {
            if let Some(fam) = self.doc.families.iter_mut().find(|f| f.id == fid) {
                fam.set_pin(id, plan.x, plan.y);
            }
        }
        if self.connect_nearby {
            if let Some(near) = plan.near.clone() {
                if !self.already_linked(id, &near) {
                    self.connect_people(id, &near);
                }
            }
        }
    }

    fn sample_list(&mut self, ui: &mut egui::Ui) {
        let rows: Vec<(String, String)> = self
            .doc
            .current_family()
            .map(|f| f.people.iter().map(|p| (p.id.clone(), p.name.clone())).collect())
            .unwrap_or_default();
        if rows.is_empty() {
            return;
        }
        ui.label(self.tr("Samples", "样本"));
        egui::ScrollArea::vertical().id_salt("sample-list").max_height(168.0).show(ui, |ui| {
            for (id, name) in &rows {
                ui.horizontal(|ui| {
                    let label = if name.is_empty() { id.clone() } else { format!("{id}  {name}") };
                    if ui.selectable_label(self.selected_person.as_deref() == Some(id.as_str()), label).clicked() {
                        self.focus_person(id);
                    }
                    if ui.small_button(self.tr("Spacing", "间距")).clicked() {
                        self.space_one(id);
                    }
                });
            }
        });
    }

    fn space_chart(&mut self) {
        self.checkpoint();
        self.freeze_all();
        let nodes = self.node_list(None);
        let mut bands: Vec<f32> = Vec::new();
        let mut ys: Vec<f32> = nodes.iter().map(|n| n.2).collect();
        ys.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        for y in ys {
            if bands.last().is_none_or(|band| (y - band).abs() > 40.0) {
                bands.push(y);
            }
        }
        for band in bands {
            let mut row: Vec<(String, f32, f32)> = nodes.iter().filter(|n| (n.2 - band).abs() <= 40.0).cloned().collect();
            row.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
            if row.len() < 2 {
                continue;
            }
            let origin = row[0].1;
            for (i, (pid, _, y)) in row.iter().enumerate() {
                if let Some(fid) = self.family_id_of(pid) {
                    if let Some(fam) = self.doc.families.iter_mut().find(|f| f.id == fid) {
                        fam.set_pin(pid, origin + i as f32 * 92.0, *y);
                    }
                }
            }
        }
        for fam in &mut self.doc.families {
            fam.nudges.clear();
        }
        self.say("Every row on the chart now has one place between people.", "全图每一排都按一个人的空位排开了。");
    }

    fn space_one(&mut self, id: &str) {
        self.checkpoint();
        self.release_nudge(id);
        self.freeze_all();
        let Some((x, y)) = self.pin_of_any(id) else { return };
        let mut row = self.node_list(Some(id));
        row.retain(|n| (n.2 - y).abs() <= 40.0);
        row.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        const GAP: f32 = 92.0;
        let left = row.iter().filter(|n| n.1 < x - 1.0).max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        let mut nx = x;
        if let Some(left) = left {
            nx = nx.max(left.1 + GAP);
        }
        let right: Vec<String> = row.iter().filter(|n| n.1 >= x - 1.0).map(|n| n.0.clone()).collect();
        let push = right.first().and_then(|rid| row.iter().find(|n| n.0 == *rid)).map(|n| nx + GAP - n.1).filter(|d| *d > 0.5).unwrap_or(0.0);
        if push > 0.5 {
            let plan = Place { x: nx, y, near: None, push_ids: right, push_dx: push };
            self.apply_push(id, &plan);
        }
        if let Some(fid) = self.family_id_of(id) {
            if let Some(fam) = self.doc.families.iter_mut().find(|f| f.id == fid) {
                fam.set_pin(id, nx, y);
            }
        }
        self.say("This person's spacing was opened. Moving them away puts the others back.", "已调整这一个人的间距。把此人移走后，其他人会回到原位。");
    }

    fn insert_person(&mut self, id: &str, sex: Sex, deceased: bool, x: f32, y: f32, icon: &str) {
        let person = Person {
            id: id.to_string(),
            father: None,
            mother: None,
            sex,
            status: Status::Unaffected,
            deceased,
            name: String::new(),
            icon: icon.to_string(),
        };
        if self.extra_family {
            let fid = self.next_family_id();
            let mut fam = model::Family::new(fid.clone());
            fam.people.push(person);
            fam.set_pin(id, x, y);
            self.doc.families.push(fam);
            self.doc.current = fid;
        } else if let Some(fam) = self.doc.current_family_mut() {
            fam.people.push(person);
            fam.set_pin(id, x, y);
        }
    }

    fn choose_turn(&mut self, id: u64, world: (f32, f32)) {
        let pos = self.sheet_pos();
        let ends = self.doc.families.iter().find_map(|fam| {
            let conn = fam.connectors.iter().find(|c| c.id == id)?;
            let lay = layout::layout_family(fam);
            let a = scene::endpoint(fam, &lay, &conn.from, &pos)?;
            let b = scene::endpoint(fam, &lay, &conn.to, &pos)?;
            Some((a, b))
        });
        if ends.is_none() {
            return;
        }
        if let Some(conn) = self.doc.families.iter_mut().find_map(|f| f.connectors.iter_mut().find(|c| c.id == id)) {
            conn.from_side = 4;
            conn.to_side = 0;
            conn.bends.clear();
            conn.bends.push((world.0, world.1));
        }
    }

    fn anno_poly(&self, id: u64) -> Option<Vec<(f32, f32)>> {
        let pos = self.sheet_pos();
        for fam in &self.doc.families {
            let Some(conn) = fam.connectors.iter().find(|c| c.id == id) else { continue };
            let lay = layout::layout_family(fam);
            return scene::connector_poly(fam, &lay, conn, &pos);
        }
        None
    }

    /// Dragging a line only switches its single turn. It does not add more corners.
    fn begin_pull(&mut self, id: u64, world: (f32, f32)) -> Drag {
        if self.anno_poly(id).is_none() {
            return Drag::None;
        }
        self.checkpoint();
        self.selected_mark = Some(Mark::Anno(id));
        self.selected_person = None;
        self.selected_symbol = None;
        self.draft = None;
        self.choose_turn(id, world);
        Drag::Turn(id)
    }

    fn person_is_loose(&self, id: &str) -> bool {
        let Some(fam) = self.family_of(id) else { return false };
        let Some(person) = fam.person(id) else { return false };
        person.father.is_none() && person.mother.is_none() && fam.spouses_of(id).is_empty() && fam.pin_of(id).is_some()
    }

    fn apply_style(&mut self, file: &str) {
        let Some(mark) = self.selected_mark.clone() else { return };
        self.checkpoint();
        if let Some(fam) = self.doc.current_family_mut() {
            match mark {
                Mark::Couple(a, b) => fam.set_look_couple(&a, &b, file),
                Mark::Child(id) => fam.set_look_child(&id, file),
                Mark::Anno(id) => {
                    if let Some(conn) = fam.connectors.iter_mut().find(|c| c.id == id) {
                        conn.style = file.to_string();
                        conn.dashed = false;
                    }
                }
            }
        }
        self.say("Line style changed. You can still cancel this line.", "线型已变换。这条线仍然可以取消。");
    }

    fn style_choices(&mut self, ui: &mut egui::Ui) {
        let files: Vec<String> = self
            .icons
            .as_ref()
            .map(|lib| lib.stamps.iter().filter(|s| s.number >= 84).map(|s| s.file.clone()).collect())
            .unwrap_or_default();
        if files.is_empty() {
            ui.label(self.tr("No line styles.", "没有线型。"));
            return;
        }
        egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
            egui::Grid::new("style-choices").spacing([4.0, 4.0]).show(ui, |ui| {
                for (i, file) in files.iter().enumerate() {
                    let handle = self.icons.as_ref().and_then(|lib| lib.get(file)).map(|s| s.handle.clone());
                    if let Some(handle) = handle {
                        if ui.add(egui::Image::new(&handle).max_size(Vec2::splat(36.0)).sense(Sense::click())).clicked() {
                            self.apply_style(file);
                        }
                    }
                    if (i + 1) % 4 == 0 {
                        ui.end_row();
                    }
                }
            });
        });
    }

    fn cancel_mark(&mut self) {
        let Some(mark) = self.selected_mark.take() else { return };
        self.checkpoint();
        self.freeze_current();
        match mark {
            Mark::Couple(a, b) => {
                if let Some(fam) = self.doc.current_family_mut() {
                    fam.unlink_couple(&a, &b);
                }
                self.say(
                    "Marriage line removed. Children of that pair are no longer attached, and the layout was recalculated.",
                    "已取消配偶线。这对人的子女不再挂在下面，位置已自动重排。",
                );
            }
            Mark::Child(id) => {
                if let Some(fam) = self.doc.current_family_mut() {
                    fam.clear_parents(&id);
                }
                self.say(
                    "Parent line removed. That person is no longer attached, and the layout was recalculated.",
                    "已取消亲子线。这一位不再挂在父母下面，位置已自动重排。",
                );
            }
            Mark::Anno(id) => {
                if let Some(fam) = self.doc.current_family_mut() {
                    fam.connectors.retain(|c| c.id != id);
                }
                self.say("Line removed.", "已取消线段。");
            }
        }
    }

    fn add_spouse(&mut self, id: &str) {
        self.checkpoint();
        self.freeze_current();
        let lay = self.layout_now();
        let (x, y) = lay.node(id).map(|n| (n.x, n.y)).unwrap_or((80.0, 80.0));
        let Some(fam) = self.doc.current_family_mut() else { return };
        let sex = fam.person(id).map(|p| p.sex).unwrap_or(Sex::Unknown);
        let spouse_sex = match sex {
            Sex::Male => Sex::Female,
            Sex::Female => Sex::Male,
            Sex::Unknown => Sex::Unknown,
        };
        let sid = fam.fresh_id();
        fam.people.push(Person {
            id: sid.clone(),
            father: None,
            mother: None,
            sex: spouse_sex,
            status: Status::Unaffected,
            deceased: false,
            name: String::new(),
            icon: String::new(),
        });
        fam.add_couple(id, &sid);
        fam.set_pin(&sid, x + 92.0, y);
        self.selected_person = Some(sid);
        self.say("Spouse added. The marriage line is drawn even before there is a child.", "已添加配偶。还没有子女时也会画出配偶线。");
    }

    fn add_child(&mut self, id: &str) {
        self.checkpoint();
        self.freeze_current();
        let lay = self.layout_now();
        let (x, y) = lay.node(id).map(|n| (n.x, n.y)).unwrap_or((80.0, 200.0));
        let Some(fam) = self.doc.current_family_mut() else { return };
        let spouses = fam.spouses_of(id);
        let spouse = if let Some(s) = spouses.first().cloned() {
            s
        } else {
            let sex = fam.person(id).map(|p| p.sex).unwrap_or(Sex::Unknown);
            let spouse_sex = match sex {
                Sex::Male => Sex::Female,
                Sex::Female => Sex::Male,
                Sex::Unknown => Sex::Female,
            };
            let sid = fam.fresh_id();
            fam.people.push(Person {
                id: sid.clone(),
                father: None,
                mother: None,
                sex: spouse_sex,
                status: Status::Unaffected,
                deceased: false,
                name: String::new(),
                icon: String::new(),
            });
            fam.add_couple(id, &sid);
            sid
        };
        let (father, mother) = match (fam.person(id).map(|p| p.sex), fam.person(&spouse).map(|p| p.sex)) {
            (Some(Sex::Male), _) => (id.to_string(), spouse),
            (_, Some(Sex::Male)) => (spouse, id.to_string()),
            _ => (id.to_string(), spouse),
        };
        let cid = fam.fresh_id();
        fam.people.push(Person {
            id: cid.clone(),
            father: Some(father),
            mother: Some(mother),
            sex: Sex::Unknown,
            status: Status::Unaffected,
            deceased: false,
            name: String::new(),
            icon: String::new(),
        });
        fam.set_pin(&cid, x, y + 128.0);
        self.selected_person = Some(cid);
        self.say("Child added. Sex is unknown until you set it.", "已添加子女，性别先标成未知。");
    }

    fn delete_person(&mut self, id: &str) {
        self.checkpoint();
        self.release_nudge(id);
        let Some(fam) = self.doc.current_family_mut() else { return };
        fam.people.retain(|p| p.id != id);
        for p in &mut fam.people {
            if p.father.as_deref() == Some(id) {
                p.father = None;
            }
            if p.mother.as_deref() == Some(id) {
                p.mother = None;
            }
        }
        fam.couples.retain(|(a, b)| a != id && b != id);
        fam.pins.retain(|p| p.id != id);
        fam.edge_looks.retain(|e| e.a != id && e.b != id);
        fam.connectors.retain(|c| !endpoint_is(&c.from, id) && !endpoint_is(&c.to, id));
        for group in &mut fam.twins {
            group.retain(|x| x != id);
        }
        fam.twins.retain(|g| g.len() >= 2);
        self.selected_person = None;
        self.selected_mark = None;
        self.message = self.tr(
            &format!("Deleted {id}. Anyone who listed them as a parent now has that parent cleared."),
            &format!("已删除 {id}。仍把他当作父母的人，父母编号已清空。"),
        );
    }

    fn delete_symbol(&mut self, id: u64) {
        self.checkpoint();
        let Some(fam) = self.doc.current_family_mut() else { return };
        fam.symbols.retain(|s| s.id != id);
        fam.connectors.retain(|c| !endpoint_is_symbol(&c.from, id) && !endpoint_is_symbol(&c.to, id));
        self.selected_symbol = None;
        self.selected_mark = None;
    }

    fn open_pedigree(&mut self) {
        let filter = self.tr("Pedigree", "家系");
        let Some(path) = rfd::FileDialog::new().add_filter(&filter, &["pre", "ped", "csv", "txt", "hp"]).pick_file() else {
            return;
        };
        self.load_pedigree_path(&path);
    }

    fn open_builtin_example(&mut self, key: &str) {
        let text = match key {
            "example1" => include_str!("../examples/example1.pre"),
            "example2" => include_str!("../examples/example2.pre"),
            "example3" => include_str!("../examples/example3.pre"),
            "example4" => include_str!("../examples/example4.pre"),
            "family1" => include_str!("../examples/family1.csv"),
            "testsuite" => include_str!("../examples/testsuite.ped"),
            _ => return,
        };
        self.apply_pedigree_text(text, key);
    }

    fn load_pedigree_path(&mut self, path: &Path) {
        match fs::read_to_string(path) {
            Ok(text) => self.apply_pedigree_text(&text, &path.display().to_string()),
            Err(err) => self.message = self.tr(&format!("Could not open the file: {err}"), &format!("打不开文件：{err}")),
        }
    }

    fn apply_pedigree_text(&mut self, text: &str, name: &str) {
        let (families, warnings) = parse::parse_pedigree(text, self.lang);
        if !families.is_empty() {
            self.checkpoint();
        }
        if families.is_empty() {
            self.say("No people were read.", "没有读到个体");
            self.warnings = warnings;
            return;
        }
        let current = families[0].id.clone();
        self.doc.families = families;
        self.doc.current = current;
        self.doc.style = ChartStyle::Numbered;
        self.warnings = warnings;
        self.selected_person = None;
        self.selected_symbol = None;
        self.fit = true;
        self.show_templates = false;
        let n = self.doc.families.len();
        self.message = self.tr(&format!("Opened {name}, {n} families"), &format!("已打开 {name}，共 {n} 个家系"));
    }

    fn save_document(&mut self) {
        let filter = self.tr("Pedigree document", "家系文档");
        let Some(path) = rfd::FileDialog::new().add_filter(&filter, &["json"]).set_file_name("pedigree.json").save_file() else { return };
        match serde_json::to_string_pretty(&self.doc) {
            Ok(text) => match fs::write(&path, text) {
                Ok(()) => self.message = self.tr(&format!("Saved {}", path.display()), &format!("已保存 {}", path.display())),
                Err(err) => self.message = self.tr(&format!("Save failed: {err}"), &format!("保存失败：{err}")),
            },
            Err(err) => self.message = self.tr(&format!("Save failed: {err}"), &format!("保存失败：{err}")),
        }
    }

    fn import_data(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .add_filter("TXT", &["txt"])
            .add_filter("CSV", &["csv"])
            .add_filter("Excel", &["xlsx"])
            .pick_file()
        else {
            return;
        };
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(err) => {
                self.say(&format!("Could not open the file: {err}"), &format!("打不开文件：{err}"));
                return;
            }
        };
        let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
        let name = path.display().to_string();
        if ext == "xlsx" || bytes.starts_with(b"PK") {
            match exchange::xlsx_to_table(&bytes) {
                Ok(table) => self.apply_pedigree_text(&table, &name),
                Err(err) => self.say(&format!("Could not read the spreadsheet: {err}"), &format!("读不了表格：{err}")),
            }
            return;
        }
        let text = exchange::decode_text(&bytes);
        if ext == "json" || text.trim_start().starts_with('{') {
            match serde_json::from_str::<Document>(&text) {
                Ok(doc) => {
                    self.checkpoint();
                    self.doc = doc;
                    self.selected_person = None;
                    self.selected_symbol = None;
                    self.fit = true;
                    self.say(&format!("Imported {name}. You can export it as a table, CSV, or Excel."), &format!("已导入 {name}。可以再导出成表格、CSV 或 Excel。"));
                }
                Err(err) => self.say(&format!("Could not read the JSON: {err}"), &format!("读不了 JSON：{err}")),
            }
            return;
        }
        self.apply_pedigree_text(&text, &name);
    }

    fn export_table(&mut self, kind: &str) {
        let table = exchange::document_to_table(&self.doc);
        let (label, exts, filename, bytes) = match kind {
            "csv" => ("CSV", &["csv"][..], "pedigree.csv", exchange::table_to_csv(&table).into_bytes()),
            "xlsx" => match exchange::table_to_xlsx(&table) {
                Ok(bytes) => ("Excel", &["xlsx"][..], "pedigree.xlsx", bytes),
                Err(err) => {
                    self.say(&format!("Export failed: {err}"), &format!("导出失败：{err}"));
                    return;
                }
            },
            _ => ("TXT", &["txt"][..], "pedigree.txt", table.into_bytes()),
        };
        let Some(path) = rfd::FileDialog::new().add_filter(label, exts).set_file_name(filename).save_file() else { return };
        match fs::write(&path, bytes) {
            Ok(()) => self.say(
                &format!("Exported {}. Import data can open JSON, TXT, CSV, and Excel and save as any of them.", path.display()),
                &format!("已导出 {}。导入数据可以打开 JSON、TXT、CSV、Excel，再存成其中任意一种。", path.display()),
            ),
            Err(err) => self.say(&format!("Export failed: {err}"), &format!("导出失败：{err}")),
        }
    }

    fn export_svg(&mut self) {
        let Some(path) = rfd::FileDialog::new().add_filter("SVG", &["svg"]).set_file_name("pedigree.svg").save_file() else { return };
        let scene = self.scene();
        let svg = png_export::scene_to_svg(&scene, |name| self.icons.as_ref().and_then(|lib| lib.get(name)).map(|s| (s.w, s.h, s.rgba.as_slice())));
        self.write_export(&path, svg.into_bytes());
    }

    fn export_pdf(&mut self) {
        let Some(path) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).set_file_name("pedigree.pdf").save_file() else { return };
        let scene = self.scene();
        let png = match png_export::scene_to_png(&scene, |name| self.icons.as_ref().and_then(|lib| lib.get(name)).map(|s| (s.w, s.h, s.rgba.as_slice()))) {
            Ok(bytes) => bytes,
            Err(err) => {
                self.say(&format!("Export failed: {err}"), &format!("导出失败：{err}"));
                return;
            }
        };
        match png_export::png_to_pdf(&png) {
            Ok(bytes) => self.write_export(&path, bytes),
            Err(err) => self.say(&format!("Export failed: {err}"), &format!("导出失败：{err}")),
        }
    }

    fn write_export(&mut self, path: &Path, bytes: Vec<u8>) {
        match fs::write(path, bytes) {
            Ok(()) => self.say(&format!("Exported {}", path.display()), &format!("已导出 {}", path.display())),
            Err(err) => self.say(&format!("Export failed: {err}"), &format!("导出失败：{err}")),
        }
    }

    fn export_png(&mut self) {
        let Some(path) = rfd::FileDialog::new().add_filter("PNG", &["png"]).set_file_name("pedigree.png").save_file() else { return };
        let scene = self.scene();
        let result = png_export::scene_to_png(&scene, |name| {
            self.icons.as_ref().and_then(|lib| lib.get(name)).map(|s| (s.w, s.h, s.rgba.as_slice()))
        });
        match result {
            Ok(bytes) => match fs::write(&path, bytes) {
                Ok(()) => self.message = self.tr(&format!("Exported {}", path.display()), &format!("已导出 {}", path.display())),
                Err(err) => self.message = self.tr(&format!("Export failed: {err}"), &format!("导出失败：{err}")),
            },
            Err(err) => self.message = self.tr(&format!("Export failed: {err}"), &format!("导出失败：{err}")),
        }
    }
}

fn window_icon() -> Arc<egui::IconData> {
    let img = image::load_from_memory(include_bytes!("../assets/pedigree.png")).expect("pedigree logo").to_rgba8();
    let (width, height) = img.dimensions();
    let mut rgba = img.into_raw();
    for px in rgba.chunks_exact_mut(4) {
        let a = px[3] as u16;
        px[0] = (px[0] as u16 * a / 255) as u8;
        px[1] = (px[1] as u16 * a / 255) as u8;
        px[2] = (px[2] as u16 * a / 255) as u8;
    }
    Arc::new(egui::IconData { rgba, width, height })
}

fn status_label(status: Status, lang: Lang) -> &'static str {
    match (status, lang) {
        (Status::Unaffected, Lang::En) => "Unaffected",
        (Status::Affected, Lang::En) => "Affected",
        (Status::Carrier, Lang::En) => "Carrier",
        (Status::Unknown, Lang::En) => "Unknown",
        (Status::Unaffected, Lang::Zh) => "未患病",
        (Status::Affected, Lang::Zh) => "患病",
        (Status::Carrier, Lang::Zh) => "携带",
        (Status::Unknown, Lang::Zh) => "未知",
    }
}

fn parent_combo(ui: &mut egui::Ui, label: &str, value: &mut Option<String>, ids: &[String], none: &str) {
    let shown = value.clone().unwrap_or_else(|| none.to_string());
    ui.horizontal(|ui| {
        ui.label(label);
        egui::ComboBox::from_id_salt(label).selected_text(shown).show_ui(ui, |ui| {
            if ui.selectable_label(value.is_none(), none).clicked() {
                *value = None;
            }
            for id in ids {
                if ui.selectable_label(value.as_deref() == Some(id), id).clicked() {
                    *value = Some(id.clone());
                }
            }
        });
    });
}

fn paint_op(painter: &egui::Painter, op: &Op, zoom: f32, to_screen: impl Fn(f32, f32) -> Pos2, icons: Option<&icons::Library>) {
    match op {
        Op::Line { x1, y1, x2, y2, width, color } => {
            painter.line_segment([to_screen(*x1, *y1), to_screen(*x2, *y2)], Stroke::new(width * zoom, paint_rgb(*color)));
        }
        Op::Rect { x, y, w, h, fill, stroke } => {
            let r = Rect::from_min_max(to_screen(*x, *y), to_screen(x + w, y + h));
            if let Some(c) = fill {
                painter.rect_filled(r, 0.0, paint_rgb(*c));
            }
            if let Some(c) = stroke {
                painter.rect_stroke(r, 0.0, Stroke::new(1.6 * zoom, paint_rgb(*c)), egui::StrokeKind::Inside);
            }
        }
        Op::Circle { x, y, r, fill, stroke } => {
            let c = to_screen(*x, *y);
            if let Some(col) = fill {
                painter.circle_filled(c, r * zoom, paint_rgb(*col));
            }
            if let Some(col) = stroke {
                painter.circle_stroke(c, r * zoom, Stroke::new(1.6 * zoom, paint_rgb(*col)));
            }
        }
        Op::Diamond { x, y, r, fill, stroke } => {
            let pts = [to_screen(*x, y - r), to_screen(x + r, *y), to_screen(*x, y + r), to_screen(x - r, *y)];
            let stroke = stroke.map(|c| Stroke::new(1.6 * zoom, paint_rgb(c))).unwrap_or(Stroke::NONE);
            if let Some(col) = fill {
                painter.add(egui::Shape::convex_polygon(pts.to_vec(), paint_rgb(*col), stroke));
            } else if stroke.width > 0.0 {
                painter.add(egui::Shape::closed_line(pts.to_vec(), stroke));
            }
        }
        Op::Corner { x, y, r, round, fill } => {
            paint_corner(&painter, *x, *y, *r, *round, *fill, &to_screen);
        }
        Op::Text { x, y, size, text, align, color } => {
            let anchor = match align {
                Align::Center => Align2::CENTER_TOP,
                Align::Left => Align2::LEFT_TOP,
                Align::Middle => Align2::CENTER_CENTER,
            };
            painter.text(to_screen(*x, *y), anchor, text, egui::FontId::proportional(size * zoom), paint_rgb(*color));
        }
        Op::Icon { x, y, size, name } => {
            let Some(lib) = icons else { return };
            let Some(stamp) = lib.get(name) else { return };
            let center = to_screen(*x, *y);
            let rect = Rect::from_center_size(center, Vec2::splat(size * zoom));
            painter.image(stamp.handle.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        }
    }
}

fn paint_rgb(c: scene::Rgb) -> Color32 {
    Color32::from_rgb(c.0, c.1, c.2)
}

fn paint_corner(painter: &egui::Painter, x: f32, y: f32, r: f32, round: bool, fill: scene::Rgb, to_screen: impl Fn(f32, f32) -> Pos2) {
    let color = paint_rgb(fill);
    if !round {
        let rect = Rect::from_min_max(to_screen(x, y - r), to_screen(x + r, y));
        painter.rect_filled(rect, 0.0, color);
        return;
    }
    let mut pts = vec![to_screen(x, y)];
    let steps = 14;
    for i in 0..=steps {
        let ang = -std::f32::consts::FRAC_PI_2 * (i as f32 / steps as f32);
        pts.push(to_screen(x + r * ang.cos(), y + r * ang.sin()));
    }
    painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

fn screen_to_world(pos: Pos2, rect: Rect, pan: Vec2, zoom: f32) -> (f32, f32) {
    let d = pos - rect.min - pan;
    (d.x / zoom, d.y / zoom)
}

fn hit_person_pad(lay: &layout::Layout, world: (f32, f32), pad: f32) -> Option<String> {
    lay.nodes
        .iter()
        .rev()
        .find(|n| (n.x - world.0).abs() <= layout::HALF + pad && (n.y - world.1).abs() <= layout::HALF + pad)
        .map(|n| n.id.clone())
}

struct Seg {
    mark: Mark,
    a: (f32, f32),
    b: (f32, f32),
}

fn line_segments(fam: &Family, lay: &layout::Layout, extra: &std::collections::HashMap<String, (f32, f32)>) -> Vec<Seg> {
    let mut out = Vec::new();
    for m in &lay.marriages {
        let Some(na) = lay.node(&m.a) else { continue };
        let Some(nb) = lay.node(&m.b) else { continue };
        let couple = Mark::Couple(m.a.clone(), m.b.clone());
        let (left, right) = if na.x <= nb.x { (na, nb) } else { (nb, na) };
        out.push(Seg { mark: couple.clone(), a: (left.x + layout::HALF, left.y), b: (right.x - layout::HALF, right.y) });
        let kids: Vec<_> = m.children.iter().filter_map(|id| lay.node(id)).collect();
        if kids.is_empty() {
            continue;
        }
        let mid_x = (na.x + nb.x) / 2.0;
        let parent_y = na.y.max(nb.y);
        let child_top = kids.iter().map(|n| n.y - layout::HALF).fold(f32::MAX, f32::min);
        let bar_y = (parent_y + layout::HALF + child_top) / 2.0;
        out.push(Seg { mark: couple.clone(), a: (mid_x, parent_y), b: (mid_x, bar_y) });
        let left_x = kids.iter().map(|n| n.x).fold(f32::MAX, f32::min).min(mid_x);
        let right_x = kids.iter().map(|n| n.x).fold(f32::MIN, f32::max).max(mid_x);
        if (right_x - left_x).abs() > 0.5 {
            out.push(Seg { mark: couple, a: (left_x, bar_y), b: (right_x, bar_y) });
        }
        let mut forked = Vec::new();
        for group in &fam.twins {
            let members: Vec<_> = group.iter().filter_map(|id| kids.iter().find(|n| n.id == *id)).collect();
            if members.len() < 2 {
                continue;
            }
            let jx = members.iter().map(|n| n.x).sum::<f32>() / members.len() as f32;
            for n in &members {
                forked.push(n.id.clone());
                out.push(Seg { mark: Mark::Child(n.id.clone()), a: (jx, bar_y), b: (n.x, n.y - layout::HALF) });
            }
        }
        for c in &kids {
            if forked.iter().any(|id| id == &c.id) {
                continue;
            }
            out.push(Seg { mark: Mark::Child(c.id.clone()), a: (c.x, bar_y), b: (c.x, c.y - layout::HALF) });
        }
    }
    for c in &fam.connectors {
        let Some(pts) = scene::connector_poly(fam, lay, c, extra) else { continue };
        for w in pts.windows(2) {
            out.push(Seg { mark: Mark::Anno(c.id), a: w[0], b: w[1] });
        }
    }
    out
}

fn marks_match(a: &Mark, b: &Mark) -> bool {
    match (a, b) {
        (Mark::Couple(a1, a2), Mark::Couple(b1, b2)) => (a1 == b1 && a2 == b2) || (a1 == b2 && a2 == b1),
        (Mark::Child(a), Mark::Child(b)) => a == b,
        (Mark::Anno(a), Mark::Anno(b)) => a == b,
        _ => false,
    }
}

fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

fn dist_seg(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let len2 = dx * dx + dy * dy;
    if len2 < 1.0 {
        return dist(p, a);
    }
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).clamp(0.0, 1.0);
    dist(p, (a.0 + t * dx, a.1 + t * dy))
}

struct Place {
    x: f32,
    y: f32,
    near: Option<String>,
    push_ids: Vec<String>,
    push_dx: f32,
}

fn plan_place(nodes: &[(String, f32, f32)], world: (f32, f32), skip: Option<&str>, auto_align: bool, adapt: bool) -> Place {
    let nodes: Vec<&(String, f32, f32)> = nodes.iter().filter(|n| skip != Some(n.0.as_str())).collect();
    let near = nodes
        .iter()
        .min_by(|a, b| dist(world, (a.1, a.2)).partial_cmp(&dist(world, (b.1, b.2))).unwrap_or(std::cmp::Ordering::Equal))
        .map(|n| n.0.clone());
    if !auto_align || nodes.is_empty() {
        return Place { x: world.0, y: world.1, near, push_ids: Vec::new(), push_dx: 0.0 };
    }
    let Some(anchor) = nodes.iter().min_by(|a, b| (a.2 - world.1).abs().partial_cmp(&(b.2 - world.1).abs()).unwrap_or(std::cmp::Ordering::Equal)) else {
        return Place { x: world.0, y: world.1, near, push_ids: Vec::new(), push_dx: 0.0 };
    };
    if (anchor.2 - world.1).abs() > 64.0 {
        return Place { x: world.0, y: world.1, near, push_ids: Vec::new(), push_dx: 0.0 };
    }
    let row_y = anchor.2;
    let mut row: Vec<&&(String, f32, f32)> = nodes.iter().filter(|n| (n.2 - row_y).abs() <= 40.0).collect();
    row.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    let Some(left) = row.first() else {
        return Place { x: world.0, y: row_y, near, push_ids: Vec::new(), push_dx: 0.0 };
    };
    let right = row.last().unwrap();
    const GAP: f32 = 92.0;
    if world.0 > right.1 + 20.0 {
        return Place { x: right.1 + GAP, y: row_y, near: Some(right.0.clone()), push_ids: Vec::new(), push_dx: 0.0 };
    }
    if world.0 < left.1 - 20.0 {
        return Place { x: left.1 - GAP, y: row_y, near: Some(left.0.clone()), push_ids: Vec::new(), push_dx: 0.0 };
    }
    if !adapt {
        return Place { x: world.0, y: row_y, near, push_ids: Vec::new(), push_dx: 0.0 };
    }
    let index = row.iter().position(|n| n.1 > world.0).unwrap_or(row.len());
    if index == 0 || index == row.len() {
        let (x, id) = if index == 0 { (left.1 - GAP, left.0.clone()) } else { (right.1 + GAP, right.0.clone()) };
        return Place { x, y: row_y, near: Some(id), push_ids: Vec::new(), push_dx: 0.0 };
    }
    let prev = row[index - 1];
    let next = row[index];
    let need = prev.1 + GAP * 2.0 - next.1;
    if need <= 0.5 {
        return Place { x: (prev.1 + next.1) / 2.0, y: row_y, near: Some(prev.0.clone()), push_ids: Vec::new(), push_dx: 0.0 };
    }
    let push_ids = row.iter().skip(index).map(|n| n.0.clone()).collect();
    Place { x: prev.1 + GAP, y: row_y, near: Some(prev.0.clone()), push_ids, push_dx: need }
}

fn stamp_number(file: &str) -> u32 {
    file.split(['-', '.']).next().unwrap_or("0").parse().unwrap_or(0)
}

fn sex_of_icon(file: &str) -> Sex {
    if file.contains("女性") {
        Sex::Female
    } else if file.contains("男性") {
        Sex::Male
    } else {
        Sex::Unknown
    }
}

fn hit_symbol(fam: Option<&Family>, world: (f32, f32)) -> Option<u64> {
    fam?.symbols.iter().rev().find(|s| (s.x - world.0).abs() <= layout::HALF + 4.0 && (s.y - world.1).abs() <= layout::HALF + 4.0).map(|s| s.id)
}

fn endpoint_is(ep: &Endpoint, id: &str) -> bool {
    match ep {
        Endpoint::Person(p) => p == id,
        Endpoint::Couple(a, b) => a == id || b == id,
        _ => false,
    }
}

fn endpoint_is_symbol(ep: &Endpoint, id: u64) -> bool {
    matches!(ep, Endpoint::Symbol(s) if *s == id)
}

#[cfg(test)]
mod place_tests {
    use super::plan_place;

    #[test]
    fn align_puts_the_new_person_beyond_the_row_without_pushing() {
        let nodes = vec![("a".into(), 0.0, 100.0), ("b".into(), 92.0, 100.0)];
        let right = plan_place(&nodes, (220.0, 104.0), None, true, false);
        assert!((right.x - 184.0).abs() < 0.1);
        assert!((right.y - 100.0).abs() < 0.1);
        assert!(right.push_ids.is_empty());
        let between = plan_place(&nodes, (40.0, 100.0), None, true, false);
        assert!((between.x - 40.0).abs() < 0.1, "{}", between.x);
        assert!(between.push_ids.is_empty());
        let opened = plan_place(&nodes, (40.0, 100.0), None, true, true);
        assert!((opened.x - 92.0).abs() < 0.1);
        assert_eq!(opened.push_ids, vec!["b".to_string()]);
        assert!(opened.push_dx > 40.0);
        let free = plan_place(&nodes, (40.0, 100.0), None, false, true);
        assert!((free.x - 40.0).abs() < 0.1 && (free.y - 100.0).abs() < 0.1);
        assert!(free.push_ids.is_empty());
    }
}
