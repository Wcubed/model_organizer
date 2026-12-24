use godot::{
    classes::{
        Button, HFlowContainer, IPanelContainer, Label, PanelContainer, ScrollContainer,
        VBoxContainer,
    },
    prelude::*,
};

use crate::{
    connect_signals, library::Library, model::Model, open_file_in_default_program,
    ui::printable_folder::PrintableFolder,
};

#[derive(GodotClass)]
#[class(init, base = PanelContainer)]
pub struct ModelInfoView {
    base: Base<PanelContainer>,

    model: Option<Gd<Model>>,

    #[init(node = "%Name")]
    name_label: OnReady<Gd<Label>>,
    #[init(node = "%Path")]
    path_label: OnReady<Gd<Label>>,
    #[init(node = "%OpenFolderButton")]
    open_folder_button: OnReady<Gd<Button>>,
    #[init(node = "%ScrollContainer")]
    scroll: OnReady<Gd<ScrollContainer>>,
    #[init(node = "%PrintableFolders")]
    printable_folders: OnReady<Gd<VBoxContainer>>,

    #[init(load = "res://ui/printable_folder.tscn")]
    printable_folder_scene: OnReady<Gd<PackedScene>>,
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

#[godot_api]
impl ModelInfoView {
    #[signal]
    fn selected_printable(path: GString);
}

impl ModelInfoView {
    fn clear_all(&mut self) {
        self.model = None;

        self.name_label.set_text("");
        self.path_label.set_text("");
        self.scroll.set_v_scroll(0);

        for mut child in self.printable_folders.get_children().iter_shared() {
            child.queue_free();
        }
    }

    fn on_model_selected(&mut self, model: Gd<Model>) {
        self.clear_all();

        self.model = Some(model.clone());

        let model_r = model.bind();

        self.name_label.set_text(model_r.name());
        self.path_label.set_text(model_r.path_in_library().as_str());

        for mut child in self.printable_folders.get_children().iter_shared() {
            child.queue_free();
        }

        let model_path = model_r.absolute_path();

        for (folder_path, printables) in model_r.printables() {
            let mut new_folder: Gd<PrintableFolder> = self.printable_folder_scene.instantiate_as();

            self.printable_folders.add_child(&new_folder);
            new_folder.bind_mut().set_printables(
                folder_path,
                printables,
                &model_path,
                model_r.render_orientation(),
            );
        }
    }

    fn on_open_folder_button_pressed(&mut self) {
        let Some(model) = &self.model else {
            return;
        };

        open_file_in_default_program(&model.bind().absolute_path());
    }
}
