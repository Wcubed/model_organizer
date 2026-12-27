use godot::{
    classes::{HFlowContainer, IPanelContainer, PanelContainer, ScrollContainer},
    prelude::*,
};
use itertools::{EitherOrBoth, Itertools};

use crate::{connect_signals, library::Library, ui::model_card::ModelCard};

#[derive(GodotClass)]
#[class(init, base = PanelContainer)]
struct ModelList {
    base: Base<PanelContainer>,

    #[init(node = "%ScrollContainer")]
    scroll: OnReady<Gd<ScrollContainer>>,
    #[init(node = "%ModelContainer")]
    model_container: OnReady<Gd<HFlowContainer>>,
    /// List of model cards. So we don't need to go iterate over the
    /// children of the model container and upcast.
    model_cards: Vec<Gd<ModelCard>>,

    #[init(load = "res://ui/model_card.tscn")]
    model_card_scene: OnReady<Gd<PackedScene>>,
}

#[godot_api]
impl IPanelContainer for ModelList {
    fn ready(&mut self) {
        connect_signals!(self, [
            Library::singleton(), scan_complete => Self::on_scan_complete;
            Library::singleton(), model_search_complete => Self::on_model_search_complete;
        ]);

        self.clear_models();
    }
}

impl ModelList {
    fn on_scan_complete(&mut self) {
        // Make sure we have enough cards.
        let current_card_count = self.model_container.get_child_count();
        let mut difference =
            current_card_count - Library::singleton().bind().get_model_count() as i32;

        while difference < 0 {
            // Add a new card.
            let new_card: Gd<ModelCard> = self.model_card_scene.instantiate_as();
            self.model_container.add_child(&new_card);
            self.model_cards.push(new_card);
            difference += 1;
        }

        // The cards should get assigned their models by the call to `on_model_search_complete`.
    }

    fn on_model_search_complete(&mut self) {
        for next in self
            .model_cards
            .iter_mut()
            .zip_longest(Library::singleton().bind().get_search_result())
        {
            match next {
                EitherOrBoth::Both(card, model) => {
                    card.show();
                    card.bind_mut().set_model(model.clone());
                }
                EitherOrBoth::Left(card) => {
                    card.hide();
                }
                EitherOrBoth::Right(_model) => {
                    // There are always more or equal cards than models.
                    godot_error!("More models than cards?");
                }
            }
        }
    }

    fn clear_models(&mut self) {
        for mut child in self.model_container.get_children().iter_shared() {
            self.model_container.remove_child(&child);
            child.queue_free();
        }
        // Reset scroll view.
        self.scroll.set_v_scroll(0);

        self.model_cards.clear();
    }
}
