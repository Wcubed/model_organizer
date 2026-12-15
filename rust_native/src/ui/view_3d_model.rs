use godot::{
    classes::{
        ArrayMesh, Button, IPanelContainer, Label, PanelContainer, ResourceLoader, Timer,
        resource_loader::ThreadLoadStatus,
    },
    prelude::*,
};

use crate::{
    connect_signals,
    library::{Library, WORD_SEPARATORS},
    model::RenderOrientation,
    open_file_in_default_program,
    paths::AbsolutePath,
    ui::model_renderer::ModelRenderer,
};

#[derive(GodotClass)]
#[class(init, base = PanelContainer)]
pub struct View3dModel {
    base: Base<PanelContainer>,

    mesh_path: Option<AbsolutePath>,
    loading: bool,
    mesh_orientation: RenderOrientation,

    #[init(node = "%Title")]
    title: OnReady<Gd<Label>>,
    #[init(node = "%OpenExternalButton")]
    open_external: OnReady<Gd<Button>>,
    #[init(node = "%CloseButton")]
    close_button: OnReady<Gd<Button>>,
    #[init(node = "%ModelRender")]
    renderer: OnReady<Gd<ModelRenderer>>,
    #[init(node = "%LoadingPanel")]
    loading_panel: OnReady<Gd<PanelContainer>>,
    #[init(node = "%LoadingShowTimer")]
    loading_timer: OnReady<Gd<Timer>>,
    #[init(node = "%FailedPanel")]
    failed_panel: OnReady<Gd<PanelContainer>>,
}

#[godot_api]
impl IPanelContainer for View3dModel {
    fn ready(&mut self) {
        connect_signals!(self, [
            self.close_button, pressed => Self::on_close_button_pressed;
            self.open_external, pressed => Self::on_external_button_pressed;
            self.loading_timer, timeout => Self::on_show_loading_timer_timeout;
            // On a (re)scan it makes sense for the 3d view to close.
            Library::singleton(), scan_started => Self::close;
            Library::singleton(), printable_selection_changed => Self::on_printable_selection_changed;
        ]);
    }

    fn process(&mut self, _delta: f32) {
        if self.loading
            && let Some(path) = &self.mesh_path
        {
            let status = ResourceLoader::singleton().load_threaded_get_status(path.as_str());

            match status {
                ThreadLoadStatus::INVALID_RESOURCE | ThreadLoadStatus::FAILED => {
                    self.renderer.bind_mut().remove_model();
                    self.loading_panel.hide();
                    self.loading_timer.stop();
                    self.failed_panel.show();
                    self.loading = false;
                }
                ThreadLoadStatus::LOADED => {
                    if let Some(resource) =
                        ResourceLoader::singleton().load_threaded_get(path.as_str())
                        && let Ok(mesh) = resource.try_cast::<ArrayMesh>()
                    {
                        self.renderer
                            .bind_mut()
                            .show_model(mesh, self.mesh_orientation);

                        self.loading_panel.hide();
                        self.loading_timer.stop();
                        self.failed_panel.hide();
                        self.loading = false;
                    }
                }
                _ => {
                    // Load ongoing, nothing to do.
                }
            }
        }
    }
}

impl View3dModel {
    fn show_3d_file(&mut self, path: &AbsolutePath, name: &str, orientation: RenderOrientation) {
        // It is annoying to have the loading panel flicker in and out
        // when we already have a 3d model visible, in that case we make it appear only after the timer runs out.
        if self.mesh_path.is_some() {
            self.loading_timer.start();
        } else {
            self.loading_panel.show();
        }

        self.failed_panel.hide();
        self.mesh_path = Some(path.clone());
        self.mesh_orientation = orientation;
        self.loading = true;
        self.title.set_text(name);

        ResourceLoader::singleton().load_threaded_request(path.as_str());

        self.base_mut().show();
    }

    fn close(&mut self) {
        self.mesh_path = None;
        self.loading = false;
        self.title.set_text("");
        self.renderer.bind_mut().remove_model();
        self.base_mut().hide();
    }

    fn on_printable_selection_changed(&mut self) {
        if let Some((path, name, orientation)) =
            Library::singleton().bind().get_selected_printable()
        {
            self.show_3d_file(path, name, *orientation);
        }
    }

    fn on_close_button_pressed(&mut self) {
        self.close();
    }

    fn on_external_button_pressed(&mut self) {
        if let Some(path) = &self.mesh_path {
            open_file_in_default_program(path);
        }
    }

    fn on_show_loading_timer_timeout(&mut self) {
        self.loading_panel.show();
    }
}
