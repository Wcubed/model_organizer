use godot::{
    classes::{HFlowContainer, IPanelContainer, PanelContainer, ScrollContainer},
    prelude::*,
};

use crate::{connect_signals, library::Library, ui::model_card::ModelCard};

#[derive(GodotClass)]
#[class(init, base = PanelContainer)]
struct ModelList {
    base: Base<PanelContainer>,

    #[init(node = "%ScrollContainer")]
    scroll: OnReady<Gd<ScrollContainer>>,
    #[init(node = "%ModelContainer")]
    model_container: OnReady<Gd<HFlowContainer>>,
}

#[godot_api]
impl IPanelContainer for ModelList {
    fn ready(&mut self) {
        connect_signals!(self, [
            Library::singleton(), model_search_complete => Self::on_model_search_complete;
        ]);

        self.clear_models();
    }
}

impl ModelList {
    fn on_model_search_complete(&mut self) {
        self.clear_models();

        if let Ok(model_scene) = try_load::<PackedScene>("res://ui/model_card.tscn") {
            for model in Library::singleton().bind().get_search_result() {
                let mut new_card: Gd<ModelCard> = model_scene.instantiate_as();
                self.model_container.add_child(&new_card);

                new_card.bind_mut().set_model(model.clone());
            }
        }
    }

    fn clear_models(&mut self) {
        for mut child in self.model_container.get_children().iter_shared() {
            child.queue_free();
        }
        // Reset scroll view.
        self.scroll.set_v_scroll(0);
    }
}
