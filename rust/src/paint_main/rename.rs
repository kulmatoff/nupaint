use super::*;

#[godot_api(secondary)]
impl PaintMain {
    pub(super) fn rename_editor(&self) -> Option<Gd<LineEdit>> {
        let list = self
            .base()
            .get_node_as::<godot::classes::VBoxContainer>("%Layers");
        let i = list.get_child_count() - 1 - self.rename_index?;
        if i < 0 || i >= list.get_child_count() {
            return None;
        }
        Some(list.get_child(i)?.get_node_as::<LineEdit>("Rename"))
    }

    #[func]
    pub(super) fn name_input(&mut self, event: Gd<InputEvent>, index: i32) {
        let Ok(button) = event.try_cast::<InputEventMouseButton>() else {
            return;
        };
        if button.get_button_index() != MouseButton::LEFT
            || !button.is_pressed()
            || !button.is_double_click()
        {
            return;
        }
        self.base_mut()
            .call_deferred("begin_rename", &[index.to_variant()]);
    }

    #[func]
    pub(super) fn begin_rename(&mut self, index: i32) {
        self.rename_index = Some(index);
        let Some(mut editor) = self.rename_editor() else {
            self.rename_index = None;
            return;
        };
        let row = editor.get_parent().unwrap();
        for i in 0..row.get_child_count() - 1 {
            row.get_child(i).unwrap().cast::<Control>().hide();
        }
        editor.set_text(&self.canvas().bind().document.bind().layer_name(index));
        editor.show();
        editor.grab_focus();
        editor.select_all();
    }

    pub(super) fn end_rename(&mut self, apply: bool) {
        let Some(mut editor) = self.rename_editor() else {
            self.rename_index = None;
            return;
        };
        let index = self.rename_index.take().unwrap();
        let row = editor.get_parent().unwrap();
        let text = editor.get_text().to_string();
        if apply && !text.trim().is_empty() {
            let mut document = self.canvas().bind().document.clone();
            document.bind_mut().rename_at(index, text.trim().to_owned());
            let mut button = row.get_node_as::<Button>("LayerName");
            button.set_text(&document.bind().layer_name(index));
            self.base_mut().call_deferred("refresh", &[]);
        }
        editor.hide();
        for i in 0..row.get_child_count() - 1 {
            row.get_child(i).unwrap().cast::<Control>().show();
        }
    }
}
