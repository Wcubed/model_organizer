use godot::{
    classes::{Button, HFlowContainer, IPanelContainer, Label, PanelContainer, ScrollContainer},
    prelude::*,
};

use crate::{
    connect_signals, library::Library, model::RustModel, open_file_in_default_program,
    ui::printable_card::PrintableCard,
};

#[derive(GodotClass)]
#[class(init, base = PanelContainer)]
pub struct ModelInfoView {
    base: Base<PanelContainer>,

    model: Option<Gd<RustModel>>,

    #[init(node = "%Name")]
    name_label: OnReady<Gd<Label>>,
    #[init(node = "%Path")]
    path_label: OnReady<Gd<Label>>,
    #[init(node = "%OpenFolderButton")]
    open_folder_button: OnReady<Gd<Button>>,
    #[init(node = "%ScrollContainer")]
    scroll: OnReady<Gd<ScrollContainer>>,
    #[init(node = "%PrintableContainer")]
    printable_container: OnReady<Gd<HFlowContainer>>,

    #[init(load = "res://ui/printable_card.tscn")]
    printable_card_scene: OnReady<Gd<PackedScene>>,
}

#[godot_api]
impl IPanelContainer for ModelInfoView {
    fn ready(&mut self) {
        connect_signals!(self, [
            Library::singleton(), scan_complete => Self::clear_all;
            Library::singleton(), model_selected => Self::on_model_selected;
            self.open_folder_button, pressed => Self::on_open_folder_button_pressed;
        ]);

        // Clear the example text.
        self.clear_all();
    }
}

impl ModelInfoView {
    fn clear_all(&mut self) {
        self.model = None;

        self.name_label.set_text("");
        self.path_label.set_text("");
        self.scroll.set_v_scroll(0);

        for mut child in self.printable_container.get_children().iter_shared() {
            child.queue_free();
        }
    }

    fn on_model_selected(&mut self, model: Gd<RustModel>) {
        self.clear_all();

        self.model = Some(model.clone());

        let model_r = model.bind();

        self.name_label.set_text(model_r.name());
        self.path_label.set_text(model_r.path().as_str());

        for mut child in self.printable_container.get_children().iter_shared() {
            child.queue_free();
        }

        let model_path = model_r.absolute_path();

        for printable in model_r.printables() {
            let mut new_card: Gd<PrintableCard> = self.printable_card_scene.instantiate_as();
            self.printable_container.add_child(&new_card);

            new_card
                .bind_mut()
                .set_printable(printable.to_owned(), model_path.clone());
        }
    }

    fn on_open_folder_button_pressed(&mut self) {
        let Some(model) = &self.model else {
            return;
        };

        open_file_in_default_program(&model.bind().absolute_path());
    }
}
