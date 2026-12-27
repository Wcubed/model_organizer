use godot::{
    classes::{Button, IPanelContainer, Label, PanelContainer, StyleBox, object::ConnectFlags},
    prelude::*,
    signal::ConnectHandle,
};

use crate::{connect_signals, library::Library, model::Model, open_file_in_default_program};

#[derive(GodotClass)]
#[class(init, base = PanelContainer)]
pub struct ModelCard {
    base: Base<PanelContainer>,

    model: Option<Gd<Model>>,
    image_change_signal: Option<ConnectHandle>,

    #[init(node = "%Name")]
    name: OnReady<Gd<Label>>,
    #[init(node = "%OpenButton")]
    open_button: OnReady<Gd<Button>>,
    #[init(node = "%CoverImage")]
    image: OnReady<Gd<Button>>,

    #[init(load = "res://ui/assets/card_panel.tres")]
    unselected_panel: OnReady<Gd<StyleBox>>,
    #[init(load = "res://ui/assets/card_panel_highlight.tres")]
    selected_panel: OnReady<Gd<StyleBox>>,
}

#[godot_api]
impl IPanelContainer for ModelCard {
    fn ready(&mut self) {
        connect_signals!(self, [
            self.open_button, pressed => Self::on_open_button_pressed;
            self.image, pressed => Self::on_image_pressed;
            Library::singleton(), model_selected => Self::on_model_selection_changed;
            self.base(), mouse_entered => Self::on_mouse_entered;
            self.base(), mouse_exited => Self::on_mouse_exited;
        ]);

        self.on_mouse_exited();
    }
}

impl ModelCard {
    /// Call this after creating the panel, and whenever the displayed nodes change.
    pub fn set_model(&mut self, model: Gd<Model>) {
        if let Some(previous) = self.image_change_signal.take() {
            {
                if previous.is_connected() {
                    previous.disconnect();
                }
            }
        }

        self.name.set_text(model.bind().name());
        self.name
            .set_tooltip_text(model.bind().path_in_library().as_str());

        // Get the relevant image.
        if let Some(image) = model.bind().cover_image() {
            self.image.set_button_icon(&image);
        } else {
            self.image.set_button_icon(Gd::null_arg());
        }

        self.image_change_signal = Some(
            model
                .signals()
                .cover_image_changed()
                .builder()
                .flags(ConnectFlags::DEFERRED)
                .connect_other_mut(self, Self::on_model_cover_image_changed),
        );
        self.model = Some(model);

        // Check if we need to be selected.
        let lib_model = Library::singleton().bind().get_selected_model().cloned();
        if let Some(lib_model) = lib_model {
            self.on_model_selection_changed(lib_model);
        }
    }

    fn on_open_button_pressed(&mut self) {
        let Some(model) = &self.model else {
            return;
        };
        open_file_in_default_program(model.bind().absolute_path());
    }

    fn on_image_pressed(&mut self) {
        let Some(model) = &self.model else {
            return;
        };
        Library::singleton().bind_mut().select_model(model.clone());
    }

    fn on_model_selection_changed(&mut self, model: Gd<Model>) {
        let Some(own_model) = &self.model else {
            return;
        };

        let new_panel = if own_model.bind().path_in_library() == model.bind().path_in_library() {
            self.selected_panel.clone()
        } else {
            self.unselected_panel.clone()
        };

        self.base_mut()
            .add_theme_stylebox_override("panel", &new_panel);
    }

    fn on_mouse_entered(&mut self) {
        self.open_button.show();
    }

    fn on_mouse_exited(&mut self) {
        self.open_button.hide();
    }

    fn on_model_cover_image_changed(&mut self) {
        if let Some(model) = &self.model
            && let Some(image) = model.bind().cover_image()
        {
            self.image.set_button_icon(&image);
        } else {
            self.image.set_button_icon(Gd::null_arg());
        }
    }
}
