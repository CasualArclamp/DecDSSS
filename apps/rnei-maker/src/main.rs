// made by CasualArclamp
//! RNEI maker: a small window that makes a `.rnei` file, which is a radiogram
//! page, its pictures and the transmit settings in one file
//! (`decdsss_link::carousel::Bundle`, docs/RXSTATS.md). DecDSSS loads the file and
//! is then set up to send it. This program does not transmit.
//!
//! Rust note: an `eframe` application is a struct that draws itself again on
//! every frame from its own fields (`App::ui`). Nothing on screen is kept
//! between frames, so the fields below are the whole state.
// No console window behind the program on Windows (release builds).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use decdsss_core::{Mode, Profile};
use decdsss_link::carousel::{self, Bundle};
use decdsss_link::rxstats;
use decdsss_phy::codes::normalise_call;
use decdsss_phy::framing::DEPTHS;
use eframe::egui::{self, Color32, RichText};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const USAGE: &str = "usage: rnei-maker [PAGE.html | FILE.rnei] [--save OUT.rnei] [--screenshot OUT.png [--after SECS]]";

/// One colour for each file in the timeline, used again after the last.
const COLOURS: [Color32; 6] = [
    Color32::from_rgb(232, 176, 72),
    Color32::from_rgb(86, 182, 236),
    Color32::from_rgb(60, 200, 140),
    Color32::from_rgb(230, 110, 150),
    Color32::from_rgb(160, 130, 240),
    Color32::from_rgb(120, 200, 210),
];

/// A file of the carousel.
struct Item {
    name: String,
    data: Vec<u8>,
    /// Bytes of its container on the air (compressed when that is shorter).
    packed: usize,
    /// The program found it in the page; the user did not add it.
    found: bool,
}

impl Item {
    fn new(name: String, data: Vec<u8>, found: bool) -> Item {
        let packed = carousel::pack(&name, &data).0.len();
        Item {
            name,
            data,
            packed,
            found,
        }
    }

    fn read(path: &Path, found: bool) -> Result<Item, String> {
        let data =
            std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        Ok(Item::new(name, data, found))
    }
}

/// What an unattended run does (tests and pictures for the documents).
#[derive(Default)]
struct Auto {
    save: Option<PathBuf>,
    screenshot: Option<PathBuf>,
    after: f64,
    requested_at: Option<Instant>,
}

struct App {
    /// The files, the page first. Empty until a page is chosen.
    items: Vec<Item>,
    /// Where the page came from: the folder the save dialog opens in.
    folder: Option<PathBuf>,
    call: String,
    profile: Profile,
    mode: Mode,
    depth: usize,
    repeat: usize,
    parity: f64,
    resync: f64,
    wfid: bool,
    /// The page was repaired when it was opened (`carousel::repair_page`).
    repaired: bool,
    /// The last thing that happened, and whether it was an error.
    note: String,
    bad: bool,
    auto: Auto,
    started: Instant,
}

impl App {
    fn new(auto: Auto) -> App {
        App {
            items: Vec::new(),
            folder: None,
            // The settings RNEI uses (docs/RXSTATS.md).
            call: "RNEI".into(),
            profile: Profile::W4000,
            mode: Mode::from_name("ds2-3/4").expect("the mode exists"),
            depth: 4,
            repeat: 2,
            parity: 25.0,
            resync: 60.0,
            wfid: false,
            repaired: false,
            note: String::new(),
            bad: false,
            auto,
            started: Instant::now(),
        }
    }

    fn say(&mut self, text: String) {
        self.note = text;
        self.bad = false;
    }

    fn fail(&mut self, text: String) {
        self.note = text;
        self.bad = true;
    }

    /// Opens a page (the pictures it names come with it) or a `.rnei` file.
    fn open(&mut self, path: &Path) {
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => return self.fail(format!("cannot read {}: {e}", path.display())),
        };
        self.folder = path.parent().map(Path::to_path_buf);
        if Bundle::is_bundle(&bytes) {
            match Bundle::read(&bytes) {
                Ok(b) => {
                    self.call = b.call;
                    self.profile = b.profile;
                    self.mode = b.mode;
                    self.depth = b.depth;
                    self.repeat = b.repeat;
                    self.parity = b.parity;
                    self.resync = b.resync;
                    self.wfid = b.wfid;
                    self.items = b
                        .files
                        .into_iter()
                        .map(|(n, d)| Item::new(n, d, false))
                        .collect();
                    self.repaired = false;
                    self.say(format!("opened {} to change it", path.display()));
                }
                Err(e) => self.fail(e),
            }
            return;
        }
        let mut page = match Item::read(path, false) {
            Ok(p) => p,
            Err(e) => return self.fail(e),
        };
        // A page saved from a browser has lost the first value of its statistics,
        // and its script stops: put the value back (`carousel::repair_page`).
        let repaired = match carousel::repair_page(&page.data) {
            Some(data) => {
                page = Item::new(page.name, data, false);
                true
            }
            None => false,
        };
        self.repaired = repaired;
        self.items = vec![page];
        let mut found = 0;
        match carousel::pictures_of(path) {
            Ok(paths) => {
                for p in paths {
                    match Item::read(&p, true) {
                        Ok(item) => {
                            self.items.push(item);
                            found += 1;
                        }
                        Err(e) => return self.fail(e),
                    }
                }
            }
            Err(e) => return self.fail(format!("cannot look for the pictures: {e}")),
        }
        let mut text = match found {
            0 => "the page names no file that is beside it".to_string(),
            n => format!("found {n} file(s) that the page names"),
        };
        if repaired {
            text.push_str(
                ". The page was saved from a browser and had no first data00 value: \
                 the value is put back, so its script runs. Your file is not changed.",
            );
        }
        self.say(text);
    }

    /// Adds a file after the others. A file with a name that is there already
    /// takes the place of the old one.
    fn add(&mut self, path: &Path) {
        if self.items.is_empty() {
            return self.open(path);
        }
        match Item::read(path, false) {
            Ok(item) => match self.items.iter().position(|i| i.name == item.name) {
                Some(at) => self.items[at] = item,
                None => self.items.push(item),
            },
            Err(e) => self.fail(e),
        }
    }

    /// The `.rnei` file as it is set up, or what stops it.
    fn bundle(&self) -> Result<Bundle, String> {
        if self.items.is_empty() {
            return Err("choose a page".into());
        }
        let b = Bundle {
            call: normalise_call(&self.call)
                .ok_or("enter a callsign: letters, digits and /, up to 9")?,
            profile: self.profile,
            mode: self.mode,
            depth: self.depth,
            repeat: self.repeat.max(1),
            parity: self.parity,
            resync: self.resync,
            wfid: self.wfid,
            files: self
                .items
                .iter()
                .map(|i| (i.name.clone(), i.data.clone()))
                .collect(),
        };
        b.check()?;
        Ok(b)
    }

    fn save(&mut self, path: &Path) {
        match self.bundle() {
            Ok(b) => {
                let bytes = b.write();
                match std::fs::write(path, &bytes) {
                    Ok(()) => self.say(format!(
                        "saved {} ({} bytes). Load it in DecDSSS: Choose… in the Transmit panel.",
                        path.display(),
                        bytes.len()
                    )),
                    Err(e) => self.fail(format!("cannot write {}: {e}", path.display())),
                }
            }
            Err(e) => self.fail(e),
        }
    }

    /// Seconds of each file in one pass, and of the whole transmission.
    fn times(&self) -> Result<(Vec<f64>, f64, usize), String> {
        let spec = self.bundle()?.spec(0)?;
        let lens: Vec<usize> = self.items.iter().map(|i| i.packed).collect();
        let each = lens
            .iter()
            .map(|&n| carousel::pass_seconds(&spec, n))
            .collect::<Result<Vec<f64>, String>>()?;
        let t = carousel::carousel_timeline(&spec, &lens)?;
        Ok((each, t.seconds(), t.frames))
    }

    /// The page row and the list of the other files.
    fn files(&mut self, ui: &mut egui::Ui) {
        ui.label("Page");
        ui.horizontal(|ui| {
            if ui.button("Choose…").clicked()
                && let Some(p) = rfd::FileDialog::new()
                    .add_filter("Pages", &["html", "htm"])
                    .add_filter("Radiogram set (.rnei)", &["rnei"])
                    .add_filter("All files", &["*"])
                    .pick_file()
            {
                self.open(&p);
            }
            match self.items.first() {
                Some(page) => {
                    ui.label(RichText::new(&page.name).strong());
                    ui.label(RichText::new(sizes(page)).weak());
                    if self.repaired {
                        ui.label(
                            RichText::new("repaired")
                                .color(Color32::from_rgb(60, 200, 140))
                                .small(),
                        )
                        .on_hover_text(
                            "The page was saved from a browser, which removed the first \
                             value of its reception statistics. Its script then stops and \
                             nothing on the page moves. The value is back in the copy that \
                             goes into the .rnei file.",
                        );
                    }
                    no_stats(ui, &page.name);
                }
                None => {
                    ui.label(
                        RichText::new("none: choose a page, or drop one on the window").weak(),
                    );
                }
            }
        });
        ui.end_row();

        ui.label("Pictures");
        ui.vertical(|ui| {
            // The row to remove or move, done after the loop (the list is on loan
            // to the loop while it runs).
            let mut remove = None;
            let mut up = None;
            for (i, item) in self.items.iter().enumerate().skip(1) {
                ui.horizontal(|ui| {
                    let (dot, _) =
                        ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                    ui.painter()
                        .rect_filled(dot, 2.0, COLOURS[i % COLOURS.len()]);
                    ui.label(&item.name);
                    ui.label(RichText::new(sizes(item)).weak());
                    if item.found {
                        ui.label(RichText::new("found in page").weak().small());
                    }
                    no_stats(ui, &item.name);
                    if i > 1
                        && ui
                            .small_button("▲")
                            .on_hover_text("Send it earlier")
                            .clicked()
                    {
                        up = Some(i);
                    }
                    if ui
                        .small_button("✖")
                        .on_hover_text("Remove from the set")
                        .clicked()
                    {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = up {
                self.items.swap(i, i - 1);
            }
            if let Some(i) = remove {
                self.items.remove(i);
            }
            if self.items.len() <= 1 {
                ui.label(RichText::new("none").weak());
            }
            if ui
                .add_enabled(!self.items.is_empty(), egui::Button::new("Add…"))
                .clicked()
                && let Some(paths) = rfd::FileDialog::new().pick_files()
            {
                for p in paths {
                    self.add(&p);
                }
            }
        });
        ui.end_row();
    }

    fn settings(&mut self, ui: &mut egui::Ui) {
        ui.label("Callsign");
        ui.add(egui::TextEdit::singleline(&mut self.call).desired_width(110.0));
        ui.end_row();

        ui.label("Bandwidth");
        ui.horizontal(|ui| {
            for p in Profile::ALL {
                ui.selectable_value(&mut self.profile, p, p.label());
            }
        });
        ui.end_row();

        ui.label("Mode");
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("mode")
                .selected_text(self.mode.name())
                .show_ui(ui, |ui| {
                    for m in Mode::all() {
                        ui.selectable_value(&mut self.mode, m, m.name());
                    }
                });
            ui.label("depth");
            for d in DEPTHS {
                ui.selectable_value(&mut self.depth, d, d.to_string());
            }
        });
        ui.end_row();

        ui.label("Passes");
        ui.horizontal(|ui| {
            ui.add(egui::Slider::new(&mut self.repeat, 1..=8))
                .on_hover_text("Pass 1 of all files goes first, then pass 2 of all files. Each later pass has new coded frames.");
        });
        ui.end_row();

        ui.label("Coded frames");
        ui.add(
            egui::Slider::new(&mut self.parity, 0.0..=100.0)
                .suffix(" % extra")
                .fixed_decimals(0),
        );
        ui.end_row();

        ui.label("Preamble every");
        ui.add(
            egui::Slider::new(&mut self.resync, 5.0..=120.0)
                .suffix(" s")
                .fixed_decimals(0),
        );
        ui.end_row();

        ui.label("Waterfall ID");
        ui.checkbox(
            &mut self.wfid,
            "write the callsign and mode on the waterfall first",
        );
        ui.end_row();
    }

    /// The bar: each file in each pass, as wide as its time on the air.
    fn timeline(&self, ui: &mut egui::Ui) {
        let (each, total, frames) = match self.times() {
            Ok(t) => t,
            Err(e) => {
                ui.label(RichText::new(e).weak());
                return;
            }
        };
        let passes = self.repeat.max(1);
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 30.0), egui::Sense::hover());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 3.0, ui.visuals().extreme_bg_color);
        let px = f64::from(rect.width()) / total;
        let mut at = 0.0;
        for pass in 0..passes {
            let start = at;
            for (i, secs) in each.iter().enumerate() {
                let x0 = rect.left() + (at * px) as f32;
                let x1 = rect.left() + ((at + secs) * px) as f32;
                let piece =
                    egui::Rect::from_x_y_ranges(x0..=(x1 - 1.0).max(x0 + 1.0), rect.y_range());
                p.rect_filled(piece, 0.0, COLOURS[i % COLOURS.len()]);
                // The name, if the piece has the room for it.
                let text = short(&self.items[i].name);
                let font = egui::FontId::proportional(11.0);
                let width = p
                    .layout_no_wrap(text.clone(), font.clone(), Color32::BLACK)
                    .size()
                    .x;
                if width + 6.0 < piece.width() {
                    p.text(
                        piece.center(),
                        egui::Align2::CENTER_CENTER,
                        text,
                        font,
                        Color32::from_gray(20),
                    );
                }
                if ui.rect_contains_pointer(piece) {
                    egui::Tooltip::always_open(
                        ui.ctx().clone(),
                        ui.layer_id(),
                        egui::Id::new("piece"),
                        egui::PopupAnchor::Pointer,
                    )
                    .show(|ui| {
                        ui.label(format!(
                            "{}, pass {} of {passes}: {}",
                            self.items[i].name,
                            pass + 1,
                            air_time(*secs)
                        ));
                    });
                }
                at += secs;
            }
            // A line between the passes, and the number of the pass below.
            if pass > 0 {
                let x = rect.left() + (start * px) as f32;
                p.line_segment(
                    [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
                    egui::Stroke::new(2.0, ui.visuals().panel_fill),
                );
            }
        }
        let pass_s: f64 = each.iter().sum();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("each pass {}", air_time(pass_s)))
                    .weak()
                    .small(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!(
                        "{} files · {frames} frames · {} on the air",
                        self.items.len(),
                        air_time(total)
                    ))
                    .strong(),
                );
            });
        });
    }

    /// The unattended steps: save, then a picture of the window, then close.
    fn unattended(&mut self, ctx: &egui::Context) {
        if let Some(path) = self.auto.save.take() {
            self.save(&path);
            eprintln!("{}", self.note);
            if self.auto.screenshot.is_none() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        let Some(path) = self.auto.screenshot.clone() else {
            return;
        };
        ctx.request_repaint();
        if self.started.elapsed().as_secs_f64() < self.auto.after {
            return;
        }
        let image = ctx.input(|i| {
            i.raw.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(image) = image {
            let rgba: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_array()).collect();
            let (w, h) = (image.size[0] as u32, image.size[1] as u32);
            match image::save_buffer(&path, &rgba, w, h, image::ColorType::Rgba8) {
                Ok(()) => eprintln!("screenshot saved to {}", path.display()),
                Err(e) => eprintln!("cannot save screenshot {}: {e}", path.display()),
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        match self.auto.requested_at {
            None => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
                self.auto.requested_at = Some(Instant::now());
            }
            Some(t) if t.elapsed() > Duration::from_secs(3) => {
                eprintln!("screenshot not delivered; quitting");
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            _ => {}
        }
    }
}

/// The size of a file, and its size on the air if that is different.
fn sizes(item: &Item) -> String {
    let kb = |n: usize| format!("{:.1} kB", n as f64 / 1000.0);
    if item.packed < item.data.len() * 95 / 100 {
        format!("{}, {} on the air", kb(item.data.len()), kb(item.packed))
    } else {
        kb(item.data.len())
    }
}

/// A warning beside a file that will get no reception statistics.
fn no_stats(ui: &mut egui::Ui, name: &str) {
    if rxstats::target(name).is_none() {
        ui.label(RichText::new("no statistics").color(Color32::from_rgb(232, 176, 72)).small())
            .on_hover_text("A receiver writes reception statistics only for a file whose name starts with RNEI, RCAR or SWRG.");
    }
}

/// The end of a name, for a small piece of the timeline: `RNEI31-2.jpg` is `-2.jpg`.
fn short(name: &str) -> String {
    match name.rfind('-') {
        Some(at) if name.len() - at <= 8 => name[at..].to_string(),
        _ => name.rsplit('.').next().unwrap_or(name).to_string(),
    }
}

fn air_time(s: f64) -> String {
    let s = s.round() as u64;
    if s < 60 {
        format!("{s} s")
    } else {
        format!("{} min {:02} s", s / 60, s % 60)
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // Files dropped on the window: a page or a .rnei file opens, others are added.
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        });
        for p in dropped {
            let opens = p.extension().is_some_and(|e| {
                ["html", "htm", "rnei"]
                    .iter()
                    .any(|x| e.eq_ignore_ascii_case(x))
            });
            if opens { self.open(&p) } else { self.add(&p) }
        }

        egui::Frame::central_panel(ui.style()).inner_margin(14.0).show(ui, |ui| {
            // Fill the window, so no other colour shows below the form.
            ui.set_min_size(ui.available_size());
            ui.horizontal(|ui| {
                ui.label(RichText::new("RNEI maker").strong().size(18.0));
                ui.label(RichText::new(format!("v{VERSION}")).weak());
                ui.label(RichText::new("A page, its pictures and the transmit settings in one .rnei file for DecDSSS.").weak());
            });
            ui.add_space(8.0);
            egui::Grid::new("form").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
                self.files(ui);
                self.settings(ui);
            });
            ui.add_space(10.0);
            ui.separator();
            ui.add_space(4.0);
            self.timeline(ui);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let ready = self.bundle().is_ok();
                let button = egui::Button::new(RichText::new("Save .rnei…").strong().size(15.0))
                    .min_size(egui::vec2(140.0, 32.0));
                if ui.add_enabled(ready, button).clicked() {
                    let name = self.items.first().map_or("show".into(), |p| {
                        Path::new(&p.name).with_extension("rnei").to_string_lossy().into_owned()
                    });
                    let mut dialog = rfd::FileDialog::new()
                        .add_filter("Radiogram set (.rnei)", &["rnei"])
                        .set_file_name(name);
                    if let Some(dir) = &self.folder {
                        dialog = dialog.set_directory(dir);
                    }
                    if let Some(p) = dialog.save_file() {
                        self.save(&p);
                    }
                }
                let colour = if self.bad { Color32::from_rgb(230, 90, 80) } else { ui.visuals().weak_text_color() };
                ui.add(egui::Label::new(RichText::new(&self.note).color(colour)).wrap());
            });
        });
        self.unattended(&ctx);
    }
}

fn main() -> eframe::Result {
    let mut auto = Auto {
        after: 1.0,
        ..Auto::default()
    };
    let mut open = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = |what: &str| {
            args.next().unwrap_or_else(|| {
                eprintln!("rnei-maker: {what} needs a value\n{USAGE}");
                std::process::exit(2);
            })
        };
        match a.as_str() {
            "--save" => auto.save = Some(PathBuf::from(value("--save"))),
            "--screenshot" => auto.screenshot = Some(PathBuf::from(value("--screenshot"))),
            "--after" => auto.after = value("--after").parse().unwrap_or(1.0),
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            other if other.starts_with("--") => {
                eprintln!("rnei-maker: unknown option {other}\n{USAGE}");
                std::process::exit(2);
            }
            other => open = Some(PathBuf::from(other)),
        }
    }
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([820.0, 560.0])
        .with_min_inner_size([700.0, 480.0])
        .with_title(format!("RNEI maker v{VERSION}"));
    match eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/decdsss-256.png")) {
        Ok(icon) => viewport = viewport.with_icon(icon),
        Err(e) => eprintln!("rnei-maker: window icon: {e}"),
    }
    eframe::run_native(
        "RNEI maker",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(move |cc| {
            cc.egui_ctx.set_theme(egui::Theme::Dark);
            // egui's proportional font has no arrows; its monospace font does.
            let mut fonts = egui::FontDefinitions::default();
            if let Some(f) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                f.push("Hack".into());
            }
            cc.egui_ctx.set_fonts(fonts);
            let mut app = App::new(auto);
            if let Some(p) = open {
                app.open(&p);
            }
            Ok(Box::new(app))
        }),
    )
}
