use std::collections::VecDeque;

use godot::{
    classes::{
        ImageTexture, ResourceLoader, SubViewport, resource_loader::ThreadLoadStatus,
        sub_viewport::UpdateMode,
    },
    prelude::*,
    tools::get_autoload_by_name,
};

use crate::{
    connect_signals,
    image_utils::{ImageUtils, THUMBNAIL_SIZE},
    library::Library,
    model::RenderOrientation,
    paths::AbsolutePath,
    ui::model_renderer::ModelRenderer,
};

/// Library holding all the models.
/// Meant to be auto-loaded.
#[derive(GodotClass)]
#[class(base=Node, init)]
pub struct BackgroundRender {
    base: Base<Node>,

    #[init(node = "%SubViewport")]
    viewport: OnReady<Gd<SubViewport>>,
    #[init(node = "%ModelRender")]
    renderer: OnReady<Gd<ModelRenderer>>,

    /// Files to render. The first one is the file being loaded.
    render_queue: VecDeque<(AbsolutePath, RenderOrientation)>,
    /// Rendering takes a frame. This is the file that got rendered last frame.
    render_done: Option<AbsolutePath>,
}

#[godot_api]
impl INode for BackgroundRender {
    fn ready(&mut self) {
        connect_signals!(self, [Library::singleton(), scan_started => Self::on_scan_started;]);

        self.viewport.set_size(Vector2i {
            x: THUMBNAIL_SIZE,
            y: THUMBNAIL_SIZE,
        });
    }

    fn process(&mut self, _delta: f32) {
        if let Some(done_path) = self.render_done.take() {
            if let Some(texture) = self.viewport.get_texture()
                && let Some(image) = texture.get_image()
                && let Some(image_texture) = ImageTexture::create_from_image(&image)
            {
                // Save the new render.
                let render_path = done_path.with_extension("png");
                image.save_png(render_path.as_str());

                ImageUtils::singleton()
                    .bind_mut()
                    .add_render_to_cache(&render_path, image_texture);
            }

            self.renderer.bind_mut().remove_model();
            self.signals().render_complete().emit();
        }

        if let Some((next_path, orientation)) = self.render_queue.front().cloned() {
            let status = ResourceLoader::singleton().load_threaded_get_status(next_path.as_str());

            match status {
                ThreadLoadStatus::INVALID_RESOURCE => {
                    // Load hasn't been started.
                    start_file_load(&next_path);
                }
                ThreadLoadStatus::LOADED => {
                    // Load done. Start the render.
                    if let Some(mesh) = ResourceLoader::singleton()
                        .load_threaded_get(next_path.as_str())
                        .and_then(|resource| resource.try_cast().ok())
                    {
                        self.renderer.bind_mut().show_model(mesh, orientation);
                        self.viewport.set_update_mode(UpdateMode::ONCE);
                    }

                    self.render_done = self.render_queue.pop_front().map(|(path, _)| path);
                    self.signals().render_queue_changed().emit();
                    start_file_load(&next_path);
                }
                ThreadLoadStatus::FAILED => {
                    // Bad file.
                    self.render_queue.pop_front();
                    start_file_load(&next_path);
                }
                ThreadLoadStatus::IN_PROGRESS => {
                    // In progress. Nothing to do
                }
                _ => {
                    // Invalid state. Nothing to do.
                }
            }
        }
    }
}

#[godot_api]
impl BackgroundRender {
    /// Signal to be used by a render queue display.
    #[signal]
    pub fn render_queue_changed();

    /// When this signal is emitted, the rendered image is saved to disk
    /// and can be retrieved from the [`ImageUtils`] cache.
    #[signal]
    pub fn render_complete();
}

impl BackgroundRender {
    pub fn singleton() -> Gd<Self> {
        get_autoload_by_name("BackgroundRenderGlobal")
    }

    pub fn queue_render(&mut self, printable_path: &AbsolutePath, orientation: RenderOrientation) {
        self.render_queue
            .push_back((printable_path.clone(), orientation));
        self.signals().render_queue_changed().emit();
    }

    pub fn render_queue_len(&self) -> usize {
        self.render_queue.len()
    }

    fn on_scan_started(&mut self) {
        // Library is being scanned, rendering old stuff doesn't make sense.
        self.render_queue.clear();
        self.renderer.bind_mut().remove_model();
        self.signals().render_queue_changed().emit();
    }
}

fn start_file_load(path: &AbsolutePath) {
    ResourceLoader::singleton().load_threaded_request(path.as_str());
}
