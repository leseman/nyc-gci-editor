mod gci;

use eframe::egui::{self, Color32, RichText};
use gci::{CarPhysics, GciFile, FLOAT_FIELDS};
use std::path::PathBuf;

fn main() -> eframe::Result {
    let initial_path = std::env::args_os().nth(1).map(PathBuf::from);

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 780.0])
            .with_min_inner_size([860.0, 520.0]),
        ..Default::default()
    };

    eframe::run_native(
        "NYC GCI Editor",
        options,
        Box::new(move |_cc| Ok(Box::new(App::new(initial_path)))),
    )
}

struct App {
    file_path: Option<PathBuf>,
    gci: Option<GciFile>,
    original: Option<GciFile>,
    selected: usize,
    filter: String,
    status: String,
    error: Option<String>,
    /// Per-field edit buffers for the selected car (keeps typing stable).
    edit_bufs: Vec<String>,
    /// Track which car the buffers belong to.
    edit_bufs_for: Option<usize>,
}

impl App {
    fn new(initial_path: Option<PathBuf>) -> Self {
        let mut app = Self {
            file_path: None,
            gci: None,
            original: None,
            selected: 0,
            filter: String::new(),
            status: "Open a GTA2 nyc.gci file to begin.".to_string(),
            error: None,
            edit_bufs: Vec::new(),
            edit_bufs_for: None,
        };
        if let Some(path) = initial_path {
            app.load_path(path);
        }
        app
    }

    fn load_path(&mut self, path: PathBuf) {
        match std::fs::read(&path) {
            Ok(bytes) => match GciFile::parse(&bytes) {
                Ok(gci) => {
                    self.status = format!(
                        "Loaded {} cars from {}",
                        gci.cars.len(),
                        path.display()
                    );
                    self.file_path = Some(path);
                    self.original = Some(gci.clone());
                    self.gci = Some(gci);
                    self.selected = 0;
                    self.error = None;
                    self.edit_bufs_for = None;
                }
                Err(e) => {
                    self.error = Some(format!("Failed to parse {}: {e}", path.display()));
                    self.status = "Load failed.".to_string();
                }
            },
            Err(e) => {
                self.error = Some(format!("Failed to read {}: {e}", path.display()));
                self.status = "Load failed.".to_string();
            }
        }
    }

    fn open_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("GTA2 car physics", &["gci", "GCI", "cgi", "CGI"])
            .add_filter("All files", &["*"])
            .set_title("Open nyc.gci")
            .pick_file()
        {
            self.load_path(path);
        }
    }

    fn selected_car(&self) -> Option<&CarPhysics> {
        self.gci.as_ref().and_then(|g| g.cars.get(self.selected))
    }

    fn selected_car_mut(&mut self) -> Option<&mut CarPhysics> {
        let sel = self.selected;
        self.gci.as_mut().and_then(|g| g.cars.get_mut(sel))
    }

    fn is_modified(&self, index: usize) -> bool {
        match (&self.gci, &self.original) {
            (Some(g), Some(o)) => g.cars.get(index) != o.cars.get(index),
            _ => false,
        }
    }

    fn any_modified(&self) -> bool {
        match (&self.gci, &self.original) {
            (Some(g), Some(o)) => g.cars != o.cars,
            _ => false,
        }
    }

    fn ensure_edit_bufs(&mut self) {
        if self.edit_bufs_for == Some(self.selected) {
            return;
        }
        let mut bufs: Vec<String> = Vec::new();
        if let Some(car) = self.selected_car() {
            // 0: name, 1: model, 2: turbo, 3: value, 4: pad, then floats
            bufs.push(car.name.clone());
            bufs.push(car.model.to_string());
            bufs.push(car.turbo.to_string());
            bufs.push(car.value.to_string());
            bufs.push(car.pad.to_string());
            for f in FLOAT_FIELDS {
                let v = car.get_float(f.key).unwrap_or(0.0);
                bufs.push(format!("{v:.3}"));
            }
        }
        self.edit_bufs = bufs;
        self.edit_bufs_for = Some(self.selected);
    }

    fn sync_buf_to_car(&mut self, field_index: usize) {
        // field_index maps to edit_bufs index.
        if self.edit_bufs_for != Some(self.selected) {
            return;
        }
        let Some(buf) = self.edit_bufs.get(field_index).cloned() else {
            return;
        };
        let Some(car) = self.selected_car_mut() else {
            return;
        };
        match field_index {
            0 => car.name = buf,
            1 => {
                if let Ok(v) = buf.trim().parse::<u8>() {
                    car.model = v;
                }
            }
            2 => {
                if let Ok(v) = buf.trim().parse::<u8>() {
                    car.turbo = v.min(1);
                }
            }
            3 => {
                if let Ok(v) = buf.trim().parse::<u16>() {
                    car.value = v;
                }
            }
            4 => {
                if let Ok(v) = buf.trim().parse::<u8>() {
                    car.pad = v;
                }
            }
            n => {
                let float_idx = n - 5;
                if let Some(meta) = FLOAT_FIELDS.get(float_idx) {
                    if let Ok(v) = buf.trim().parse::<f32>() {
                        car.set_float(meta.key, v);
                    }
                }
            }
        }
    }

    fn ui_top_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("top").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("Open nyc.gci...").clicked() {
                        self.open_dialog();
                        ui.close();
                    }
                    if ui.button("Reload").clicked() {
                        if let Some(p) = self.file_path.clone() {
                            self.load_path(p);
                        }
                        ui.close();
                    }
                    ui.separator();
                    let save_enabled = self.gci.is_some();
                    if ui
                        .add_enabled(save_enabled, egui::Button::new("Save (Step 2)"))
                        .clicked()
                    {
                        self.status =
                            "Saving will be implemented in Step 2 (with backup).".to_string();
                        ui.close();
                    }
                    if ui
                        .add_enabled(save_enabled, egui::Button::new("Save As... (Step 2)"))
                        .clicked()
                    {
                        self.status =
                            "Save As will be implemented in Step 2 (with backup).".to_string();
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Quit").clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });

                ui.separator();
                if let Some(path) = &self.file_path {
                    let name = path
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("nyc.gci");
                    let modified = if self.any_modified() { " *" } else { "" };
                    ui.label(RichText::new(format!("{name}{modified}")).strong());
                    ui.label(
                        RichText::new(path.display().to_string())
                            .small()
                            .color(Color32::GRAY),
                    );
                } else {
                    ui.label(RichText::new("No file loaded").color(Color32::GRAY));
                }
            });
        });
    }

    fn ui_left_panel(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("cars").default_size(260.0).show(ui, |ui| {
            ui.heading("Cars");
            ui.horizontal(|ui| {
                ui.label("Filter:");
                ui.text_edit_singleline(&mut self.filter);
            });
            ui.separator();

            let filter = self.filter.to_lowercase();
            let Some(gci) = &self.gci else {
                ui.label(RichText::new("No file loaded.").color(Color32::GRAY));
                ui.add_space(8.0);
                if ui.button("Open nyc.gci...").clicked() {
                    self.open_dialog();
                }
                return;
            };

            let count = gci.cars.len();
            let modified_flags: Vec<bool> = (0..count).map(|i| self.is_modified(i)).collect();
            let modified_count = modified_flags.iter().filter(|&&m| m).count();
            ui.label(
                RichText::new(format!("{count} cars ({modified_count} modified)"))
                    .small()
                    .color(Color32::GRAY),
            );
            ui.add_space(4.0);

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let mut new_selected: Option<usize> = None;
                    for (idx, car) in gci.cars.iter().enumerate() {
                        let hay = format!("{} {} {}", car.name, car.model, idx).to_lowercase();
                        if !filter.is_empty() && !hay.contains(&filter) {
                            continue;
                        }
                        let modified = modified_flags.get(idx).copied().unwrap_or(false);
                        let marker = if modified { "● " } else { "  " };
                        let label =
                            format!("{marker}{:>2}  {} (id {})", idx, car.name, car.model);
                        let is_sel = idx == self.selected;
                        let text = if is_sel {
                            RichText::new(label).strong()
                        } else if modified {
                            RichText::new(label).color(Color32::from_rgb(255, 210, 120))
                        } else {
                            RichText::new(label)
                        };
                        let response = ui.selectable_label(is_sel, text);
                        if response.clicked() {
                            new_selected = Some(idx);
                        }
                    }
                    if let Some(ns) = new_selected {
                        self.selected = ns;
                    }
                });
        });
    }

    fn ui_central(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default().show(ui, |ui| {
            if self.gci.is_none() {
                ui.vertical_centered(|ui| {
                    ui.add_space(80.0);
                    ui.heading("NYC GCI Editor");
                    ui.add_space(8.0);
                    ui.label("View and (in Step 2) edit GTA2 car physics files (nyc.gci).");
                    ui.add_space(16.0);
                    if ui.button("Open nyc.gci...").clicked() {
                        self.open_dialog();
                    }
                    ui.add_space(20.0);
                    ui.label(
                        RichText::new(
                            "Tip: you can also pass a .gci path as the first argument.",
                        )
                        .small()
                        .color(Color32::GRAY),
                    );
                });
                return;
            }

            self.ensure_edit_bufs();
            let sel = self.selected;
            let modified = self.is_modified(sel);
            let car_name = self
                .selected_car()
                .map(|c| c.name.clone())
                .unwrap_or_default();
            let model_id = self.selected_car().map(|c| c.model).unwrap_or(0);

            ui.horizontal(|ui| {
                ui.heading(format!("{car_name}"));
                ui.label(
                    RichText::new(format!("model {}", model_id))
                        .color(Color32::GRAY),
                );
                if modified {
                    ui.label(
                        RichText::new("modified").color(Color32::from_rgb(255, 200, 100)),
                    );
                }
            });
            ui.separator();

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.group(|ui| {
                        ui.label(RichText::new("Identity / basic").strong());
                        egui::Grid::new("basic_fields")
                            .num_columns(2)
                            .spacing([20.0, 6.0])
                            .striped(true)
                            .show(ui, |ui| {
                                self.field_row_text(ui, "Name", "Car name (comment in file)", 0);
                                self.field_row_text(ui, "Model (ID)", "Car model id (0-255)", 1);
                                self.field_row_text(
                                    ui,
                                    "Turbo",
                                    "Extra thrust: 0 = no, 1 = turbo",
                                    2,
                                );
                                self.field_row_text(ui, "Value", "Scoring/value (0-999999)", 3);
                                self.field_row_text(ui, "Pad", "Unknown, usually 0", 4);
                            });
                    });

                    ui.add_space(8.0);
                    ui.group(|ui| {
                        ui.label(RichText::new("Physics").strong());
                        ui.label(
                            RichText::new(
                                "Values match the nyc.gci format. Step 1 is view-focused; editing is enabled but saving/backups come in Step 2.",
                            )
                            .small()
                            .color(Color32::GRAY),
                        );
                        ui.add_space(4.0);
                        egui::Grid::new("physics_fields")
                            .num_columns(4)
                            .spacing([12.0, 6.0])
                            .striped(true)
                            .show(ui, |ui| {
                                ui.label(RichText::new("Field").strong());
                                ui.label(RichText::new("Value").strong());
                                ui.label(RichText::new("Range").strong());
                                ui.label(RichText::new("Description").strong());
                                ui.end_row();

                                for (i, meta) in FLOAT_FIELDS.iter().enumerate() {
                                    let buf_index = 5 + i;
                                    ui.label(meta.label);
                                    let changed = self.field_editor(ui, buf_index);
                                    if changed {
                                        self.sync_buf_to_car(buf_index);
                                    }
                                    ui.label(
                                        RichText::new(format!(
                                            "{:.3} .. {:.3}",
                                            meta.min, meta.max
                                        ))
                                        .small()
                                        .color(Color32::GRAY),
                                    );
                                    ui.label(
                                        RichText::new(meta.description)
                                            .small()
                                            .color(Color32::GRAY),
                                    );
                                    ui.end_row();
                                }
                            });
                    });

                    ui.add_space(8.0);
                    self.ui_original_comparison(ui, sel);
                });
        });
    }

    fn field_row_text(&mut self, ui: &mut egui::Ui, label: &str, desc: &str, buf_index: usize) {
        ui.label(label);
        ui.vertical(|ui| {
            let changed = self.field_editor(ui, buf_index);
            if changed {
                self.sync_buf_to_car(buf_index);
            }
            ui.label(RichText::new(desc).small().color(Color32::GRAY));
        });
        ui.end_row();
    }

    fn field_editor(&mut self, ui: &mut egui::Ui, buf_index: usize) -> bool {
        if self.edit_bufs.len() <= buf_index {
            return false;
        }
        let resp = ui.add(
            egui::TextEdit::singleline(&mut self.edit_bufs[buf_index]).desired_width(140.0),
        );
        resp.changed()
    }

    fn ui_original_comparison(&mut self, ui: &mut egui::Ui, sel: usize) {
        let Some(orig) = self.original.as_ref().and_then(|o| o.cars.get(sel)).cloned() else {
            return;
        };
        let Some(cur) = self.gci.as_ref().and_then(|g| g.cars.get(sel)).cloned() else {
            return;
        };
        if orig == cur {
            ui.label(
                RichText::new("No changes from original.")
                    .small()
                    .color(Color32::GRAY),
            );
            return;
        }
        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Differences vs original")
                        .strong()
                        .color(Color32::from_rgb(255, 210, 120)),
                );
                if ui.small_button("Revert this car").clicked() {
                    if let Some(g) = self.gci.as_mut() {
                        if let Some(slot) = g.cars.get_mut(sel) {
                            *slot = orig.clone();
                        }
                    }
                    self.edit_bufs_for = None;
                }
            });
            egui::Grid::new("diffs")
                .num_columns(3)
                .spacing([12.0, 4.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Field").strong());
                    ui.label(RichText::new("Original").strong());
                    ui.label(RichText::new("Current").strong());
                    ui.end_row();
                    let mut row = |name: &str, a: String, b: String| {
                        if a != b {
                            ui.label(name);
                            ui.label(RichText::new(a).color(Color32::GRAY));
                            ui.label(RichText::new(b).color(Color32::from_rgb(255, 210, 120)));
                            ui.end_row();
                        }
                    };
                    row("name", orig.name.clone(), cur.name.clone());
                    row("model", orig.model.to_string(), cur.model.to_string());
                    row("turbo", orig.turbo.to_string(), cur.turbo.to_string());
                    row("value", orig.value.to_string(), cur.value.to_string());
                    row("pad", orig.pad.to_string(), cur.pad.to_string());
                    for meta in FLOAT_FIELDS {
                        let ov = orig.get_float(meta.key).unwrap_or(0.0);
                        let cv = cur.get_float(meta.key).unwrap_or(0.0);
                        row(meta.label, format!("{ov:.3}"), format!("{cv:.3}"));
                    }
                });
        });
    }

    fn ui_bottom(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("bottom").show(ui, |ui| {
            ui.horizontal(|ui| {
                if let Some(err) = &self.error {
                    ui.label(RichText::new(err).color(Color32::from_rgb(255, 120, 120)));
                } else {
                    ui.label(RichText::new(&self.status).small());
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new("Step 1: view. Step 2 will add save+backup.")
                            .small()
                            .color(Color32::GRAY),
                    );
                });
            });
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.ui_top_bar(ui);
        self.ui_left_panel(ui);
        self.ui_bottom(ui);
        self.ui_central(ui);
    }
}
