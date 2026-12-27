# Godot application

project.godot selects the entry scene and application settings. nupaint.gdextension points to the compiled Rust library. minimal.tres holds shared styling and icon.svg is the application icon. Add shared control styles to the theme and keep local exceptions in scenes.

Run `godot --headless --path godot --script res://smoke.gd --quit-after 125` from the repository root. Check for TRANSFORM PASS and WARP PASS with no script errors. Add input assertions before quit() and await settle() after deferred UI updates.
