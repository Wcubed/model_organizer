use std::collections::{BTreeMap, BTreeSet};

use camino::Utf8PathBuf;
use godot::{classes::ImageTexture, prelude::*};
use serde::{Deserialize, Serialize};

use crate::{
    image_utils::ImageUtils,
    library::CONFIG_FILE_NAME,
    paths::{AbsolutePath, RelativePath},
};

#[derive(GodotClass)]
#[class(base=Object, no_init)]
pub struct Model {
    base: Base<Object>,

    name: String,
    path_in_library: RelativePath,
    absolute_path: AbsolutePath,
    config: ModelConfig,
    cover_image_path: Option<AbsolutePath>,
    cover_image: Option<Gd<ImageTexture>>,

    /// Printables sorted by folder. Printables in the model root are listed under an empty folder path.
    printables: BTreeMap<RelativePath, Vec<Printable>>,
    misc_files: BTreeSet<RelativePath>,
}

#[godot_api]
impl Model {
    #[signal]
    pub fn cover_image_changed();

    #[func]
    fn set_default_orientation(&mut self, orientation: RenderOrientation) {
        // TODO (2026-10-11): Request re-rendering the printables.
        self.config.default_orientation = orientation;
        self.save_config();
    }
}

impl Model {
    pub fn set_cover_image_override(&mut self, path: AbsolutePath) {
        if let Ok(relative_path) = path.strip_prefix(&self.absolute_path) {
            self.config.cover_image_override = Some(Utf8PathBuf::from(relative_path.as_str()));
            self.save_config();

            let absolute_path = self.absolute_path.join(&relative_path);
            self.cover_image_path = Some(absolute_path.clone());

            // Load or queue the new image.
            if let Some(new_image) = ImageUtils::singleton().bind().get_thumbnail(&absolute_path) {
                self.cover_image = Some(new_image);
                self.signals().cover_image_changed().emit();
            } else {
                // Queue the new image to be loaded.
                self.cover_image = None;

                ImageUtils::singleton()
                    .bind()
                    .get_thumbnail_request_channel()
                    .send(absolute_path)
                    .expect("Channel always open when application is running");
            }
        }
    }

    fn save_config(&self) {
        self.config
            .save(&self.absolute_path.join_str(CONFIG_FILE_NAME));
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn path_in_library(&self) -> &RelativePath {
        &self.path_in_library
    }

    pub fn absolute_path(&self) -> &AbsolutePath {
        &self.absolute_path
    }

    pub fn printables(&self) -> &BTreeMap<RelativePath, Vec<Printable>> {
        &self.printables
    }

    pub fn cover_image(&self) -> &Option<Gd<ImageTexture>> {
        &self.cover_image
    }

    pub fn render_orientation(&self) -> RenderOrientation {
        self.config.default_orientation
    }

    /// Callback for when the image loader loads a thumnail.
    fn on_thumbnail_loaded(&mut self) {
        if self.cover_image.is_some() {
            return;
        }

        // Can we do better than checking for every single load-cycle?
        if let Some(path) = &self.cover_image_path
            && let Some(image) = ImageUtils::singleton().bind().get_thumbnail(path)
        {
            self.cover_image = Some(image);
            self.signals().cover_image_changed().emit();
        }
    }
}

#[derive(Debug, Eq, Clone)]
pub struct Printable {
    name: String,
    /// Path inside the model directory.
    path: RelativePath,
    /// Rendered image path inside the model directory.
    rendered_image_path: Option<RelativePath>,
}

impl Printable {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn path(&self) -> &RelativePath {
        &self.path
    }

    pub fn image_path(&self) -> &Option<RelativePath> {
        &self.rendered_image_path
    }
}

impl PartialEq for Printable {
    fn eq(&self, other: &Self) -> bool {
        self.path == other.path
    }
}

impl Ord for Printable {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.path.natural_cmp(&other.path)
    }
}

impl PartialOrd for Printable {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// Saved in a `.moa` file next to the model.
#[derive(Debug, Default, Serialize, Deserialize)]
struct ModelConfig {
    default_orientation: RenderOrientation,
    cover_image_override: Option<Utf8PathBuf>,
}

impl ModelConfig {
    fn load_or_default(path: &AbsolutePath) -> Self {
        let mut config: ModelConfig = std::fs::read_to_string(path.inner())
            .ok()
            .and_then(|contents| {
                // Change from the old format to the new.
                let replaced_contents = &contents
                    .replace(
                        "[main]\n\ndefault_orientation=0",
                        "default_orientation = \"Z\"",
                    )
                    .replace(
                        "[main]\n\ndefault_orientation=1",
                        "default_orientation = \"Y\"",
                    );
                toml::from_str(replaced_contents).ok()
            })
            .unwrap_or_default();
        if let Some(path) = &mut config.cover_image_override {
            if path.starts_with("/") {
                // The godot version of the stl viewer put prefix slashes in the paths.
                // But that would make us see it as an absolute path, instead of relative, so we remove it if we see it.
                *path = path
                    .strip_prefix("/")
                    .expect("Just checked, it has the prefix.")
                    .to_path_buf();
            } else if path.as_str() == "" {
                // An empty path counts as"not a path".
                config.cover_image_override = None;
            }
        }

        config
    }

    fn save(&self, path: &AbsolutePath) {
        let Ok(toml) = toml::to_string_pretty(self) else {
            godot_error!("Failed to convert config to toml");
            return;
        };
        let _ = std::fs::write(path.inner(), &toml).inspect_err(|err| {
            godot_error!("Failed to write config to file `{}`: {}", path.inner(), err)
        });
    }
}

#[derive(Debug, Default, Clone, Copy, GodotConvert, Var, Export, Serialize, Deserialize)]
#[godot(via = GString)]
pub enum RenderOrientation {
    #[default]
    Z,
    Y,
    X,
}

pub mod scan {
    use crossbeam::channel::Sender;
    use godot::prelude::*;
    use std::collections::{BTreeMap, BTreeSet};

    use camino::Utf8Path;

    use crate::{
        connect_signals,
        image_utils::ImageUtils,
        library::{
            CONFIG_FILE_NAME, IMAGE_EXTENSIONS, PRINTABLE_EXTENSIONS, WORD_SEPARATORS,
            matches_extension, matches_extension_relative,
        },
        model::{Model, ModelConfig, Printable},
        paths::{AbsolutePath, RelativePath},
    };

    /// Scan a given model directory.
    /// Returns `None` if there are no printables.
    ///
    /// Save to call in background thread.
    pub fn scan(
        relative_path: RelativePath,
        library_root: AbsolutePath,
        thumbnail_requests: &Sender<AbsolutePath>,
    ) -> Option<ModelScanned> {
        let start = ModelScanStart::new(relative_path, library_root);
        ModelScanned::new_scan(start, thumbnail_requests)
    }

    struct ModelScanStart {
        name: String,
        path: AbsolutePath,
        relative: RelativePath,
        config: ModelConfig,
    }

    impl ModelScanStart {
        fn new(relative_path: RelativePath, library_root: AbsolutePath) -> Self {
            let path = library_root.join(&relative_path);

            // The name of the model is the directory name (yes you get it by calling 'file_name'
            // event though it is technically the directory name.).
            let mut name = path.file_name().unwrap_or("no name").to_string();
            name = name.replace(WORD_SEPARATORS, " ");

            let config_path = path.join_str(CONFIG_FILE_NAME);
            let config = ModelConfig::load_or_default(&config_path);

            Self {
                name,
                path,
                relative: relative_path,
                config,
            }
        }
    }

    pub struct ModelScanned {
        info: ModelScanStart,
        /// Printables sorted by folder. Printables in the model root are listed under an empty folder path.
        printables: BTreeMap<RelativePath, Vec<Printable>>,
        misc_files: BTreeSet<RelativePath>,
        cover_image: Option<AbsolutePath>,
    }

    impl ModelScanned {
        /// Convert to something that can be passed around by godot.
        /// Must be called in main thread.
        pub fn into_gd_model(self) -> Gd<Model> {
            // It does not matter if we first connect the "image loaded" signal, or first get the already loaded images.
            // because this happens in the main thread, so no images can be loaded by the ImageUtils in-between.
            let cover_image = self
                .cover_image
                .as_ref()
                .and_then(|path| ImageUtils::singleton().bind().get_thumbnail(path));

            let model = Gd::from_init_fn(|base| Model {
                base,
                name: self.info.name,
                path_in_library: self.info.relative,
                absolute_path: self.info.path,
                config: self.info.config,
                cover_image_path: self.cover_image,
                cover_image,
                printables: self.printables,
                misc_files: self.misc_files,
            });

            connect_signals!(&model, [
                ImageUtils::singleton(), thumbnails_loaded => Model::on_thumbnail_loaded;
            ]);

            model
        }

        /// Name is available for sorting purposes.
        pub fn name(&self) -> &str {
            &self.info.name
        }

        /// Returns none if there are no printables.
        fn new_scan(
            info: ModelScanStart,
            thumbnail_requests: &Sender<AbsolutePath>,
        ) -> Option<Self> {
            let mut result = Self {
                info,
                printables: BTreeMap::new(),
                misc_files: BTreeSet::new(),
                cover_image: None,
            };

            result.scan_model_dir();

            if result.printables.is_empty() {
                // No printables. Does not count as a model.
                return None;
            }

            result.find_cover_image();

            if let Some(path) = &result.cover_image {
                thumbnail_requests
                    .send(path.clone())
                    .expect("Channel should be open as long as program runs");
            }

            Some(result)
        }

        fn scan_model_dir(&mut self) {
            let root_path = self.info.path.clone();
            self.scan_model_subdir(&root_path, &root_path);

            for list in self.printables.values_mut() {
                for printable in list {
                    // See if there is a render of this printable.
                    // TODO (2026-04-10): Encode the file extension in the render, so you can have an stl and 3mf with the same base name?
                    // TODO (2026-04-10): Migrate to that new system.

                    if printable.path().extension() == Some("3mf") {
                        // A 3mf file ususally includes its own render image.
                        printable.rendered_image_path = Some(printable.path().clone());
                    } else {
                        let render_path = printable.path.with_extension("png");

                        if self.misc_files.remove(&render_path) {
                            // Render file is present.
                            printable.rendered_image_path = Some(render_path);
                        }
                    }
                }
            }

            for list in self.printables.values_mut() {
                list.sort();
            }
        }

        fn scan_model_subdir(&mut self, dir: &AbsolutePath, root_model_dir: &AbsolutePath) {
            let Ok(read_dir) = dir.read_dir() else {
                return;
            };

            for entry in read_dir.filter_map(|entry| entry.ok()) {
                let path = entry.path();
                if path.is_dir() {
                    self.scan_model_subdir(&path, root_model_dir);
                } else {
                    let Ok(relative_path) = path.strip_prefix(root_model_dir) else {
                        continue;
                    };

                    if matches_extension(&path, PRINTABLE_EXTENSIONS) {
                        let parent = relative_path.parent().unwrap_or_else(|| {
                            RelativePath::new(Utf8Path::new("")).expect("Always a relative path")
                        });

                        // Printable file.
                        // Guard against broken thingyverse weirdness, where there are sometimes
                        // corrupted stl files in the images directory. Especially happens with files shared via torrents.
                        if parent.ends_with("images") {
                            // Likely not printable.
                            continue;
                        }

                        if relative_path.ends_with(CONFIG_FILE_NAME) {
                            // Do not list the config file.
                            continue;
                        }

                        let Some(file_name) = relative_path.file_name() else {
                            continue;
                        };

                        let printable = Printable {
                            name: file_name.to_string(),
                            path: relative_path,
                            rendered_image_path: None,
                        };

                        let list = self.printables.entry(parent).or_default();
                        list.push(printable);
                    } else {
                        // Not a printable file.
                        self.misc_files.insert(relative_path);
                    }
                }
            }
        }

        /// Selects a logical cover image. Is the override if configured,
        /// otherwise selects the first image it finds.
        fn find_cover_image(&mut self) {
            if let Some(selected_path) = &self.info.config.cover_image_override
                && let Ok(relative_path) = RelativePath::new(selected_path)
            {
                // User has selected an image.
                let path = self.info.path.join(&relative_path);

                if path.exists() {
                    self.cover_image = Some(path);
                    // Selected image exists.
                    return;
                }
            }

            // No selected image, or invalid image.
            // Check images that are not yet matched with printables.
            if let Some(cover_path) = self
                .misc_files
                .iter()
                .find(|path| matches_extension_relative(path, IMAGE_EXTENSIONS))
            {
                self.cover_image = Some(self.info.path.join(cover_path));
                return;
            }

            // No loose covers, check images matched with printables.
            let sorted_images: BTreeSet<&RelativePath> = self
                .printables
                .values()
                .flat_map(|list| list.iter())
                .filter_map(|printable| printable.rendered_image_path.as_ref())
                .collect();

            if let Some(cover_path) = sorted_images.first() {
                self.cover_image = Some(self.info.path.join(cover_path));
            }
        }
    }
}
