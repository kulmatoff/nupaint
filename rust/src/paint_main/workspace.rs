use super::*;
use crate::paint_document::History;
use godot::classes::image::Interpolation;

type Stamp = (
    u64,
    Color,
    crate::tools::ToolSizes,
    f32,
    f32,
    (i32, i32),
    std::sync::Arc<Vec<u8>>,
    (Option<crate::paint_canvas::guides::Axis>, u8),
    GString,
);

pub(super) struct Tab {
    pub session: i64,
    backup: Option<Backup>,
    backed: Option<Stamp>,
    needs_save: bool,
    saved: Option<Stamp>,
    observed: Option<Stamp>,
    dirty: bool,
    pub name: String,
    pub path: Option<String>,
    // Only the active project owns the canvas, stroke buffers and GPU textures.
    parked: Option<(Project, History)>,
}

impl Tab {
    pub fn new(name: String, path: Option<String>) -> Self {
        static NEXT: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(1);
        Self {
            session: NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            name,
            path,
            parked: None,
            backup: None,
            backed: None,
            needs_save: false,
            saved: None,
            observed: None,
            dirty: false,
        }
    }
}

pub(super) fn filename(path: &str) -> String {
    Path::new(path)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

pub(super) fn is_project(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.ends_with(".gdpaint") || lower.ends_with(".nupaint")
}

impl PaintMain {
    pub(super) fn setup_workspace(&mut self) {
        let owner = self.to_gd();
        if let Some(mut window) = self.base().get_window() {
            window.connect("files_dropped", &owner.callable("files_dropped"));
        }
        if let Some(mut popup) = self
            .base()
            .get_node_as::<MenuButton>("%Projects")
            .get_popup()
        {
            popup.connect("id_pressed", &owner.callable("switch_project"));
        }
        let mut dialog = self.base().get_node_as::<ConfirmationDialog>("%DropImages");
        self.drop_choice = dialog
            .add_button_ex("Open as Projects")
            .action("projects")
            .done();
        dialog.connect("confirmed", &owner.callable("drop_as_layers"));
        dialog.connect("custom_action", &owner.callable("drop_as_projects"));
        dialog.connect("canceled", &owner.callable("cancel_drop"));
        self.base()
            .get_node_as::<ConfirmationDialog>("%CloseProject")
            .connect("confirmed", &owner.callable("save_close"));
        let mut close = self
            .base()
            .get_node_as::<ConfirmationDialog>("%CloseProject");
        close.add_button_ex("Discard").action("discard").done();
        close.connect("custom_action", &owner.callable("discard_close"));
        self.base()
            .get_node_as::<FileDialog>("%SaveProject")
            .connect("canceled", &owner.callable("cancel_close"));
    }

    fn artwork_color(canvas: &Gd<PaintCanvas>, picker: &LabPicker) -> Color {
        if canvas.has_meta("artwork_color") {
            canvas.get_meta("artwork_color").to()
        } else {
            picker.get_selected_color()
        }
    }
    fn stamp(&self) -> Stamp {
        let canvas = self.canvas();
        let c = canvas.bind();
        let picker = self.picker();
        let p = picker.bind();
        let rev = c.document.bind().revision();
        (
            rev,
            Self::artwork_color(&canvas, &p),
            c.tool_sizes(),
            c.brush_softness,
            c.fill_tolerance,
            p.settings(),
            c.selection.mask.clone(),
            (c.axis, c.repeats),
            c.document.bind().export_settings.clone(),
        )
    }

    pub(super) fn mark_saved(&mut self) {
        self.tabs[self.active].clear_backup();
        self.tabs[self.active].needs_save = false;
        self.tabs[self.active].saved = Some(self.stamp());
        self.tabs[self.active].observed = None;
        self.tabs[self.active].dirty = false;
        self.update_switcher();
    }

    pub(super) fn track_edits(&mut self) {
        let stamp = self.stamp();
        let tab = &mut self.tabs[self.active];
        // Compare large selection buffers only when the mask or settings change.
        if tab
            .observed
            .as_ref()
            .is_some_and(|last| std::sync::Arc::ptr_eq(&last.6, &stamp.6) && last == &stamp)
        {
            return;
        }
        let dirty = tab.needs_save || tab.saved.as_ref().is_some_and(|saved| saved != &stamp);
        tab.observed = Some(stamp);
        if dirty != tab.dirty {
            tab.dirty = dirty;
            self.update_switcher();
        }
    }

    pub(super) fn update_switcher(&self) {
        let mut button = self.base().get_node_as::<MenuButton>("%Projects");
        let name = &self.tabs[self.active].name;
        let mut label: String = name.chars().take(24).collect();
        if label.len() < name.len() {
            label.push('…');
        }
        let star = if self.tabs[self.active].dirty {
            "*"
        } else {
            ""
        };
        label.push_str(star);
        if let Some(mut window) = self.base().get_window() {
            window.set_title(format!("{name}{star} — NuPaint").as_str());
        }
        button.set_text(format!("{label} ▾").as_str());
        button.set_tooltip_text(format!("{name}\nSwitch project · Ctrl+Tab").as_str());
        button.set_visible(self.tabs.len() > 1);
        if let Some(mut popup) = button.get_popup() {
            popup.clear();
            for (id, tab) in self.tabs.iter().enumerate() {
                popup
                    .add_radio_check_item_ex(
                        format!(
                            "{}   {}{}",
                            id + 1,
                            tab.name,
                            if tab.dirty { "*" } else { "" }
                        )
                        .as_str(),
                    )
                    .id(id as i32)
                    .done();
                popup.set_item_checked(id as i32, id == self.active);
                if let Some(path) = &tab.path {
                    popup.set_item_tooltip(id as i32, path.as_str());
                }
            }
        }
    }

    pub(super) fn snapshot(&self) -> Project {
        self.canvas().bind_mut().finish_interaction();
        self.live_snapshot()
    }
    fn live_snapshot(&self) -> Project {
        let canvas = self.canvas();
        let state = canvas.bind();
        let mut project = state.document.bind().snapshot();
        let picker = self.picker();
        project.color = Self::artwork_color(&canvas, &picker.bind());
        project.sizes = state.tool_sizes();
        project.softness = state.brush_softness;
        project.tolerance = state.fill_tolerance;
        project.tool = state.tool;
        project.mask = state.selection.mask.clone();
        project.guides = (state.axis, state.repeats);
        project.view = state.view();
        (project.mode, project.harmony) = picker.bind().settings();
        project
    }

    fn park_active(&mut self) {
        let project = self.snapshot();
        self.track_edits();
        let history = self
            .canvas()
            .bind()
            .document
            .clone()
            .bind_mut()
            .take_history();
        self.tabs[self.active].parked = Some((project, history));
    }

    pub(super) fn start_tab(&mut self, name: String, path: Option<String>) {
        self.park_active();
        self.layer_focus = false;
        self.active = self.tabs.len();
        self.tabs.push(Tab::new(name, path));
        self.update_switcher();
    }

    pub(super) fn activate(&mut self, index: usize) {
        if index >= self.tabs.len() || index == self.active {
            return;
        }
        self.park_active();
        self.resume(index);
    }

    pub(super) fn resume(&mut self, index: usize) {
        self.layer_focus = false;
        self.active = index;
        let (project, history) = self.tabs[index].parked.take().expect("inactive project");
        self.show_project(project, Some(history));
    }

    pub(super) fn show_project(&mut self, project: Project, history: Option<History>) {
        let color = project.color;
        let (tool, mode, harmony) = (project.tool, project.mode, project.harmony);
        {
            let mut canvas = self.canvas();
            let mut state = canvas.bind_mut();
            state.new_document(project.width as i32, project.height as i32, false);
            state.brush_color = color;
            state.sizes = project.sizes;
            state.brush_size = state.sizes[state.tool as usize];
            state.brush_softness = project.softness;
            state.fill_tolerance = project.tolerance;
            (state.axis, state.repeats) = project.guides;
            state.restore_view(project.view);
            state.document.bind_mut().restore(project);
            if let Some(history) = history {
                state.document.bind_mut().resume_history(history);
            }
            state.reload_document();
        }
        let mut picker = self.picker();
        picker.set_block_signals(true);
        picker.bind_mut().restore_settings(color, mode, harmony);
        picker.set_block_signals(false);
        self.select_tool(tool);
        self.refresh();
        if self.tabs[self.active].saved.is_none() {
            self.mark_saved();
        } else {
            self.update_switcher();
        }
    }

    pub(super) fn ask_close(&mut self) {
        self.canvas().bind_mut().finish_interaction();
        self.track_edits();
        if !self.tabs[self.active].dirty {
            self.close_project();
            return;
        }
        let mut dialog = self
            .base()
            .get_node_as::<ConfirmationDialog>("%CloseProject");
        dialog.set_text(format!("Do you want to save “{}”?", self.tabs[self.active].name).as_str());
        dialog.popup_centered();
    }

    pub(super) fn image_error(&self, path: &str, message: &str) {
        let mut dialog = self
            .base()
            .get_node_as::<godot::classes::AcceptDialog>("%ProjectError");
        dialog.set_text(format!("Could not open “{}”.\n{message}", filename(path)).as_str());
        dialog.popup_centered();
    }

    pub(super) fn load_image(&mut self, path: &str, as_layer: bool) {
        let mut image = Image::new_gd();
        if image.load(path) != Error::OK || image.is_empty() {
            self.image_error(path, "Choose a readable PNG, JPEG, WebP, BMP or TGA image.");
            return;
        }
        self.import_pixels(image, Some(path), as_layer);
    }

    pub(super) fn import_pixels(
        &mut self,
        mut image: Gd<Image>,
        source: Option<&str>,
        as_layer: bool,
    ) {
        let path = source.unwrap_or("Clipboard");
        let (mut w, mut h) = (image.get_width(), image.get_height());
        if !as_layer && w.max(h) > crate::MAX_DIMENSION {
            self.image_error(
                path,
                "This image exceeds 8192 pixels per side. Add it as a layer to fit the canvas.",
            );
            return;
        }
        image.clear_mipmaps();
        image.convert(Format::RGBA8);
        let name = filename(path);
        let mut canvas = self.canvas();
        let (cw, ch) = if as_layer {
            canvas.bind_mut().finish_interaction();
            let doc = canvas.bind().document.clone();
            let doc = doc.bind();
            (doc.document_width(), doc.document_height())
        } else {
            (w, h)
        };
        if w > cw || h > ch {
            let ratio = (cw as f64 / w as f64).min(ch as f64 / h as f64);
            w = ((w as f64 * ratio).round() as i32).clamp(1, cw);
            h = ((h as f64 * ratio).round() as i32).clamp(1, ch);
            image
                .resize_ex(w, h)
                .interpolation(Interpolation::LANCZOS)
                .done();
        }
        let data = image.get_data();
        if data.len() != w as usize * h as usize * 4 {
            self.image_error(path, "The image could not be converted to RGBA.");
            return;
        }
        if !as_layer {
            self.start_tab(name.clone(), None);
            canvas.bind_mut().new_document(w, h, false);
        }
        let rect = Rect2i::new(
            Vector2i::new((cw - w) / 2, (ch - h) / 2),
            Vector2i::new(w, h),
        );
        canvas
            .bind()
            .document
            .clone()
            .bind_mut()
            .place_image(name, rect, data, as_layer);
        canvas.bind_mut().reload_document();
        self.refresh();
        if !as_layer {
            self.mark_saved();
            if source.is_none() {
                // Clipboard pixels have no backing file to reopen after closing.
                self.tabs[self.active].needs_save = true;
                self.track_edits();
            }
        }
    }
}

use std::{
    fs::{self, File},
    io,
    path::PathBuf,
    thread::JoinHandle,
};

pub(super) struct Backup {
    path: PathBuf,
    _lock: File,
    writer: Option<JoinHandle<io::Result<()>>>,
}
fn directory() -> PathBuf {
    PathBuf::from(
        godot::classes::Os::singleton()
            .get_user_data_dir()
            .to_string(),
    )
    .join("backups")
}
impl Backup {
    fn claim(path: PathBuf) -> io::Result<Self> {
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path.with_extension("lock"))?;
        lock.try_lock()?;
        Ok(Self {
            path,
            _lock: lock,
            writer: None,
        })
    }
    fn new() -> io::Result<Self> {
        let dir = directory();
        fs::create_dir_all(&dir)?;
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        Self::claim(dir.join(format!("{}-{id}.nupaint", std::process::id())))
    }
    fn finish(&mut self) -> io::Result<()> {
        if let Some(worker) = self.writer.take() {
            worker
                .join()
                .map_err(|_| io::Error::other("Backup worker stopped"))??;
        }
        Ok(())
    }
    fn discard(mut self) {
        let _ = self.finish();
        let _ = fs::remove_file(&self.path);
        let path = self.path.with_extension("lock");
        drop(self);
        let _ = fs::remove_file(path);
    }
}
impl Tab {
    pub(super) fn clear_backup(&mut self) {
        if let Some(file) = self.backup.take() {
            file.discard();
        }
        self.backed = None;
    }
    fn backup(&mut self, live: Option<&Project>) -> io::Result<()> {
        if let Some(file) = &mut self.backup {
            if file.writer.as_ref().is_some_and(|w| !w.is_finished()) {
                return Ok(());
            }
            if let Err(e) = file.finish() {
                self.backed = None;
                return Err(e);
            }
        }
        if !self.dirty {
            self.clear_backup();
            return Ok(());
        }
        if self.backed == self.observed && self.backup.is_some() {
            return Ok(());
        }
        let project = live
            .unwrap_or_else(|| &self.parked.as_ref().unwrap().0)
            .clone();
        if self.backup.is_none() {
            self.backup = Some(Backup::new()?);
        }
        let file = self.backup.as_mut().unwrap();
        let path = file.path.clone();
        file.writer = Some(std::thread::Builder::new().spawn(move || {
            project.save(&path)?;
            #[cfg(unix)]
            File::open(path.parent().unwrap())?.sync_all()?;
            Ok(())
        })?);
        self.backed = self.observed.clone();
        Ok(())
    }
}

#[godot_api(secondary)]
impl PaintMain {
    pub(super) fn setup_recovery(&mut self) {
        let owner = self.to_gd();
        self.base().get_tree().set_auto_accept_quit(false);
        self.base()
            .get_window()
            .unwrap()
            .connect("close_requested", &owner.callable("request_quit"));
        self.base()
            .get_node_as::<ConfirmationDialog>("%CloseProject")
            .connect("canceled", &owner.callable("cancel_close"));
        let mut dialog = self.base().get_node_as::<ConfirmationDialog>("%Recovery");
        dialog.connect("confirmed", &owner.callable("recover"));
        dialog
            .add_button_ex("Discard backups")
            .action("discard")
            .done();
        dialog.connect("custom_action", &owner.callable("discard_backups"));
        if let Ok(files) = fs::read_dir(directory()) {
            for entry in files.flatten() {
                let path = entry.path();
                if path
                    .extension()
                    .is_some_and(|s| s == "gdpaint" || s == "nupaint")
                    && let Ok(file) = Backup::claim(path)
                {
                    self.recovery.push(file);
                }
            }
        }
        if !self.recovery.is_empty() {
            dialog.set_text(format!("Found {} project backup(s) after an interrupted session. Open as unsaved copies?",self.recovery.len()).as_str());
            dialog.call_deferred("popup_centered", &[]);
        }
    }
    #[func]
    fn request_quit(&mut self) {
        if self
            .base()
            .get_node_as::<godot::classes::AcceptDialog>("%Shaders")
            .is_visible()
        {
            return;
        }
        if self.tabs.is_empty() {
            return;
        }
        self.quitting = true;
        self.ask_close();
    }
    #[func]
    pub(super) fn backup_now(&mut self) {
        self.track_edits();
        let live = self.live_snapshot();
        for i in 0..self.tabs.len() {
            if let Err(e) = self.tabs[i].backup((i == self.active).then_some(&live)) {
                self.project_error("back up", e);
            }
        }
    }
    #[func]
    fn discard_backups(&mut self, _action: StringName) {
        self.base()
            .get_node_as::<ConfirmationDialog>("%Recovery")
            .hide();
        for file in self.recovery.drain(..) {
            file.discard();
        }
    }
    #[func]
    fn recover(&mut self) {
        for (n, file) in std::mem::take(&mut self.recovery).into_iter().enumerate() {
            match Project::load(&file.path) {
                Ok(project) => {
                    self.start_tab(format!("Recovered {}", n + 1), None);
                    self.show_project(project, None);
                    let tab = &mut self.tabs[self.active];
                    tab.backup = Some(file);
                    tab.needs_save = true;
                    self.track_edits();
                }
                Err(e) => self.project_error("recover", e),
            }
        }
    }
}
