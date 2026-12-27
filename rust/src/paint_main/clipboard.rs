use super::*;
use crate::paint_document::LayerClip;
use godot::classes::{DisplayServer, display_server::Feature};

fn system_has_image() -> bool {
    let display = DisplayServer::singleton();
    display.has_feature(Feature::CLIPBOARD) && display.clipboard_has_image()
}
use std::io::Write;
use std::process::{Command, Stdio};
use std::thread::JoinHandle;

// The application copy retains the tree, pixels and editable properties. A PNG
// is also offered to other programs on desktops with an image clipboard helper.
pub(super) struct Clipboard {
    data: LayerClip,
    image: Option<Gd<Image>>,
    owner: Option<JoinHandle<bool>>,
}

impl Clipboard {
    fn publish(data: LayerClip, doc: &crate::paint_document::PaintDocument) -> Self {
        // Composite while the source document still supplies the correct bounds.
        let image = doc.clip_image(&data);
        let owner = image.as_ref().and_then(Self::offer_png);
        Self { data, image, owner }
    }
    fn offer_png(image: &Gd<Image>) -> Option<JoinHandle<bool>> {
        let mut command = match DisplayServer::singleton().get_name().to_string().as_str() {
            "X11" => {
                let mut c = Command::new("xclip");
                c.args([
                    "-selection",
                    "clipboard",
                    "-in",
                    "-target",
                    "image/png",
                    "-quiet",
                ]);
                c
            }
            "Wayland" => {
                let mut c = Command::new("wl-copy");
                c.args(["--foreground", "--type", "image/png"]);
                c
            }
            _ => return None,
        };
        let png = image.save_png_to_buffer();
        let mut process = command
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let sent = process.stdin.take()?.write_all(png.as_slice()).is_ok();
        // Foreground helpers relinquish ownership when another app copies.
        std::thread::Builder::new()
            .spawn(move || process.wait().is_ok_and(|s| s.success() && sent))
            .ok()
    }
    fn replaced(&mut self) -> bool {
        if self.owner.as_ref().is_some_and(|p| p.is_finished()) {
            return self.owner.take().unwrap().join().unwrap_or(false);
        }
        false
    }
}

#[godot_api(secondary)]
impl PaintMain {
    #[func]
    fn refresh_clipboard_action(&mut self) {
        self.drop_replaced_clipboard();
        let available = system_has_image()
            || self
                .clipboard
                .as_ref()
                .is_some_and(|clip| clip.image.is_some());
        if let Some(mut popup) = self
            .base()
            .get_node_as::<MenuButton>("%FileMenu")
            .get_popup()
        {
            for id in [7, 8] {
                let index = popup.get_item_index(id);
                popup.set_item_disabled(index, !available);
            }
        }
    }
}

impl PaintMain {
    fn drop_replaced_clipboard(&mut self) {
        if self.clipboard.as_mut().is_some_and(Clipboard::replaced) {
            self.clipboard = None;
        }
    }

    pub(super) fn open_clipboard_image(&mut self, as_layer: bool) {
        self.drop_replaced_clipboard();
        let display = DisplayServer::singleton();
        let image = if system_has_image() {
            display.clipboard_get_image()
        } else {
            self.clipboard.as_ref().and_then(|clip| {
                let image = clip.image.as_ref()?;
                // Importing a layer may resize it. Keep the clipboard at native size.
                image.get_region(Rect2i::new(Vector2i::ZERO, image.get_size()))
            })
        };
        if let Some(image) = image.filter(|image| !image.is_empty()) {
            self.import_pixels(image, None, as_layer);
        } else {
            self.image_error("Clipboard", "Copy an image and try again.");
        }
    }

    pub(super) fn canvas_clipboard(&mut self, copy: bool) {
        let mut canvas = self.canvas();
        let mut state = canvas.bind_mut();
        state.finish_interaction();
        if copy {
            let mask = if self.layer_focus {
                &[][..]
            } else {
                state.selection.mask.as_slice()
            };
            let doc = state.document.bind();
            if let Some(data) = doc.capture_layers(mask) {
                self.clipboard = Some(Clipboard::publish(data, &doc));
            }
            return;
        }
        self.drop_replaced_clipboard();
        if let Some(clip) = &self.clipboard {
            state.document.bind_mut().paste_layers(&clip.data);
        } else {
            let display = DisplayServer::singleton();
            if !system_has_image() {
                return;
            }
            let Some(mut image) = display.clipboard_get_image() else {
                return;
            };
            if image.is_empty() {
                return;
            }
            image.clear_mipmaps();
            image.convert(Format::RGBA8);
            let mut doc = state.document.bind_mut();
            let size = Vector2i::new(doc.document_width(), doc.document_height());
            let extent = image.get_size().min(size);
            let Some(crop) = image.get_region(Rect2i::new((image.get_size() - extent) / 2, extent))
            else {
                return;
            };
            doc.place_image(
                "Pasted".into(),
                Rect2i::new((size - extent) / 2, extent),
                crop.get_data(),
                true,
            );
        }
        state.document.bind_mut().selection_mask = Default::default();
        state.reload_document();
        drop(state);
        self.refresh();
    }
}
