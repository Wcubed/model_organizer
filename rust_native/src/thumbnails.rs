use godot::{prelude::*, tools::get_autoload_by_name};

/// Creates and stores thumbnails.
/// Meant to be auto-loaded.
#[derive(GodotClass)]
#[class(init, base=Node)]
pub struct Thumbnails {
    base: Base<Node>,
}

impl Thumbnails {
    pub fn singleton() -> Gd<Self> {
        get_autoload_by_name("ThumbnailsGlobal")
    }
}
