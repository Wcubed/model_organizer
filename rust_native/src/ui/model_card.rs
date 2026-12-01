use godot::{
    classes::{Button, IPanelContainer, Label, PanelContainer},
    prelude::*,
};

use crate::{connect_signals, model::RustModel, open_file_in_default_program};

#[derive(GodotClass)]
#[class(init, base = PanelContainer)]
pub struct ModelCard {
    base: Base<PanelContainer>,

    model: Option<Gd<RustModel>>,

    #[init(node = "%Name")]
    name: OnReady<Gd<Label>>,
    #[init(node = "%OpenButton")]
    open_button: OnReady<Gd<Button>>,
}

#[godot_api]
impl IPanelContainer for ModelCard {
    fn ready(&mut self) {
        connect_signals!(self, [
            self.open_button, pressed => Self::on_open_button_pressed;
        ]);
    }
}

impl ModelCard {
    pub fn set_model(&mut self, model: Gd<RustModel>) {
        self.name.set_text(model.bind().name());

        self.model = Some(model);
    }

    pub fn on_open_button_pressed(&mut self) {
        let Some(model) = &self.model else {
            return;
        };
        open_file_in_default_program(&model.bind().absolute_path());
    }
}
