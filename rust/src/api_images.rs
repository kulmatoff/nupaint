mod gif;
use godot::classes::{
    AcceptDialog, Button, CheckBox, HBoxContainer, HttpRequest, INode, Image, ImageTexture, Label,
    Node, OptionButton, TextureRect, VBoxContainer,
};
use godot::prelude::*;

#[derive(GodotClass)]
#[class(base=Node)]
pub struct PaintApiImages {
    #[var]
    picture: Option<Gd<TextureRect>>,
    #[var]
    popup: Option<Gd<AcceptDialog>>,
    provider: Option<Gd<OptionButton>>,
    kind: Option<Gd<OptionButton>>,
    gif: Option<Gd<CheckBox>>,
    regen: Option<Gd<Button>>,
    label: Option<Gd<Label>>,
    request: Option<Gd<HttpRequest>>,
    image: Option<Gd<Image>>,
    decode: Option<std::thread::JoinHandle<gif::Decoded>>,
    animation: Option<gif::Gif>,
    dog_json: bool,
    base: Base<Node>,
}
#[godot_api]
impl INode for PaintApiImages {
    fn init(base: Base<Node>) -> Self {
        Self {
            picture: None,
            popup: None,
            provider: None,
            kind: None,
            gif: None,
            regen: None,
            label: None,
            request: None,
            image: None,
            decode: None,
            animation: None,
            dog_json: false,
            base,
        }
    }
    fn process(&mut self, delta: f64) {
        if self.decode.is_none() && self.animation.is_none() {
            return;
        }
        if !self
            .popup
            .as_ref()
            .is_some_and(|p| p.is_instance_valid() && p.is_visible())
        {
            self.clear();
            return;
        }
        let mut update = false;
        if self.decode.as_ref().is_some_and(|task| task.is_finished()) {
            let result = self
                .decode
                .take()
                .unwrap()
                .join()
                .unwrap_or(Err("Unable to decode GIF."));
            self.regen.as_mut().unwrap().set_disabled(false);
            match result {
                Ok(anim) => {
                    self.label.as_mut().unwrap().set_text(&format!(
                        "{} × {} · {} drawings · {:.2} s",
                        anim.width,
                        anim.height,
                        anim.delays.len(),
                        anim.delays.iter().sum::<usize>() as f64 / 100.
                    ));
                    self.animation = Some(anim);
                    self.enable(true);
                    update = true;
                }
                Err(msg) => self.label.as_mut().unwrap().set_text(msg),
            }
        }
        if let Some(a) = &mut self.animation {
            a.elapsed += delta * 100.;
            while a.elapsed >= a.delays[a.frame] as f64 {
                a.elapsed -= a.delays[a.frame] as f64;
                a.frame = (a.frame + 1) % a.delays.len();
                update = true;
            }
            if update {
                let stride = a.width * a.height * 4;
                let data =
                    PackedByteArray::from(&a.pixels[a.frame * stride..(a.frame + 1) * stride]);
                let image = Image::create_from_data(
                    a.width as i32,
                    a.height as i32,
                    false,
                    godot::classes::image::Format::RGBA8,
                    &data,
                )
                .unwrap();
                let texture = ImageTexture::create_from_image(&image).unwrap();
                self.picture
                    .as_mut()
                    .unwrap()
                    .set("texture", &texture.to_variant());
            }
        }
    }
}
#[godot_api]
impl PaintApiImages {
    #[func]
    fn open(&mut self, auto_fetch: bool) {
        let owner = self.to_gd();
        let ui = self.base().get_parent().unwrap();
        let mut host = ui.get_parent().unwrap();
        let mut body = VBoxContainer::new_alloc();
        let mut row = HBoxContainer::new_alloc();
        body.add_child(&row);
        let mut provider = OptionButton::new_alloc();
        provider.add_item("Cat");
        provider.add_item("Dog");
        row.add_child(&provider);
        provider.connect("item_selected", &owner.callable("provider_changed"));
        let mut kind = OptionButton::new_alloc();
        for item in ["xsmall", "small", "medium", "square"] {
            kind.add_item(item);
        }
        kind.select(3);
        row.add_child(&kind);
        let mut gif = CheckBox::new_alloc();
        gif.set_text("GIF");
        gif.connect("toggled", &kind.callable("set_disabled"));
        row.add_child(&gif);
        let mut regen = Button::new_alloc();
        regen.set_text("Regenerate");
        row.add_child(&regen);
        regen.connect("pressed", &owner.callable("fetch"));
        let mut picture = TextureRect::new_alloc();
        let height = self.base().get_tree().get_root().get_size().y as f32;
        picture.set_custom_minimum_size(Vector2::new(420., (height - 208.).clamp(64., 330.)));
        picture.set("expand_mode", &1i32.to_variant());
        picture.set("stretch_mode", &5i32.to_variant());
        body.add_child(&picture);
        let mut label = Label::new_alloc();
        label.set("horizontal_alignment", &1i32.to_variant());
        body.add_child(&label);
        let mut popup = host
            .call(
                "_dialog",
                &["API Image Window".to_variant(), body.to_variant()],
            )
            .to::<Gd<AcceptDialog>>();
        popup.set("ok_button_text", &"Add as layer".to_variant());
        popup.call("add_cancel_button", &["Close".to_variant()]);
        popup.connect("confirmed", &owner.callable("_insert"));
        popup.connect("canceled", &owner.callable("clear"));
        let mut request = HttpRequest::new_alloc();
        request.set("body_size_limit", &16777216i32.to_variant());
        request.set("timeout", &20.0f64.to_variant());
        popup.add_child(&request);
        request.connect("request_completed", &owner.callable("_received"));
        self.picture = Some(picture);
        self.popup = Some(popup);
        self.provider = Some(provider);
        self.kind = Some(kind);
        self.gif = Some(gif);
        self.regen = Some(regen);
        self.label = Some(label);
        self.request = Some(request);
        self.clear();
        self.enable(false);
        if auto_fetch {
            self.fetch();
        }
    }
    #[func]
    fn provider_changed(&mut self, i: i64) {
        self.gif.as_mut().unwrap().set_visible(i == 0);
        self.kind.as_mut().unwrap().set_visible(i == 0);
    }
    #[func]
    fn clear(&mut self) {
        self.image = None;
        self.animation = None;
        self.decode = None;
    }
    #[func]
    fn fetch(&mut self) {
        self.clear();
        self.picture
            .as_mut()
            .unwrap()
            .set("texture", &Variant::nil());
        self.enable(false);
        self.regen.as_mut().unwrap().set_disabled(true);
        self.label.as_mut().unwrap().set_text("Loading…");
        self.dog_json = self.provider.as_ref().unwrap().get_selected() == 1;
        let url = if self.dog_json {
            "https://dog.ceo/api/breeds/image/random".to_owned()
        } else if self.gif.as_ref().unwrap().is_pressed() {
            "https://cataas.com/cat/gif".to_owned()
        } else {
            format!(
                "https://cataas.com/cat?type={}",
                self.kind
                    .as_ref()
                    .unwrap()
                    .get_item_text(self.kind.as_ref().unwrap().get_selected())
            )
        };
        if !self.start(&url) {
            self.fail();
        }
    }
    #[func]
    fn _received(
        &mut self,
        result: i64,
        code: i64,
        _headers: PackedStringArray,
        body: PackedByteArray,
    ) {
        if result != 0 || code != 200 || body.is_empty() {
            self.fail();
            return;
        }
        if self.dog_json {
            self.dog_json = false;
            if let Ok(data) = serde_json::from_slice::<serde_json::Value>(body.as_slice()) {
                if let Some(url) = data.get("message").and_then(serde_json::Value::as_str) {
                    if url.starts_with("https://images.dog.ceo/") && self.start(url) {
                        return;
                    }
                }
            }
            self.fail();
            return;
        }
        let bytes = body.as_slice();
        let mut image = Image::new_gd();
        if bytes.starts_with(b"GIF") {
            let size = self
                .base()
                .get_parent()
                .unwrap()
                .call("dimensions", &[])
                .to::<Vector2i>();
            let data = bytes.to_vec();
            self.label.as_mut().unwrap().set_text("Decoding GIF…");
            self.decode = Some(std::thread::spawn(move || {
                gif::decode(data, size.x as usize, size.y as usize)
            }));
            return;
        } else {
            let method = if bytes[0] == 255 {
                "load_jpg_from_buffer"
            } else if bytes[0] == 137 {
                "load_png_from_buffer"
            } else {
                "load_webp_from_buffer"
            };
            image.call(method, &[body.to_variant()]);
        }
        if image.is_empty() {
            self.fail();
            return;
        }
        let texture = ImageTexture::create_from_image(&image).unwrap();
        self.picture
            .as_mut()
            .unwrap()
            .set("texture", &texture.to_variant());
        self.label.as_mut().unwrap().set_text(&format!(
            "{} × {}",
            image.get_width(),
            image.get_height()
        ));
        self.image = Some(image);
        self.enable(true);
        self.regen.as_mut().unwrap().set_disabled(false);
    }
    #[func]
    fn _insert(&mut self) {
        let mut ui = self.base().get_parent().unwrap();
        let mut canvas = ui
            .get_parent()
            .unwrap()
            .get_parent()
            .unwrap()
            .get_parent()
            .unwrap()
            .get_node_as::<Node>("%PaintCanvas");
        let mut doc = canvas.get("document").to::<Gd<godot::classes::Object>>();
        let size = ui.call("dimensions", &[]).to::<Vector2i>();
        canvas.call("finish_interaction", &[]);
        if let Some(a) = self.animation.take() {
            let mut d = doc.cast::<crate::paint_document::PaintDocument>();
            if d.bind_mut()
                .import_gif(a.width, a.height, &a.delays, &a.pixels)
            {
                ui.call("refresh", &[]);
            } else {
                let mut notice = AcceptDialog::new_alloc();
                notice.set_text(
                    "GIF does not fit. Try an earlier frame or lower FPS (600 frame limit).",
                );
                ui.add_child(&notice);
                let free = notice.callable("queue_free");
                notice.connect("confirmed", &free);
                notice.call("popup_centered", &[]);
            }
            return;
        }
        let Some(mut image) = self.image.take() else {
            return;
        };
        image.call("convert", &[5i32.to_variant()]);
        let k = 1.0f64
            .min(size.x as f64 / image.get_width() as f64)
            .min(size.y as f64 / image.get_height() as f64);
        let w = (image.get_width() as f64 * k).max(1.) as i32;
        let h = (image.get_height() as f64 * k).max(1.) as i32;
        image.call("resize", &[w.to_variant(), h.to_variant()]);
        let src = image.get_data();
        let mut pixels = vec![0u8; size.x as usize * size.y as usize * 4];
        let x = (size.x - w) / 2;
        let y = (size.y - h) / 2;
        for row in 0..h as usize {
            let from = row * w as usize * 4;
            let to = ((y as usize + row) * size.x as usize + x as usize) * 4;
            pixels[to..to + w as usize * 4]
                .copy_from_slice(&src.as_slice()[from..from + w as usize * 4]);
        }
        doc.call(
            "import_static_image",
            &[PackedByteArray::from(pixels.as_slice()).to_variant()],
        );
        ui.call("refresh", &[]);
    }
}
impl PaintApiImages {
    fn start(&mut self, url: &str) -> bool {
        self.request
            .as_mut()
            .unwrap()
            .call("request", &[url.to_variant()])
            .to::<i64>()
            == 0
    }
    fn enable(&mut self, on: bool) {
        let mut popup = self.popup.clone().unwrap();
        let mut button = popup.call("get_ok_button", &[]).to::<Gd<Button>>();
        button.set_disabled(!on);
    }
    fn fail(&mut self) {
        self.label
            .as_mut()
            .unwrap()
            .set_text("Image unavailable. Try regenerating.");
        self.regen.as_mut().unwrap().set_disabled(false);
    }
}
