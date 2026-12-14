use std::collections::HashMap;

use camino::Utf8Path;
use godot::{
    classes::{DirAccess, Image, ImageTexture, Os},
    global::Error,
    prelude::*,
    tools::get_autoload_by_name,
};

use crate::paths::AbsolutePath;

/// Size of the generated thumbnails.
const THUMBNAIL_SIZE: usize = 300;

/// Creates and stores thumbnails.
/// Meant to be auto-loaded.
#[derive(GodotClass)]
#[class(base=Node)]
pub struct ImageUtils {
    base: Base<Node>,

    thumbnail_cache_dir: AbsolutePath,
    thumbnails: HashMap<AbsolutePath, Gd<ImageTexture>>,
}

#[godot_api]
impl INode for ImageUtils {
    fn init(base: Base<Node>) -> Self {
        let user_data_dir = Os::singleton().get_user_data_dir();
        let thumbnail_cache_dir = AbsolutePath::new(Utf8Path::new(&user_data_dir.to_string()))
            .expect("User data dir should be an absolute path")
            .join_str("cover_images");

        Self {
            base,
            thumbnail_cache_dir,
            thumbnails: HashMap::new(),
        }
    }

    fn ready(&mut self) {
        // Make sure the cache dir exists.
        DirAccess::make_dir_recursive_absolute(self.thumbnail_cache_dir.as_str());
    }
}

impl ImageUtils {
    pub fn singleton() -> Gd<Self> {
        get_autoload_by_name("ImageUtilsGlobal")
    }

    /// Loads image from disk. And caches for the next load.
    pub fn load_and_cache_image(&mut self, path: &AbsolutePath) -> Option<Gd<ImageTexture>> {
        // Check the in-memory cache.
        if let Some(image) = self.thumbnails.get(path) {
            // TODO (2026-12-09): Reload if image on disk is newer?
            return Some(image.clone());
        }

        // Check the thumbnail cache.
        let hash = blake3::hash(path.as_str().as_bytes()).to_hex();
        let cache_path = self
            .thumbnail_cache_dir
            .join_str(&hash)
            .with_extension("png");

        if cache_path.exists() {
            // TODO (2026-12-09): Recreate thumbnail if original file is newer?
            let mut image = Image::new_gd();
            let result = image.load(path.as_str());

            if result == Error::OK
                && let Some(texture) = ImageTexture::create_from_image(&image)
            {
                // Cached thumbnail is ok.
                self.thumbnails.insert(path.to_owned(), texture.clone());
                return Some(texture);
            }
        }

        // Nothing cached, or cached thumbnail not ok. Load original.
        let mut image = Image::new_gd();
        let result = image.load(path.as_str());

        if result == Error::OK {
            // Create thumbnail.
            fit_image_proportional(&mut image);
            // Save thumbnail in the cache for next time.
            image.save_png(cache_path.as_str());

            if let Some(texture) = ImageTexture::create_from_image(&image) {
                self.thumbnails.insert(path.to_owned(), texture.clone());

                return Some(texture);
            }
        }

        // Failure.
        None
    }
}

/// Scales the given image to fit into the THUMBNAIL_SIZE.
fn fit_image_proportional(image: &mut Image) {
    let mut new_height = THUMBNAIL_SIZE as i32;
    let mut new_width = THUMBNAIL_SIZE as i32;

    if image.get_height() > image.get_width() {
        // Fit height
        let scale = THUMBNAIL_SIZE as f32 / image.get_height() as f32;
        new_width = (image.get_width() as f32 * scale) as i32;
    } else {
        // Fit width
        let scale = THUMBNAIL_SIZE as f32 / image.get_width() as f32;
        new_height = (image.get_height() as f32 * scale) as i32;
    }

    image.resize(new_width, new_height);
}
