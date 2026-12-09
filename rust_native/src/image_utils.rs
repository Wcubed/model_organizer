use std::collections::HashMap;

use godot::{
    classes::{Image, ImageTexture},
    global::Error,
    prelude::*,
    tools::get_autoload_by_name,
};

use crate::paths::AbsolutePath;

/// Creates and stores thumbnails.
/// Meant to be auto-loaded.
#[derive(GodotClass)]
#[class(init, base=Node)]
pub struct ImageUtils {
    base: Base<Node>,

    images: HashMap<AbsolutePath, Gd<ImageTexture>>,
}

impl ImageUtils {
    pub fn singleton() -> Gd<Self> {
        get_autoload_by_name("ImageUtilsGlobal")
    }

    /// Loads image from disk. And caches for the next load.
    pub fn load_and_cache_image(&mut self, path: &AbsolutePath) -> Option<Gd<ImageTexture>> {
        if let Some(image) = self.images.get(&path) {
            // TODO (2026-12-09): Reload if image on disk is newer?
            return Some(image.clone());
        }

        let mut image = Image::new_gd();
        let result = image.load(path.as_str());

        if result == Error::OK
            && let Some(icon) = ImageTexture::create_from_image(&image)
        {
            self.images.insert(path.to_owned(), icon.clone());

            Some(icon)
        } else {
            None
        }
    }
}
