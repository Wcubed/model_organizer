use godot::{
    classes::{HFlowContainer, HSeparator, IPanelContainer, Label, PanelContainer},
    prelude::*,
};

use crate::{
    library::WORD_SEPARATORS,
    model::{Printable, RenderOrientation},
    paths::{AbsolutePath, RelativePath},
    ui::printable_card::PrintableCard,
};

#[derive(GodotClass)]
#[class(init, base = PanelContainer)]
pub struct PrintableFolder {
    base: Base<PanelContainer>,

    #[init(node = "%PathLabel")]
    name: OnReady<Gd<Label>>,
    #[init(node = "%HSeparator")]
    separator: OnReady<Gd<HSeparator>>,
    #[init(node = "%PrintableContainer")]
    printables: OnReady<Gd<HFlowContainer>>,

    #[init(load = "res://ui/printable_card.tscn")]
    printable_card_scene: OnReady<Gd<PackedScene>>,
}

#[godot_api]
impl IPanelContainer for PrintableFolder {
    fn ready(&mut self) {
        self.name.set_text("");

        for mut child in self.printables.get_children().iter_shared() {
            child.queue_free();
        }
    }
}

impl PrintableFolder {
    pub fn set_printables(
        &mut self,
        folder: &RelativePath,
        printables: &[Printable],
        model_path: &AbsolutePath,
        render_orientation: RenderOrientation,
    ) {
        for mut child in self.printables.get_children().iter_shared() {
            child.queue_free();
        }

        let name = folder.as_str().replace(WORD_SEPARATORS, " ");
        self.name.set_text(&name);
        self.name.set_tooltip_text(&name);
        if folder.as_str().is_empty() {
            // Root folder, no need to display a path.
            self.name.hide();
            self.separator.hide();
        }

        // TODO (2026-12-27): Add the nodes in batches. Same as model lists.
        for printable in printables {
            let mut new_card: Gd<PrintableCard> = self.printable_card_scene.instantiate_as();

            self.printables.add_child(&new_card);

            new_card.bind_mut().set_printable(
                printable.to_owned(),
                model_path.clone(),
                render_orientation,
            );
        }
    }
}
