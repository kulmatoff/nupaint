# Scene wiring

main.tscn owns the canvas, floating panels, menus and dialogs. lab_picker.tscn owns the color controls. Layer rows are built in Rust by paint_main/sidebar.rs.

To add a button, give it a unique scene name, enable Access as Unique Name and connect it once in paint_main/setup.rs using its %Name. For a tool use tools.rs BUTTONS instead. Keep decorative overlays mouse transparent so canvas drags pass through.
