# Native extension

Cargo.toml defines the library and dependencies. lib.rs under src registers the extension. Run `cargo fmt --all`, `cargo test` and `cargo build` here. Restart Godot after rebuilding. For a new internal component add a module declaration in its parent and keep pure algorithms testable without a Godot instance.
