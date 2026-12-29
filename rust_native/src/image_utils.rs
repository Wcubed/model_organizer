use std::{
    collections::HashMap,
    sync::OnceLock,
    time::{Duration, Instant},
};

use camino::Utf8Path;
use crossbeam::channel::{Receiver, Sender};
use godot::{
    classes::{DirAccess, Image, ImageTexture, Os},
    global::Error,
    prelude::*,
    tools::get_autoload_by_name,
};

use crate::{paths::AbsolutePath, threemf::load_3mf_thumbnail};

/// Size of the generated thumbnails.
pub const THUMBNAIL_SIZE: i32 = 300;

static THUMNAIL_CACHE_DIR: OnceLock<AbsolutePath> = OnceLock::new();

/// Creates and stores thumbnails.
/// Meant to be auto-loaded.
#[derive(GodotClass)]
#[class(base=Node)]
pub struct ImageUtils {
    base: Base<Node>,

    image_cache: HashMap<AbsolutePath, Gd<ImageTexture>>,
    /// Channel for receiving thumbnail load requests from the model scan thread.
    thumbnail_requests: (Sender<AbsolutePath>, Receiver<AbsolutePath>),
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
            image_cache: HashMap::new(),
            thumbnail_requests: crossbeam::channel::unbounded(),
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

    fn process(&mut self, _delta: f32) {
        let mut loaded = false;

        let max_time = Duration::from_millis(10);
        let start = Instant::now();

        while let Ok(request_path) = self.thumbnail_requests.1.try_recv() {
            match self.load_and_cache_image_thumbnail(&request_path) {
                LoadResult::LoadFromDisk => loaded = true,
                LoadResult::Failure | LoadResult::AlreadyInCache => {
                    // Nothing happened. No need to emit the "loaded" signal.
                }
            };

            if Instant::now().duration_since(start) > max_time {
                // Done enough image processing for one frame.
                break;
            }
        }

        if loaded {
            self.signals().thumbnails_loaded().emit();
        }
    }
}

#[godot_api]
impl ImageUtils {
    /// One or more thumbnails got loaded.
    #[signal]
    pub fn thumbnails_loaded();
}

impl ImageUtils {
    pub fn singleton() -> Gd<Self> {
        get_autoload_by_name("ImageUtilsGlobal")
    }

    pub fn get_thumbnail_request_channel(&self) -> Sender<AbsolutePath> {
        self.thumbnail_requests.0.clone()
    }

    /// Returns a thumbnail if already loaded. Does nothing otherwise.
    pub fn get_thumbnail(&self, path: &AbsolutePath) -> Option<Gd<ImageTexture>> {
        self.image_cache.get(path).cloned()
    }

    /// Loads image thumbnail from disk. And caches for the next load.
    /// If there is not thumbnail, one is generated.
    /// Not save to call from a rust thread.
    ///
    /// Returns false if the image was already in the cache.
    fn load_and_cache_image_thumbnail(&mut self, image_path: &AbsolutePath) -> LoadResult {
        // Check the in-memory cache.
        if self.image_cache.contains_key(image_path) {
            // TODO (2026-12-09): Reload if image on disk is newer?
            return LoadResult::AlreadyInCache;
        }

        if let Some(thumbnail) = load_thumbnail_create_if_needed(image_path)
            && let Some(texture) = ImageTexture::create_from_image(&thumbnail)
        {
            self.image_cache
                .insert(image_path.to_owned(), texture.clone());
            LoadResult::LoadFromDisk
        } else {
            // Failure
            LoadResult::Failure
        }
    }

    /// The [`BackgroundRender`] calls this when a render is done.
    pub fn add_render_to_cache(&mut self, path: &AbsolutePath, render: Gd<ImageTexture>) {
        self.image_cache.insert(path.clone(), render);
    }
}

enum LoadResult {
    AlreadyInCache,
    LoadFromDisk,
    Failure,
}

fn get_cache_path_for_image(image_path: &AbsolutePath) -> AbsolutePath {
    let hash = blake3::hash(image_path.as_str().as_bytes()).to_hex();
    THUMNAIL_CACHE_DIR
        .get()
        .expect("Should have been initialized")
        .join_str(&hash)
        .with_extension("png")
}

/// Loads and creates a thumbnail from the given image/3mf if possible / needed.
/// This makes no godot calls and is save to call from a rust thread.
pub fn load_thumbnail_create_if_needed(image_path: &AbsolutePath) -> Option<Gd<Image>> {
    let cache_path = get_cache_path_for_image(image_path);
    let mut image = Image::new_gd();

    if cache_path.exists() {
        // Load from cache folder.
        // TODO (2026-12-09): Reload if image on disk is newer?
        if image.load(cache_path.as_str()) == Error::OK {
            Some(image)
        } else {
            None
        }
    } else {
        // No thumbnail in cache folder. Load and resize.
        if image_path.extension() == Some("3mf") {
            image = load_3mf_thumbnail(image_path).ok()?;
        } else {
            if image.load(image_path.as_str()) != Error::OK {
                return None;
            }
        }

        // TODO (2026-12-27): This aparently does not load certain webp files, as it gives the error "not a png".

        if image.get_height() > THUMBNAIL_SIZE || image.get_width() > THUMBNAIL_SIZE {
            // Image too big, scale down for thumbnail.
            let mut new_height = THUMBNAIL_SIZE;
            let mut new_width = THUMBNAIL_SIZE;

            if image.get_height() > image.get_width() {
                let new_scale = THUMBNAIL_SIZE as f32 / image.get_height() as f32;
                new_width = (image.get_width() as f32 * new_scale) as i32;
            } else {
                let new_scale = THUMBNAIL_SIZE as f32 / image.get_width() as f32;
                new_height = (image.get_height() as f32 * new_scale) as i32;
            }

            image.resize(new_width, new_height);

            image.save_png(cache_path.as_str());
        }

        Some(image)
    }
}
