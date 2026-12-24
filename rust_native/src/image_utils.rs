use std::{collections::HashMap, sync::OnceLock};

use anyhow::Result;
use camino::Utf8Path;
use godot::{
    classes::{DirAccess, Image, ImageTexture, Os, image::Format},
    global::Error,
    prelude::*,
    tools::get_autoload_by_name,
};
use image::{DynamicImage, ImageReader, imageops::FilterType};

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
}

fn get_cache_path_for_image(image_path: &AbsolutePath) -> AbsolutePath {
    let hash = blake3::hash(image_path.as_str().as_bytes()).to_hex();
    THUMNAIL_CACHE_DIR
        .get()
        .expect("Should have been initialized")
        .join_str(&hash)
        .with_extension("png")
}

/// Load image thumbnail from disk. Generates it if it doesn't exist yet.
/// Can only read images, not 3mf files.
/// Save to call from rust thread.
pub fn load_image_thumbnail(image_path: &AbsolutePath) -> Result<DynamicImage> {
    let thumbnail_path = get_cache_path_for_image(image_path);
    // TODO (2026-12-14): Check if original file is newer?
    let thumbnail_exists = thumbnail_path.exists();

    // No thumbnail yet.
    let mut image = ImageReader::open(
        if thumbnail_exists {
            &thumbnail_path
        } else {
            image_path
        }
        .as_str(),
    )?
    .decode()?;

    if !thumbnail_exists {
        // Create and cache the thumbnail.
        image = image.resize(THUMBNAIL_SIZE, THUMBNAIL_SIZE, FilterType::Triangle);
        image.save(thumbnail_path.as_str())?;
    }

    Ok(image)
}

/// Not save to call in background thread.
pub fn dynamic_image_to_gd_texture(image: DynamicImage) -> Option<Gd<ImageTexture>> {
    // TODO (2026-12-24): There is a lot of copying going around here. Can we do it without?
    let image_format = match image {
        DynamicImage::ImageLuma8(_) => Format::L8,
        DynamicImage::ImageLumaA8(_) => Format::LA8,
        DynamicImage::ImageRgb8(_) => Format::RGB8,
        DynamicImage::ImageRgba8(_) => Format::RGBA8,
        DynamicImage::ImageLuma16(_) => return None,
        DynamicImage::ImageLumaA16(_) => return None,
        DynamicImage::ImageRgb16(_) => Format::RGB16,
        DynamicImage::ImageRgba16(_) => Format::RGBA16,
        DynamicImage::ImageRgb32F(_) => Format::RGBF,
        DynamicImage::ImageRgba32F(_) => Format::RGBAF,
        _ => return None,
    };

    let bytes = PackedByteArray::from(image.as_bytes());

    let image = Image::create_from_data(
        image.width() as i32,
        image.height() as i32,
        false,
        image_format,
        &bytes,
    )?;

    ImageTexture::create_from_image(&image)
}
