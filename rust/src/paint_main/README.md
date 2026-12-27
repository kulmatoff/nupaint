# Application UI

setup wires nodes and menu IDs, shortcuts dispatches input, toolbar manages tool groups and icons draws symbols. workspace parks projects and history and tracks saved state. files handles dialogs and drops. new_file handles presets. sidebar builds rows, rename edits names and layer_actions handles layer commands.

Add a layer command with an unused menu ID in setup, implement its handler in layer_actions and reuse it from shortcuts. For a Godot callback use #[func] inside a #[godot_api(secondary)] implementation of PaintMain. Refresh rows after document changes.
