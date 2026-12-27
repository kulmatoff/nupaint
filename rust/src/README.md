# Component map

lib.rs loads the extension. paint_main coordinates UI, paint_canvas handles interaction, paint_document owns layers and history, paint_surface handles pixels and stroke applies dabs. Each directory has its own guide. fill_preview.rs caches source rows and compares colors for interactive fill. lab_color.rs implements conversions and palette generation. lab_picker controls color UI and drag_field.rs provides draggable numeric inputs. color.rs is legacy.

For a standalone tool assign an unused persistent ID in tools.rs, update valid(), add a BUTTONS tuple with ID, unique scene name, key and Shift flag, then add the matching node in main.tscn. Route input in paint_canvas/pointer.rs. For flyout tools update toolbar.rs and the relevant selection or warp range without reassigning saved IDs. Test shortcuts and project round trips.
