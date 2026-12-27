pub(super) const FILE_PRESETS: &[(&str, i32, i32)] = &[
    ("Custom", 0, 0),
    ("HD - 1280 x 720", 1280, 720),
    ("Full HD - 1920 x 1080", 1920, 1080),
    ("QHD - 2560 x 1440", 2560, 1440),
    ("4K UHD - 3840 x 2160", 3840, 2160),
    ("Square - 1024 x 1024", 1024, 1024),
    ("Portrait - 1080 x 1920", 1080, 1920),
    ("A4 - 2480 x 3508", 2480, 3508),
    ("A5 - 1748 x 2480", 1748, 2480),
    ("Texture - 512 x 512", 512, 512),
    ("Texture - 2048 x 2048", 2048, 2048),
    ("Texture - 4096 x 4096", 4096, 4096),
];

use super::*;

#[godot_api(secondary)]
impl PaintMain {
    #[func]
    pub(super) fn open_new_file(&mut self) {
        self.canvas().bind_mut().finish_interaction();

        let canvas = self.canvas();
        let document = canvas.bind().document.clone();

        let (width, height) = {
            let state = document.bind();

            (state.document_width(), state.document_height())
        };

        self.set_new_dimensions(width, height);

        self.base()
            .get_node_as::<OptionButton>("%NewPreset")
            .select(0);

        self.base().get_node_as::<Label>("%NewError").set_text("");

        let height = (self.base().get_viewport_rect().size.y as i32 - 80).clamp(160, 420);
        let mut dialog = self.base().get_node_as::<ConfirmationDialog>("%NewFile");
        dialog.set_min_size(Vector2i::new(440, height));
        dialog.reset_size();
        dialog.popup_centered();
    }

    #[func]
    pub(super) fn new_preset_selected(&mut self, index: i64) {
        if index <= 0 {
            return;
        }

        if let Some(&(_, width, height)) = FILE_PRESETS.get(index as usize) {
            self.set_new_dimensions(width, height);
        }
    }

    #[func]
    pub(super) fn dimension_changed(&mut self, _text: GString) {
        self.base()
            .get_node_as::<OptionButton>("%NewPreset")
            .select(0);

        self.base().get_node_as::<Label>("%NewError").set_text("");
    }

    #[func]
    pub(super) fn swap_dimensions(&mut self) {
        let width = self.base().get_node_as::<LineEdit>("%NewWidth").get_text();

        let height = self.base().get_node_as::<LineEdit>("%NewHeight").get_text();

        self.base()
            .get_node_as::<LineEdit>("%NewWidth")
            .set_text(&height);

        self.base()
            .get_node_as::<LineEdit>("%NewHeight")
            .set_text(&width);

        self.base()
            .get_node_as::<OptionButton>("%NewPreset")
            .select(0);
    }

    pub(super) fn set_new_dimensions(&mut self, width: i32, height: i32) {
        self.base()
            .get_node_as::<LineEdit>("%NewWidth")
            .set_text(width.to_string().as_str());

        self.base()
            .get_node_as::<LineEdit>("%NewHeight")
            .set_text(height.to_string().as_str());
    }

    #[func]
    pub(super) fn create_new_file(&mut self) {
        let read_dimension = |name: &str| {
            self.base()
                .get_node_as::<LineEdit>(name)
                .get_text()
                .to_string()
                .trim()
                .parse::<i32>()
                .ok()
                .filter(|v| (1..=crate::MAX_DIMENSION).contains(v))
        };

        let width = read_dimension("%NewWidth");
        let height = read_dimension("%NewHeight");

        let (Some(width), Some(height)) = (width, height) else {
            self.base()
                .get_node_as::<Label>("%NewError")
                .set_text("Enter whole numbers from 1 to 8192.");

            return;
        };

        let white = self
            .base()
            .get_node_as::<CheckButton>("%WhiteBackground")
            .is_pressed();

        self.base()
            .get_node_as::<ConfirmationDialog>("%NewFile")
            .hide();

        self.start_tab(format!("Project {}", self.next_project), None);
        self.next_project += 1;
        self.canvas().bind_mut().new_document(width, height, white);
        self.mark_saved();

        self.refresh();
    }
}
