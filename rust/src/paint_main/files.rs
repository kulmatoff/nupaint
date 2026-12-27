use super::*;

#[godot_api(secondary)]
impl PaintMain {
    pub(super) fn project_dialog(&mut self, name: &str) {
        self.canvas().bind_mut().finish_interaction();
        self.base()
            .get_node_as::<FileDialog>(name)
            .popup_centered_ratio_ex()
            .ratio(0.7)
            .done();
    }

    pub(super) fn save_current(&mut self, save_as: bool) {
        if !save_as {
            if let Some(path) = self.tabs[self.active].path.clone() {
                self.save_project(path.as_str().into());
                return;
            }
        }
        let mut dialog = self.base().get_node_as::<FileDialog>("%SaveProject");
        let name = Path::new(&self.tabs[self.active].name).with_extension("nupaint");
        dialog.set_current_file(name.to_string_lossy().as_ref());
        self.project_dialog("%SaveProject");
    }

    pub(super) fn project_error(&self, action: &str, error: std::io::Error) {
        let mut dialog = self
            .base()
            .get_node_as::<godot::classes::AcceptDialog>("%ProjectError");
        dialog.set_text(format!("Could not {action} project.\n{error}").as_str());
        dialog.popup_centered();
    }

    #[func]
    fn project_session(&self) -> i64 {
        self.tabs.get(self.active).map_or(0, |t| t.session)
    }
    #[func]
    pub(super) fn save_project(&mut self, path: GString) {
        let closing = std::mem::take(&mut self.closing);
        let quitting = std::mem::take(&mut self.quitting);
        let mut path = path.to_string();
        if !super::workspace::is_project(&path) {
            path.push_str(".nupaint");
        }
        if self
            .tabs
            .iter()
            .enumerate()
            .any(|(i, t)| i != self.active && t.path.as_deref() == Some(&path))
        {
            self.project_error(
                "save",
                std::io::Error::other("That project is open in another tab."),
            );
            return;
        }
        match self.snapshot().save(Path::new(&path)) {
            Ok(()) => {
                self.tabs[self.active].name = filename(&path);
                self.refresh_recent(Some(&path));
                self.tabs[self.active].path = Some(path);
                self.mark_saved();
                if closing {
                    self.quitting = quitting;
                    self.close_project();
                }
            }
            Err(e) => self.project_error("save", e),
        }
    }

    #[func]
    pub(super) fn open_project(&mut self, path: GString) {
        let path = path.to_string();
        if !is_project(&path) {
            self.load_image(&path, false);
            return;
        }
        if let Some(index) = self
            .tabs
            .iter()
            .position(|t| t.path.as_deref() == Some(&path))
        {
            self.refresh_recent(Some(&path));
            self.activate(index);
            return;
        }
        match Project::load(Path::new(&path)) {
            Ok(project) => {
                self.refresh_recent(Some(&path));
                self.start_tab(filename(&path), Some(path));
                self.show_project(project, None);
            }
            Err(e) => self.project_error("open", e),
        }
    }

    #[func]
    pub(super) fn import_image(&mut self, path: GString) {
        self.load_image(&path.to_string(), true);
    }

    #[func]
    pub(super) fn switch_project(&mut self, index: i64) {
        self.activate(index as usize);
    }

    #[func]
    pub(super) fn close_project(&mut self) {
        self.canvas().bind_mut().finish_interaction();
        self.tabs.remove(self.active).clear_backup();
        if self.quitting && self.tabs.is_empty() {
            self.base().get_tree().quit();
            self.base_mut().set_process(false);
            return;
        }
        if self.tabs.is_empty() {
            self.tabs
                .push(Tab::new(format!("Project {}", self.next_project), None));
            self.next_project += 1;
            self.active = 0;
            self.canvas().bind_mut().new_document(1024, 768, true);
            self.mark_saved();
            self.refresh();
        } else {
            self.resume(self.active.min(self.tabs.len() - 1));
            if self.quitting {
                self.base_mut().call_deferred("request_quit", &[]);
            }
        }
    }

    #[func]
    pub(super) fn files_dropped(&mut self, files: PackedStringArray) {
        if files.is_empty() {
            return;
        }
        self.canvas().bind_mut().finish_interaction();
        self.dropped = files.as_slice().iter().map(|p| p.to_string()).collect();
        let count = self.dropped.iter().filter(|p| !is_project(p)).count();
        if count == 0 {
            self.process_drop(false);
            return;
        }
        let mut dialog = self.base().get_node_as::<ConfirmationDialog>("%DropImages");
        let (item, layer, project) = if count == 1 {
            (
                format!(
                    "“{}”",
                    filename(self.dropped.iter().find(|p| !is_project(p)).unwrap())
                ),
                "Add as Layer",
                "Open as Project",
            )
        } else {
            (
                format!("{count} images"),
                "Add as Layers",
                "Open as Projects",
            )
        };
        dialog.set_text(
            format!(
                "Open {item} in “{}” or separately?",
                self.tabs[self.active].name
            )
            .as_str(),
        );
        dialog.set_ok_button_text(layer);
        if let Some(button) = self.drop_choice.as_mut() {
            button.set_text(project);
        }
        dialog.popup_centered();
    }

    pub(super) fn process_drop(&mut self, as_layers: bool) {
        let paths = std::mem::take(&mut self.dropped);
        for path in paths.iter().filter(|p| !is_project(p)) {
            self.load_image(path, as_layers);
        }
        for path in paths.iter().filter(|p| is_project(p)) {
            self.open_project(path.as_str().into());
        }
    }

    #[func]
    pub(super) fn drop_as_layers(&mut self) {
        self.process_drop(true);
    }

    #[func]
    pub(super) fn drop_as_projects(&mut self, _action: StringName) {
        self.base()
            .get_node_as::<ConfirmationDialog>("%DropImages")
            .hide();
        self.process_drop(false);
    }

    #[func]
    pub(super) fn cancel_drop(&mut self) {
        self.dropped.clear();
    }

    #[func]
    pub(super) fn file_menu_action(&mut self, id: i64) {
        match id {
            0 => self.open_new_file(),
            1 => self.open_save_dialog(),
            2 => self.project_dialog("%OpenProject"),
            3 => self.save_current(false),
            4 => self.save_current(true),
            5 => self.project_dialog("%ImportImage"),
            6 => self.ask_close(),
            7 => self.open_clipboard_image(false),
            8 => self.open_clipboard_image(true),
            _ => {}
        }
    }

    #[func]
    pub(super) fn open_save_dialog(&mut self) {
        self.canvas().bind_mut().finish_interaction();

        self.base()
            .get_node_as::<FileDialog>("%SaveDialog")
            .popup_centered_ratio_ex()
            .ratio(0.7)
            .done();
    }

    #[func]
    pub(super) fn save_png(&mut self, path: GString) {
        let mut path = path.to_string();

        if !path.to_lowercase().ends_with(".png") {
            path.push_str(".png");
        }

        let result = self
            .canvas()
            .bind_mut()
            .save_png(GString::from(path.as_str()));

        if result != Error::OK {
            godot_error!("PNG export failed: {}", path);
        }
    }
}

#[godot_api(secondary)]
impl PaintMain {
    #[func]
    fn save_close(&mut self) {
        self.closing = true;
        self.save_current(false);
    }
    #[func]
    fn cancel_close(&mut self) {
        self.closing = false;
        self.quitting = false;
    }
    #[func]
    fn discard_close(&mut self, _action: StringName) {
        self.base()
            .get_node_as::<ConfirmationDialog>("%CloseProject")
            .hide();
        self.close_project();
    }
    #[func]
    fn open_recent(&mut self, id: i64) {
        if let Some(menu) = &self.recent {
            let path = menu.get_item_tooltip(id as i32);
            if !path.is_empty() {
                self.open_project(path);
            }
        }
    }
    pub(super) fn refresh_recent(&mut self, new: Option<&str>) {
        let file = std::path::PathBuf::from(
            godot::classes::Os::singleton()
                .get_user_data_dir()
                .to_string(),
        )
        .join("recent.txt");
        let old = std::fs::read_to_string(&file).unwrap_or_default();
        let paths: Vec<_> = new
            .into_iter()
            .chain(
                old.lines()
                    .filter(|p| Some(*p) != new && Path::new(p).is_file()),
            )
            .take(10)
            .collect();
        if new.is_some() {
            let _ = std::fs::write(file, paths.join("\n"));
        }
        let menu = self.recent.as_mut().unwrap();
        menu.clear();
        if paths.is_empty() {
            menu.add_item("No recent projects");
            menu.set_item_disabled(0, true);
        }
        for (i, p) in paths.iter().enumerate() {
            menu.add_item_ex(filename(p).as_str()).id(i as i32).done();
            menu.set_item_tooltip(i as i32, *p);
        }
    }
}
