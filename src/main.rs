mod gci;
#[cfg(target_os = "macos")]
mod native_menu;
mod sty;

use eframe::egui::{
    self, load::SizedTexture, Color32, ColorImage, RichText, TextureHandle, TextureOptions, Vec2,
};
use gci::{CarPhysics, GciFile, FLOAT_FIELDS};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use sty::{PaletteData, SpritePalette, StyFile};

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
    /// Baseline for diff display (loaded file, then last saved state).
    original: Option<GciFile>,
    /// Raw bytes of the file as originally loaded (used for original-data backup).
    loaded_original_bytes: Option<Vec<u8>>,
    /// Path the original bytes were loaded from.
    loaded_from: Option<PathBuf>,
    /// Backup path created for the original data, if any.
    original_backup_path: Option<PathBuf>,
    selected: usize,
    filter: String,
    status: String,
    error: Option<String>,
    /// Per-field edit buffers for the selected car (keeps typing stable).
    edit_bufs: Vec<String>,
    /// Track which car the buffers belong to.
    edit_bufs_for: Option<usize>,
    /// Undo/redo stacks (whole-file snapshots).
    undo_stack: Vec<GciFile>,
    redo_stack: Vec<GciFile>,
    /// Snapshot taken before the current edit interaction; committed on focus loss.
    pending_undo: Option<GciFile>,
    /// Show confirmation dialog for restoring backup.
    confirm_restore: bool,
    /// Loaded STY style files (bil/wil/ste.sty) used for car sprite images.
    stys: Vec<LoadedSty>,
    /// Cached car sprite textures by car model id.
    car_textures: HashMap<u8, Option<TextureHandle>>,
    #[cfg(target_os = "macos")]
    native_menu: Option<crate::native_menu::NativeMenu>,
}

/// One parsed STY file with its palette data.
struct LoadedSty {
    path: PathBuf,
    sty: StyFile,
    palettes: PaletteData,
}

impl App {
    fn new(initial_path: Option<PathBuf>) -> Self {
        let mut app = Self {
            file_path: None,
            gci: None,
            original: None,
            loaded_original_bytes: None,
            loaded_from: None,
            original_backup_path: None,
            selected: 0,
            filter: String::new(),
            status: "Open a GTA2 nyc.gci file to begin.".to_string(),
            error: None,
            edit_bufs: Vec::new(),
            edit_bufs_for: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            pending_undo: None,
            confirm_restore: false,
            stys: Vec::new(),
            car_textures: HashMap::new(),
            #[cfg(target_os = "macos")]
            native_menu: None,
        };

        #[cfg(target_os = "macos")]
        {
            match crate::native_menu::NativeMenu::install() {
                Ok(menu) => app.native_menu = Some(menu),
                Err(e) => {
                    app.error = Some(format!("Could not install macOS menu: {e}"));
                }
            }
        }

        if let Some(path) = initial_path {
            app.load_path(path);
        }
        app
    }

    fn load_path(&mut self, path: PathBuf) {
        match fs::read(&path) {
            Ok(bytes) => match GciFile::parse(&bytes) {
                Ok(gci) => {
                    self.status = format!("Loaded {} cars from {}", gci.cars.len(), path.display());
                    self.file_path = Some(path.clone());
                    self.original = Some(gci.clone());
                    self.gci = Some(gci);
                    self.loaded_original_bytes = Some(bytes);
                    self.loaded_from = Some(path.clone());
                    self.original_backup_path = None;
                    self.selected = 0;
                    self.error = None;
                    self.edit_bufs_for = None;
                    self.undo_stack.clear();
                    self.redo_stack.clear();
                    self.pending_undo = None;
                    self.confirm_restore = false;
                    self.car_textures.clear();
                    let sty_notes = self.load_sty_files(path.parent());
                    if !sty_notes.is_empty() {
                        self.status
                            .push_str(&format!(" | {}", sty_notes.join(", ")));
                    }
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

    /// Auto-load the city STY files (bil.sty, wil.sty, ste.sty) found next to
    /// the loaded .gci file, so car sprites can be shown for each model.
    fn load_sty_files(&mut self, dir: Option<&Path>) -> Vec<String> {
        self.stys.clear();
        let mut notes = Vec::new();
        let Some(dir) = dir else { return notes };
        let Ok(entries) = fs::read_dir(dir) else {
            return notes;
        };
        let entries: Vec<_> = entries.filter_map(|e| e.ok()).collect();
        let wanted = ["bil.sty", "wil.sty", "ste.sty"];
        for want in wanted {
            let Some(entry) = entries.iter().find(|e| {
                e.file_name()
                    .to_str()
                    .map(|n| n.to_lowercase() == want)
                    .unwrap_or(false)
            }) else {
                continue;
            };
            let path = entry.path();
            match fs::read(&path)
                .ok()
                .and_then(|bytes| StyFile::parse(&bytes).ok())
            {
                Some(sty) => match sty.extract_palette_data() {
                    Some(palettes) => {
                        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                            notes.push(format!("STY {name}"));
                        }
                        self.stys.push(LoadedSty {
                            path: path.clone(),
                            sty,
                            palettes,
                        });
                    }
                    None => notes.push(format!("{want}: no palette data, skipped")),
                },
                None => notes.push(format!("{want}: failed to parse, skipped")),
            }
        }
        notes
    }

    /// The global sprite index of a car model in the first loaded STY that has it.
    fn car_sprite_for_model(&self, model: u8) -> Option<(usize, usize)> {
        // (index into self.stys, global sprite index)
        for (i, loaded) in self.stys.iter().enumerate() {
            if let Some(sprite) = loaded.sty.car_sprite_index(model) {
                return Some((i, sprite));
            }
        }
        None
    }

    /// Texture for the selected car's sprite, cached per model id.
    fn ensure_car_texture(&mut self, ctx: &egui::Context, model: u8) -> Option<TextureHandle> {
        if let Some(cached) = self.car_textures.get(&model) {
            return cached.clone();
        }
        let texture = self.build_car_texture(ctx, model);
        self.car_textures.insert(model, texture.clone());
        texture
    }

    fn build_car_texture(&self, ctx: &egui::Context, model: u8) -> Option<TextureHandle> {
        let (sty_index, sprite_index) = self.car_sprite_for_model(model)?;
        let loaded = self.stys.get(sty_index)?;
        let sprite = loaded.sty.parse_sprite_with_palette(
            &loaded.palettes,
            sprite_index,
            SpritePalette::Own,
        )?;
        if !sprite.has_visible_pixels() {
            return None;
        }
        let image = ColorImage::from_rgba_unmultiplied(
            [sprite.width as usize, sprite.height as usize],
            &sprite.pixels,
        );
        let name = format!("car-{model}-{}", loaded.path.file_name()?.to_str()?);
        Some(ctx.load_texture(name, image, TextureOptions::NEAREST))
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
        self.refresh_edit_bufs();
    }

    fn refresh_edit_bufs(&mut self) {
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

    fn begin_edit_transaction(&mut self) {
        if self.pending_undo.is_none() {
            self.pending_undo = self.gci.clone();
        }
    }

    fn commit_edit_transaction(&mut self) {
        let Some(before) = self.pending_undo.take() else {
            return;
        };
        let Some(after) = &self.gci else {
            return;
        };
        if &before != after {
            self.undo_stack.push(before);
            if self.undo_stack.len() > 200 {
                let drop_n = self.undo_stack.len() - 200;
                self.undo_stack.drain(0..drop_n);
            }
            self.redo_stack.clear();
        }
    }

    fn commit_pending_if_any(&mut self) {
        if self.pending_undo.is_some() {
            // If focus was lost without going through commit path, compare and commit.
            let before = self.pending_undo.take();
            if let (Some(before), Some(after)) = (before, &self.gci) {
                if &before != after {
                    self.undo_stack.push(before);
                    if self.undo_stack.len() > 200 {
                        let drop_n = self.undo_stack.len() - 200;
                        self.undo_stack.drain(0..drop_n);
                    }
                    self.redo_stack.clear();
                }
            }
        }
    }

    fn undo(&mut self) {
        self.commit_pending_if_any();
        let Some(prev) = self.undo_stack.pop() else {
            self.status = "Nothing to undo.".to_string();
            return;
        };
        if let Some(cur) = self.gci.clone() {
            self.redo_stack.push(cur);
        }
        self.gci = Some(prev);
        self.pending_undo = None;
        self.edit_bufs_for = None;
        self.error = None;
        self.status = "Undid last change.".to_string();
    }

    fn redo(&mut self) {
        self.commit_pending_if_any();
        let Some(next) = self.redo_stack.pop() else {
            self.status = "Nothing to redo.".to_string();
            return;
        };
        if let Some(cur) = self.gci.clone() {
            self.undo_stack.push(cur);
        }
        self.gci = Some(next);
        self.pending_undo = None;
        self.edit_bufs_for = None;
        self.error = None;
        self.status = "Redid last change.".to_string();
    }

    fn backup_path(&self) -> Option<PathBuf> {
        let p = self
            .original_backup_path
            .clone()
            .or_else(|| self.loaded_from.as_ref().map(|p| Self::backup_path_for(p)));
        p.filter(|p| p.exists())
    }

    fn restore_backup(&mut self) {
        self.commit_pending_if_any();
        let Some(backup_path) = self.backup_path() else {
            self.error = Some("No backup file found for this file.".to_string());
            return;
        };
        match fs::read(&backup_path) {
            Ok(bytes) => match GciFile::parse(&bytes) {
                Ok(gci) => {
                    if let Some(cur) = &self.gci {
                        if cur != &gci {
                            self.undo_stack.push(cur.clone());
                            self.redo_stack.clear();
                        }
                    }
                    self.status = format!("Restored backup from {}", backup_path.display());
                    self.original_backup_path = Some(backup_path.clone());
                    self.gci = Some(gci.clone());
                    self.original = Some(gci);
                    self.pending_undo = None;
                    self.edit_bufs_for = None;
                    self.error = None;
                    // Keep loaded_original_bytes/loaded_from as the original source identity.
                }
                Err(e) => {
                    self.error = Some(format!(
                        "Failed to parse backup {}: {e}",
                        backup_path.display()
                    ));
                }
            },
            Err(e) => {
                self.error = Some(format!(
                    "Failed to read backup {}: {e}",
                    backup_path.display()
                ));
            }
        }
    }

    fn sync_buf_to_car(&mut self, field_index: usize, commit: bool) {
        // field_index maps to edit_bufs index.
        if self.edit_bufs_for != Some(self.selected) {
            return;
        }
        let Some(buf) = self.edit_bufs.get(field_index).cloned() else {
            return;
        };

        // Capture pre-edit state once per interaction; commit on focus loss.
        self.begin_edit_transaction();

        // For name (free text) just apply directly.
        if field_index == 0 {
            if let Some(car) = self.selected_car_mut() {
                car.name = buf;
            }
            return;
        }

        // Parse/validate numeric fields.
        match field_index {
            1 => {
                if let Ok(v) = buf.trim().parse::<u8>() {
                    if let Some(car) = self.selected_car_mut() {
                        car.model = v;
                    }
                    if commit {
                        self.edit_bufs[field_index] = v.to_string();
                    }
                } else if commit {
                    // Restore last valid value on commit.
                    if let Some(car) = self.selected_car() {
                        self.edit_bufs[field_index] = car.model.to_string();
                    }
                }
            }
            2 => {
                if let Ok(v) = buf.trim().parse::<u8>() {
                    let clamped = v.min(1);
                    if let Some(car) = self.selected_car_mut() {
                        car.turbo = clamped;
                    }
                    if commit || clamped != v {
                        self.edit_bufs[field_index] = clamped.to_string();
                    }
                } else if commit {
                    if let Some(car) = self.selected_car() {
                        self.edit_bufs[field_index] = car.turbo.to_string();
                    }
                }
            }
            3 => {
                if let Ok(v) = buf.trim().parse::<u32>() {
                    let clamped = v.min(999_999);
                    if let Some(car) = self.selected_car_mut() {
                        car.value = clamped;
                    }
                    if commit || clamped != v {
                        self.edit_bufs[field_index] = clamped.to_string();
                    }
                } else if commit {
                    if let Some(car) = self.selected_car() {
                        self.edit_bufs[field_index] = car.value.to_string();
                    }
                }
            }
            4 => {
                // Spec says pad is 0.
                if let Ok(v) = buf.trim().parse::<u8>() {
                    let clamped = 0u8; // enforce spec
                    let _ = v;
                    if let Some(car) = self.selected_car_mut() {
                        car.pad = clamped;
                    }
                    if commit || clamped != v {
                        self.edit_bufs[field_index] = clamped.to_string();
                    }
                } else if commit {
                    if let Some(car) = self.selected_car() {
                        self.edit_bufs[field_index] = car.pad.to_string();
                    }
                }
            }
            n => {
                let float_idx = n - 5;
                if let Some(meta) = FLOAT_FIELDS.get(float_idx) {
                    if let Ok(v) = buf.trim().parse::<f32>() {
                        if !v.is_finite() {
                            if commit {
                                if let Some(car) = self.selected_car() {
                                    let old = car.get_float(meta.key).unwrap_or(meta.min);
                                    self.edit_bufs[field_index] = format!("{old:.3}");
                                }
                            }
                        } else {
                            let clamped = v.clamp(meta.min, meta.max);
                            if let Some(car) = self.selected_car_mut() {
                                car.set_float(meta.key, clamped);
                            }
                            // Enforce range: if out of range, correct immediately.
                            // On commit, also normalize formatting.
                            if (v - clamped).abs() > f32::EPSILON || commit {
                                self.edit_bufs[field_index] = format!("{clamped:.3}");
                            }
                        }
                    } else if commit {
                        // Restore last valid value.
                        if let Some(car) = self.selected_car() {
                            let v = car.get_float(meta.key).unwrap_or(meta.min);
                            self.edit_bufs[field_index] = format!("{v:.3}");
                        }
                    }
                }
            }
        }
    }

    fn timestamp() -> String {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        // Simple UTC-ish timestamp without extra deps.
        // Format: unix timestamp is unambiguous and sortable.
        format!("{secs}")
    }

    fn backup_path_for(path: &Path) -> PathBuf {
        let mut name = path.as_os_str().to_os_string();
        name.push(".bak");
        PathBuf::from(name)
    }

    /// Ensure the original loaded file is backed up before we overwrite anything.
    /// Returns the backup path if a backup exists/was created.
    fn ensure_original_backup(&mut self) -> Result<Option<PathBuf>, String> {
        if let Some(existing) = &self.original_backup_path {
            if existing.exists() {
                return Ok(Some(existing.clone()));
            }
        }

        let (Some(src), Some(bytes)) = (&self.loaded_from, &self.loaded_original_bytes) else {
            return Ok(None);
        };

        let mut backup = Self::backup_path_for(src);
        if backup.exists() {
            // Don't overwrite an existing backup that might be the real original.
            // If it's identical to our original bytes, reuse it.
            match fs::read(&backup) {
                Ok(existing_bytes) if existing_bytes == *bytes => {
                    self.original_backup_path = Some(backup.clone());
                    return Ok(Some(backup));
                }
                Ok(_) => {
                    let mut name = backup.as_os_str().to_os_string();
                    name.push(format!(".{}", Self::timestamp()));
                    backup = PathBuf::from(name);
                }
                Err(_) => {
                    // If we can't read it, don't overwrite; pick a unique name.
                    let mut name = backup.as_os_str().to_os_string();
                    name.push(format!(".{}", Self::timestamp()));
                    backup = PathBuf::from(name);
                }
            }
        }

        fs::write(&backup, bytes)
            .map_err(|e| format!("Failed to create backup {}: {e}", backup.display()))?;
        self.original_backup_path = Some(backup.clone());
        Ok(Some(backup))
    }

    /// If saving to a path that exists and is not the original loaded source,
    /// make a backup of that target too.
    fn ensure_target_backup(dest: &Path, bytes: &[u8]) -> Result<Option<PathBuf>, String> {
        if !dest.exists() {
            return Ok(None);
        }
        let backup = Self::backup_path_for(dest);
        if backup.exists() {
            // Keep existing backup; create timestamped one for this overwrite.
            let mut name = backup.as_os_str().to_os_string();
            name.push(format!(".{}", Self::timestamp()));
            let unique = PathBuf::from(name);
            fs::write(&unique, bytes)
                .map_err(|e| format!("Failed to create target backup {}: {e}", unique.display()))?;
            return Ok(Some(unique));
        }
        fs::write(&backup, bytes)
            .map_err(|e| format!("Failed to create target backup {}: {e}", backup.display()))?;
        Ok(Some(backup))
    }

    fn save_to_path(&mut self, dest: PathBuf) -> Result<(), String> {
        let (content, car_count) = {
            let Some(gci) = &self.gci else {
                return Err("No file loaded.".to_string());
            };
            (gci.to_string_pretty(), gci.cars.len())
        };

        // Always back up the original loaded data first.
        let original_backup = self.ensure_original_backup()?;

        // If overwriting an existing different file, back it up too.
        let target_backup = if dest.exists() {
            let is_loaded_source = self
                .loaded_from
                .as_ref()
                .map(|p| p == &dest)
                .unwrap_or(false);
            if is_loaded_source {
                None
            } else {
                let existing = fs::read(&dest).map_err(|e| {
                    format!("Failed to read existing target {}: {e}", dest.display())
                })?;
                Self::ensure_target_backup(&dest, &existing)?
            }
        } else {
            None
        };

        let tmp = tmp_path_for(&dest);
        fs::write(&tmp, content.as_bytes())
            .map_err(|e| format!("Failed to write temp file {}: {e}", tmp.display()))?;
        fs::rename(&tmp, &dest).map_err(|e| {
            // Fallback: try direct write if rename fails (e.g. cross-device).
            let _ = fs::remove_file(&tmp);
            format!("Failed to replace {}: {e}", dest.display())
        })?;

        if let Some(gci) = &self.gci {
            self.original = Some(gci.clone());
        }
        self.file_path = Some(dest.clone());
        self.error = None;

        let mut msg = format!("Saved {} cars to {}", car_count, dest.display());
        if let Some(b) = original_backup {
            msg.push_str(&format!(" (original backup: {})", b.display()));
        }
        if let Some(b) = target_backup {
            msg.push_str(&format!(" (target backup: {})", b.display()));
        }
        self.status = msg;
        Ok(())
    }

    fn save(&mut self) {
        let Some(path) = self.file_path.clone() else {
            self.save_as();
            return;
        };
        if let Err(e) = self.save_to_path(path) {
            self.error = Some(e.clone());
            self.status = "Save failed.".to_string();
        }
    }

    fn save_as(&mut self) {
        let default_name = self
            .file_path
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("nyc.gci")
            .to_string();

        let mut dialog = rfd::FileDialog::new()
            .add_filter("GTA2 car physics", &["gci", "GCI", "cgi", "CGI"])
            .set_title("Save nyc.gci as")
            .set_file_name(default_name);
        if let Some(dir) = self.file_path.as_ref().and_then(|p| p.parent()) {
            dialog = dialog.set_directory(dir);
        }
        if let Some(path) = dialog.save_file() {
            if let Err(e) = self.save_to_path(path) {
                self.error = Some(e.clone());
                self.status = "Save failed.".to_string();
            }
        }
    }

    fn ui_top_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("top").show(ui, |ui| {
            #[cfg(not(target_os = "macos"))]
            {
                egui::MenuBar::new().ui(ui, |ui| {
                    ui.menu_button("File", |ui| {
                        if ui.button("Open nyc.gci...").clicked() {
                            self.open_dialog();
                            ui.close();
                        }
                        if ui.button("Reload from disk").clicked() {
                            if let Some(p) = self.file_path.clone() {
                                self.load_path(p);
                            }
                            ui.close();
                        }
                        ui.separator();
                        let save_enabled = self.gci.is_some();
                        if ui
                            .add_enabled(save_enabled, egui::Button::new("Save"))
                            .clicked()
                        {
                            self.commit_pending_if_any();
                            self.save();
                            ui.close();
                        }
                        if ui
                            .add_enabled(save_enabled, egui::Button::new("Save As..."))
                            .clicked()
                        {
                            self.commit_pending_if_any();
                            self.save_as();
                            ui.close();
                        }
                    });
                    ui.menu_button("Edit", |ui| {
                        let can_undo = !self.undo_stack.is_empty() || self.pending_undo.is_some();
                        let can_redo = !self.redo_stack.is_empty();
                        let can_restore = self.backup_path().is_some();
                        if ui
                            .add_enabled(can_undo, egui::Button::new("Undo"))
                            .clicked()
                        {
                            self.undo();
                            ui.close();
                        }
                        if ui
                            .add_enabled(can_redo, egui::Button::new("Redo"))
                            .clicked()
                        {
                            self.redo();
                            ui.close();
                        }
                        ui.separator();
                        if ui
                            .add_enabled(can_restore, egui::Button::new("Restore backup..."))
                            .clicked()
                        {
                            self.confirm_restore = true;
                            ui.close();
                        }
                    });
                });
            }

            ui.horizontal(|ui| {
                ui.heading("NYC GCI Editor");
                ui.separator();

                let can_undo = !self.undo_stack.is_empty() || self.pending_undo.is_some();
                let can_redo = !self.redo_stack.is_empty();
                if ui
                    .add_enabled(can_undo, egui::Button::new("Undo"))
                    .clicked()
                {
                    self.undo();
                }
                if ui
                    .add_enabled(can_redo, egui::Button::new("Redo"))
                    .clicked()
                {
                    self.redo();
                }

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
                    if let Some(backup) = &self.original_backup_path {
                        ui.label(
                            RichText::new(format!("backup: {}", backup.display()))
                                .small()
                                .color(Color32::from_rgb(140, 180, 140)),
                        );
                    }
                } else {
                    ui.label(RichText::new("No file loaded").color(Color32::GRAY));
                }
            });
        });
    }

    fn ui_left_panel(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("cars")
            .default_size(260.0)
            .show(ui, |ui| {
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

                let mut new_selected: Option<usize> = None;
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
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
                    });
                if let Some(ns) = new_selected {
                    self.commit_pending_if_any();
                    self.selected = ns;
                    self.edit_bufs_for = None;
                }
            });
    }

    fn ui_central(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default().show(ui, |ui| {
            if self.gci.is_none() {
                ui.vertical_centered(|ui| {
                    ui.add_space(80.0);
                    ui.heading("NYC GCI Editor");
                    ui.add_space(8.0);
                    ui.label("View and edit GTA2 car physics files (nyc.gci).");
                    ui.add_space(16.0);
                    if ui.button("Open nyc.gci...").clicked() {
                        self.open_dialog();
                    }
                    ui.add_space(20.0);
                    ui.label(
                        RichText::new("Tip: you can also pass a .gci path as the first argument.")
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
                if let Some(codename) = sty::car_model_name(model_id) {
                    ui.label(RichText::new(codename).small().color(Color32::GRAY));
                }
                if modified {
                    ui.label(RichText::new("modified").color(Color32::from_rgb(255, 200, 100)));
                }
                let can_undo = !self.undo_stack.is_empty() || self.pending_undo.is_some();
                let can_redo = !self.redo_stack.is_empty();
                if ui.add_enabled(can_undo, egui::Button::new("Undo")).clicked() {
                    self.undo();
                }
                if ui.add_enabled(can_redo, egui::Button::new("Redo")).clicked() {
                    self.redo();
                }
            });
            ui.separator();

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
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
                        ui.add_space(12.0);
                        self.ui_sprite_box(ui, model_id);
                    });

                    ui.add_space(8.0);
                    ui.group(|ui| {
                        ui.label(RichText::new("Physics").strong());
                        ui.label(
                            RichText::new(
                                "Edit values and use File > Save. The original file is backed up automatically before the first overwrite.",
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
                                    let (changed, commit) = self.field_editor(ui, buf_index);
                                    if changed || commit {
                                        self.sync_buf_to_car(buf_index, commit);
                                        if commit {
                                            self.commit_edit_transaction();
                                        }
                                    }
                                    let out_of_range = self
                                        .edit_bufs
                                        .get(buf_index)
                                        .and_then(|s| s.trim().parse::<f32>().ok())
                                        .map(|v| v < meta.min || v > meta.max)
                                        .unwrap_or(false);
                                    let range_text = format!("{:.3} .. {:.3}", meta.min, meta.max);
                                    let range_color = if out_of_range { Color32::from_rgb(255, 140, 140) } else { Color32::GRAY };
                                    ui.label(RichText::new(range_text).small().color(range_color));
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

    /// Framed box with the selected car's sprite, shown next to Identity/basic.
    fn ui_sprite_box(&mut self, ui: &mut egui::Ui, model_id: u8) {
        egui::Frame::group(ui.style())
            .stroke(egui::Stroke::new(1.0, Color32::from_gray(90)))
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.set_min_width(230.0);
                ui.label(RichText::new("Car sprite").strong());
                ui.add_space(4.0);
                if self.stys.is_empty() {
                    ui.label(
                        RichText::new("No STY files loaded (bil/wil/ste.sty next to nyc.gci).")
                            .small()
                            .color(Color32::GRAY),
                    );
                } else if let Some(tex) = self.ensure_car_texture(ui.ctx(), model_id) {
                    let size = tex.size_vec2();
                    ui.add(
                        egui::Image::new(SizedTexture::new(tex.id(), size))
                            .max_size(Vec2::new(210.0, 120.0)),
                    );
                } else {
                    ui.label(
                        RichText::new(format!("No car sprite for model {model_id}."))
                            .small()
                            .color(Color32::GRAY),
                    );
                }
            });
    }

    fn field_row_text(&mut self, ui: &mut egui::Ui, label: &str, desc: &str, buf_index: usize) {
        ui.label(label);
        ui.vertical(|ui| {
            let (changed, commit) = self.field_editor(ui, buf_index);
            if changed || commit {
                self.sync_buf_to_car(buf_index, commit);
                if commit {
                    self.commit_edit_transaction();
                }
            }
            ui.label(RichText::new(desc).small().color(Color32::GRAY));
        });
        ui.end_row();
    }

    fn field_editor(&mut self, ui: &mut egui::Ui, buf_index: usize) -> (bool, bool) {
        if self.edit_bufs.len() <= buf_index {
            return (false, false);
        }
        let resp =
            ui.add(egui::TextEdit::singleline(&mut self.edit_bufs[buf_index]).desired_width(140.0));
        // Commit/normalize on focus loss (Enter/tab/click away).
        let commit = resp.lost_focus();
        (resp.changed(), commit)
    }

    fn ui_original_comparison(&mut self, ui: &mut egui::Ui, sel: usize) {
        let Some(orig) = self
            .original
            .as_ref()
            .and_then(|o| o.cars.get(sel))
            .cloned()
        else {
            return;
        };
        let Some(cur) = self.gci.as_ref().and_then(|g| g.cars.get(sel)).cloned() else {
            return;
        };
        if orig == cur {
            ui.label(
                RichText::new("No changes from last saved version.")
                    .small()
                    .color(Color32::GRAY),
            );
            return;
        }
        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Differences vs last saved version")
                        .strong()
                        .color(Color32::from_rgb(255, 210, 120)),
                );
                if ui.small_button("Revert this car").clicked() {
                    self.commit_pending_if_any();
                    let changed = self
                        .gci
                        .as_ref()
                        .and_then(|g| g.cars.get(sel))
                        .map(|c| c != &orig)
                        .unwrap_or(false);
                    if changed {
                        if let Some(gci) = &self.gci {
                            self.undo_stack.push(gci.clone());
                            if self.undo_stack.len() > 200 {
                                let drop_n = self.undo_stack.len() - 200;
                                self.undo_stack.drain(0..drop_n);
                            }
                            self.redo_stack.clear();
                        }
                        if let Some(g) = self.gci.as_mut() {
                            if let Some(slot) = g.cars.get_mut(sel) {
                                *slot = orig.clone();
                            }
                        }
                        self.edit_bufs_for = None;
                        self.status = "Reverted selected car (undo available).".to_string();
                    } else {
                        self.edit_bufs_for = None;
                    }
                }
            });
            egui::Grid::new("diffs")
                .num_columns(3)
                .spacing([12.0, 4.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Field").strong());
                    ui.label(RichText::new("Saved").strong());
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
                        RichText::new("Edits clamp to valid ranges; save creates .bak backup.")
                            .small()
                            .color(Color32::GRAY),
                    );
                });
            });
        });
    }
}

fn tmp_path_for(dest: &Path) -> PathBuf {
    let mut name = dest.as_os_str().to_os_string();
    name.push(".tmp");
    PathBuf::from(name)
}

#[cfg(target_os = "macos")]
impl App {
    fn handle_native_menu(&mut self, ctx: &egui::Context) {
        let Some(menu) = &self.native_menu else {
            return;
        };
        let actions = menu.poll();
        for action in actions {
            match action {
                crate::native_menu::NativeMenuAction::Open => self.open_dialog(),
                crate::native_menu::NativeMenuAction::Reload => {
                    if let Some(p) = self.file_path.clone() {
                        self.load_path(p);
                    }
                }
                crate::native_menu::NativeMenuAction::Save => {
                    self.commit_pending_if_any();
                    self.save();
                }
                crate::native_menu::NativeMenuAction::SaveAs => {
                    self.commit_pending_if_any();
                    self.save_as();
                }
                crate::native_menu::NativeMenuAction::Undo => self.undo(),
                crate::native_menu::NativeMenuAction::Redo => self.redo(),
                crate::native_menu::NativeMenuAction::RestoreBackup => {
                    self.confirm_restore = true;
                }
                crate::native_menu::NativeMenuAction::Quit => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        #[cfg(target_os = "macos")]
        self.handle_native_menu(ui.ctx());

        self.ui_top_bar(ui);
        self.ui_left_panel(ui);
        self.ui_bottom(ui);
        self.ui_central(ui);

        if self.confirm_restore {
            let mut open = true;
            let backup = self.backup_path();
            egui::Window::new("Restore backup?")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .open(&mut open)
                .show(ui.ctx(), |ui| {
                    ui.label("This will replace the currently loaded car data with the backup file.");
                    if let Some(path) = &backup {
                        ui.label(RichText::new(path.display().to_string()).small().color(Color32::GRAY));
                    } else {
                        ui.label(RichText::new("No backup file found.").small().color(Color32::from_rgb(255, 140, 140)));
                    }
                    ui.add_space(8.0);
                    ui.label("Your current in-memory edits will be replaced (you can Undo after restore).");
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        let can_restore = backup.as_ref().map(|p| p.exists()).unwrap_or(false);
                        if ui.add_enabled(can_restore, egui::Button::new("Restore")).clicked() {
                            self.restore_backup();
                            self.confirm_restore = false;
                        }
                        if ui.button("Cancel").clicked() {
                            self.confirm_restore = false;
                        }
                    });
                });
            if !open {
                self.confirm_restore = false;
            }
        }
    }
}

/// Test helper used by `sty.rs` unit tests (mirrors the STY viewer crate).
#[cfg(test)]
pub(crate) fn env_var(new_name: &str, old_name: &str) -> Option<std::ffi::OsString> {
    std::env::var_os(new_name).or_else(|| std::env::var_os(old_name))
}
