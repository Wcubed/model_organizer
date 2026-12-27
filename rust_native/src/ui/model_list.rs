use std::collections::VecDeque;

use godot::{
    classes::{HFlowContainer, IPanelContainer, PanelContainer, ScrollContainer},
    prelude::*,
};
use itertools::{EitherOrBoth, Itertools};

use crate::{connect_signals, library::Library, model::Model, ui::model_card::ModelCard};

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
    /// At first load we don't have all enough model cards, and making them all at the same time stalls the program.
    /// The user only sees the first few cards anyway, so making them a few at a time is not a problem.
    /// This is the queue of models that don't yet have a card.
    ///
    /// New cards should be taken from the front of this queue, and appended to the back of the model_cards list.
    models_to_make_cards_for: VecDeque<Gd<Model>>,

    #[init(load = "res://ui/model_card.tscn")]
    model_card_scene: OnReady<Gd<PackedScene>>,
}

#[godot_api]
impl IPanelContainer for ModelList {
    fn ready(&mut self) {
        connect_signals!(self, [
            Library::singleton(), model_search_complete => Self::on_model_search_complete;
        ]);

        self.clear_models();
    }

    fn process(&mut self, _delt: f32) {
        let new_cards_per_frame = 20;
        // Drain from the front.
        for _ in 0..new_cards_per_frame {
            if let Some(model) = self.models_to_make_cards_for.pop_front() {
                let mut new_card: Gd<ModelCard> = self.model_card_scene.instantiate_as();

                self.model_container.add_child(&new_card);
                new_card.bind_mut().set_model(model);
                self.model_cards.push(new_card);
            } else {
                break;
            }
        }
    }
}

impl ModelList {
    fn on_model_search_complete(&mut self) {
        // Scroll to top.
        self.scroll.set_v_scroll(0);

        self.models_to_make_cards_for.clear();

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
                EitherOrBoth::Right(model) => {
                    // Queue these.
                    self.models_to_make_cards_for.push_back(model.clone());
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
