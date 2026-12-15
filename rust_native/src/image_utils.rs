use std::{collections::HashMap, sync::OnceLock};

use anyhow::Result;
use camino::Utf8Path;
use godot::{
    classes::{DirAccess, Image, ImageTexture, Os},
    global::Error,
    prelude::*,
    tools::get_autoload_by_name,
};
use image::{ImageReader, imageops::FilterType};

use crate::{paths::AbsolutePath, threemf::load_3mf_thumbnail};

/// Size of the generated thumbnails.
const THUMBNAIL_SIZE: u32 = 300;

static THUMNAIL_CACHE_DIR: OnceLock<AbsolutePath> = OnceLock::new();

/// Creates and stores thumbnails.
/// Meant to be auto-loaded.
#[derive(GodotClass)]
#[class(base=Node)]
pub struct ImageUtils {
    base: Base<Node>,

    thumbnails: HashMap<AbsolutePath, Gd<ImageTexture>>,
}

#[godot_api]
impl INode for ImageUtils {
    fn init(base: Base<Node>) -> Self {
        let user_data_dir = Os::singleton().get_user_data_dir();
        let thumbnail_cache_dir = AbsolutePath::new(Utf8Path::new(&user_data_dir.to_string()))
            .expect("User data dir should be an absolute path")
            .join_str("cover_images");

        THUMNAIL_CACHE_DIR.get_or_init(|| thumbnail_cache_dir);

        Self {
            base,
            thumbnails: HashMap::new(),
        }
    }

    fn ready(&mut self) {
        // Make sure the cache dir exists.
        DirAccess::make_dir_recursive_absolute(
            THUMNAIL_CACHE_DIR
                .get()
                .expect("Should have been initialized")
                .as_str(),
        );
    }
}

impl ImageUtils {
    pub fn singleton() -> Gd<Self> {
        get_autoload_by_name("ImageUtilsGlobal")
    }

    /// Loads image thumbnail from disk. And caches for the next load.
    /// Not save to call from a rust thread.
    pub fn load_and_cache_image_thumbnail(
        &mut self,
        image_path: &AbsolutePath,
    ) -> Option<Gd<ImageTexture>> {
        // Check the in-memory cache.
        if let Some(image) = self.thumbnails.get(image_path) {
            // TODO (2026-12-09): Reload if image on disk is newer?
            return Some(image.clone());
        }

        if create_thumbnail_if_needed(image_path).is_err() {
            // Thumbnail failure.
            return None;
        }

        let mut image = Image::new_gd();
        let result = image.load(get_cache_path_for_image(image_path).as_str());

        if result == Error::OK
            && let Some(texture) = ImageTexture::create_from_image(&image)
        {
            // Cached thumbnail is ok.
            self.thumbnails
                .insert(image_path.to_owned(), texture.clone());
            return Some(texture);
        }

        // Failure.
        None
    }
}

fn get_cache_path_for_image(image_path: &AbsolutePath) -> AbsolutePath {
    let hash = blake3::hash(image_path.as_str().as_bytes()).to_hex();
    THUMNAIL_CACHE_DIR
        .get()
        .expect("Should have been initialized")
        .join_str(&hash)
        .with_extension("png")
}

/// Creates a thumbnail from the given image if possible / needed.
/// This makes no godot calls and is save to call from a rust thread.
pub fn create_thumbnail_if_needed(image_path: &AbsolutePath) -> Result<()> {
    let cache_path = get_cache_path_for_image(image_path);

    if cache_path.exists() {
        // TODO (2026-12-14): Check if original file is newer?
        // Nothing to do.
        return Ok(());
    }

    let mut image = if image_path.extension() == Some("3mf") {
        // 3mf files usually include thumbnail images.
        load_3mf_thumbnail(image_path)?
    } else {
        ImageReader::open(image_path.as_str())?.decode()?
    };

    image = image.resize(THUMBNAIL_SIZE, THUMBNAIL_SIZE, FilterType::Triangle);
    image.save(cache_path.as_str())?;

    Ok(())
}
