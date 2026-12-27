use std::thread::{self, JoinHandle};

use crossbeam::channel::{Receiver, Sender};
use godot::{classes::Os, prelude::*, tools::get_autoload_by_name};
use lexical_sort::natural_cmp;
use simsearch::Index;

use crate::{
    image_utils::ImageUtils,
    model::{self, Model, RenderOrientation, scan::ModelScanned},
    paths::{AbsolutePath, RelativePath},
};

pub const IGNORED_EXTENSIONS: &[&str] = &["zip", "rar", "moa", "md", "txt"];
pub const PRINTABLE_EXTENSIONS: &[&str] = &["stl", "obj", "3mf"];
pub const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp"];
pub const CONFIG_FILE_NAME: &str = "config.moa";

/// What counts as a word separator (as in, gets replaced with space) for the prupose of searching, and displaying names.
pub const WORD_SEPARATORS: &[char] = &['/', '\\', '_', '-', '+'];

/// Threshold between 0 and 1 above which a search result will be displayed.
pub const SEARCH_THRESHOLD: f64 = 0.6;

/// Library holding all the models.
/// Meant to be auto-loaded.
#[derive(GodotClass)]
#[class(base=Node)]
pub struct Library {
    base: Base<Node>,

    library_dir: Option<AbsolutePath>,
    /// Contains the models after the scan is done.
    models: Vec<Gd<Model>>,
    /// Search index based on model paths, indexes into `models`.
    search_index: Index<usize>,

    /// The selected model, if any.
    selected_model: Option<Gd<Model>>,
    /// The selected printable file, if any.
    selected_printable: Option<(AbsolutePath, String, RenderOrientation)>,

    scan_thread: Option<JoinHandle<Vec<ModelScanned>>>,
    progress_report: (Sender<ScanProgress>, Receiver<ScanProgress>),

    /// Result of a call to `search_models`.
    search_result: Vec<Gd<Model>>,

    /// If we want to "open folder and select file" on linux, we need to fall back to doing it manually.
    /// True if dolphin file manager is available on the system.
    dolphin_is_installed: bool,
}

#[godot_api]
impl INode for Library {
    fn init(base: Base<Node>) -> Self {
        Self {
            base,
            library_dir: None,
            models: vec![],
            search_index: Index::default(),
            selected_model: None,
            selected_printable: None,

            scan_thread: None,
            progress_report: crossbeam::channel::unbounded(),

            search_result: vec![],
            dolphin_is_installed: false,
        }
    }

    fn ready(&mut self) {
        let mut os = Os::singleton();
        if os.get_name() == "Linux" {
            let result = os.execute("dolphin", &array!["--v"].to_packed_array());
            self.dolphin_is_installed = result == 0;
        }
    }

    fn process(&mut self, _delta: f32) {
        // See if we are scanning, and update if so.
        self.maybe_join_scan();
    }
}

#[godot_api]
impl Library {
    #[signal]
    pub fn scan_started();

    #[signal]
    pub fn scan_complete();

    /// A call to `search_models` has completed.
    #[signal]
    pub fn model_search_complete();

    #[signal]
    pub fn model_selected(model: Gd<Model>);

    #[signal]
    pub fn printable_selection_changed();

    #[signal]
    pub fn library_dir_path_changed(new_path: String);
}

impl Library {
    pub fn singleton() -> Gd<Self> {
        get_autoload_by_name("LibraryGlobal")
    }

    pub fn get_library_dir(&self) -> &Option<AbsolutePath> {
        &self.library_dir
    }

    pub fn set_library_dir(&mut self, dir: AbsolutePath, from_config: bool) {
        self.library_dir = Some(dir.clone());

        if !from_config {
            // Save the config.
            self.signals()
                .library_dir_path_changed()
                .emit(dir.as_str().to_string());
        }
    }

    /// Returns a progress receiver for running scans.
    pub fn get_scan_progress(&self) -> Receiver<ScanProgress> {
        self.progress_report.1.clone()
    }

    pub fn get_model_count(&self) -> usize {
        self.models.len()
    }

    /// Returns the models found by the call to `search_models`.
    pub fn get_search_result(&self) -> &[Gd<Model>] {
        &self.search_result
    }

    /// Search the model list and returns matches in order of best-to-worst.
    /// Is case-insensitive.
    /// If the search string is empty: returns the entire list.
    pub fn search_models(&mut self, search_str: &str) {
        if search_str.is_empty() {
            self.search_result = self.models.clone();
            self.signals().model_search_complete().emit();
            return;
        }

        let results = self.search_index.search(search_str);

        self.search_result = results
            .iter()
            .filter(|hit| hit.score >= SEARCH_THRESHOLD)
            .filter_map(|hit| self.models.get(hit.id))
            .cloned()
            .collect();
        self.signals().model_search_complete().emit();
    }

    pub fn select_model(&mut self, model: Gd<Model>) {
        self.selected_model = Some(model.clone());

        self.signals().model_selected().emit(&model);
    }

    pub fn get_selected_model(&self) -> Option<&Gd<Model>> {
        self.selected_model.as_ref()
    }

    pub fn select_printable(
        &mut self,
        path: &AbsolutePath,
        name: &str,
        render_orientation: RenderOrientation,
    ) {
        self.selected_printable = Some((path.clone(), name.to_string(), render_orientation));
        self.signals().printable_selection_changed().emit();
    }

    pub fn get_selected_printable(&self) -> Option<&(AbsolutePath, String, RenderOrientation)> {
        self.selected_printable.as_ref()
    }

    /// Starts a scan, if there isn't one ongoing.
    pub fn scan(&mut self) {
        if self.scan_thread.is_some() {
            // A scan is running, or the result has not yet been collected.
            return;
        }
        let Some(library_dir) = self.library_dir.clone() else {
            return;
        };

        self.models.clear();
        self.selected_model = None;
        self.selected_printable = None;

        self.signals().scan_started().emit();
        let progress_sender = self.progress_report.0.clone();
        let thumbnail_requests = ImageUtils::singleton()
            .bind()
            .get_thumbnail_request_channel();

        self.scan_thread = Some(thread::spawn(|| {
            directory_scan_thread(library_dir, progress_sender, thumbnail_requests)
        }));
    }

    /// Call this while [`Self::is_scanning`] returns true.
    fn maybe_join_scan(&mut self) {
        if let Some(thread) = self.scan_thread.take_if(|thread| thread.is_finished()) {
            match thread.join() {
                Ok(scanned) => {
                    let mut search_index = Index::with_options(
                        simsearch::Options::new()
                            .case_sensitive(false)
                            // Don't limit the results.
                            .limit(usize::MAX)
                            // Count these characters as word separators for searching.
                            .separators(WORD_SEPARATORS.to_owned()),
                    );

                    self.models = scanned
                        .into_iter()
                        .map(|scan| scan.into_gd_model())
                        .enumerate()
                        .map(|(index, model)| {
                            search_index.insert(index, model.bind().path_in_library().as_str());
                            model
                        })
                        .collect();
                    self.search_index = search_index;
                }
                Err(error) => {
                    godot_error!("Scan thread failed with: {:?}", error);
                    self.models.clear();
                }
            }

            self.signals().scan_complete().emit();
        }
    }

    pub fn select_file_in_file_manager(&self, file: &AbsolutePath) {
        if self.dolphin_is_installed {
            // The window by default does not come to the foreground due to focus-stealing prevention.
            // To fix this, on dolphin:
            // - go to "more actions -> Configure special window settings..."
            // - Add "Focus stealing prevention": "Force", "None"
            // Now dolphin will come to the foreground when activated.
            Os::singleton().create_process(
                "dolphin",
                &array!["--select", file.as_str()].to_packed_array(),
            );
        } else {
            Os::singleton()
                .shell_show_in_file_manager_ex(file.as_str())
                .open_folder(false)
                .done();
        }
    }
}

/// Scans the given directory for models. Then passes the model paths to the model scanning thread.
fn directory_scan_thread(
    library_dir: AbsolutePath,
    progress: Sender<ScanProgress>,
    thumbnail_requests: Sender<AbsolutePath>,
) -> Vec<ModelScanned> {
    let (sender, receiver) = crossbeam::channel::unbounded();
    let thread_receiver = receiver.clone();

    let library_root = library_dir.clone();
    let model_progress = progress.clone();
    let thread_thumbnails = thumbnail_requests.clone();
    let model_thread = thread::spawn(move || {
        model_scan_thread(
            thread_receiver,
            library_root,
            model_progress,
            thread_thumbnails,
        )
    });

    scan_dir_for_models(&library_dir, &library_dir, &sender, &progress);
    // Notify the model threads that we are done.
    drop(sender);

    // Help the model threads out.
    let mut more_models = model_scan_thread(receiver, library_dir, progress, thumbnail_requests);

    let mut models = model_thread.join().expect("Thread should not fail");
    models.append(&mut more_models);
    models.sort_by(|a, b| natural_cmp(&a.name().to_lowercase(), &b.name().to_lowercase()));

    models
}

/// Recieves model paths from the directory scan thread, then scans the models.
fn model_scan_thread(
    model_receiver: Receiver<RelativePath>,
    library_root: AbsolutePath,
    progress: Sender<ScanProgress>,
    thumbnail_requests: Sender<AbsolutePath>,
) -> Vec<ModelScanned> {
    let mut models = vec![];

    while let Ok(path) = model_receiver.recv() {
        if let Some(model) = model::scan::scan(path, library_root.clone(), &thumbnail_requests) {
            models.push(model);
        }

        // We count the model as scanned regardless if it was valid or not. Otherwise the progress bar will not go to 100%.
        let _ = progress.send(ScanProgress::ScannedModel);
    }

    models
}

/// Scans the given directory recursively for models.
/// Adds any suspected model directories to the model queue.
fn scan_dir_for_models(
    dir: &AbsolutePath,
    library_root: &AbsolutePath,
    model_sender: &Sender<RelativePath>,
    progress: &Sender<ScanProgress>,
) {
    let Ok(read_dir) = dir.read_dir() else {
        return;
    };

    let mut subdirs = vec![];

    for entry in read_dir.filter_map(|entry| entry.ok()) {
        let path = entry.path();

        if path.is_dir() {
            subdirs.push(path);
        } else {
            if matches_extension(&path, IGNORED_EXTENSIONS) {
                // Ignored file.
                continue;
            }

            // Directory is a model directory.
            if let Ok(relative_dir) = dir.strip_prefix(library_root) {
                model_sender
                    .send(relative_dir)
                    .expect("Receivers should be waiting for us to disconnect.");
                let _ = progress.send(ScanProgress::FoundModel);
            }

            return;
        }
    }

    // No matching files. Check for "files" directory from thingyverse.
    if subdirs
        .iter()
        .find(|dir| dir.as_str().to_lowercase().ends_with("/files"))
        .is_some()
    {
        if let Ok(relative_dir) = dir.strip_prefix(library_root) {
            model_sender
                .send(relative_dir)
                .expect("Receivers should be waiting for us to disconnect.");
            let _ = progress.send(ScanProgress::FoundModel);
        }
        return;
    }

    // Directory is not a model directory, scan subdirectories.
    for subdir in subdirs {
        scan_dir_for_models(&subdir, library_root, model_sender, progress);
    }
}

/// Checks if the extension of the path is contained in the given list.
/// Expects the extensions list in lowercase, without the dot.
pub fn matches_extension(path: &AbsolutePath, extensions: &[&str]) -> bool {
    let Some(ext) = path.extension() else {
        return false;
    };

    extensions.contains(&ext.to_lowercase().as_str())
}

/// Checks if the extension of the path is contained in the given list.
/// Expects the extensions list in lowercase, without the dot.
pub fn matches_extension_relative(path: &RelativePath, extensions: &[&str]) -> bool {
    let Some(ext) = path.extension() else {
        return false;
    };

    extensions.contains(&ext.to_lowercase().as_str())
}

#[derive(Debug, Clone, Copy)]
pub enum ScanProgress {
    FoundModel,
    ScannedModel,
}
