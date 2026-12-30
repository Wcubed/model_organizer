use camino::Utf8Path;
use godot::{
    classes::{
        Button, FileDialog, IPanelContainer, Label, PanelContainer, ScrollContainer, TextureRect,
        VBoxContainer, object::ConnectFlags,
    },
    prelude::*,
    signal::ConnectHandle,
};

use crate::{
    background_render::BackgroundRender, connect_signals, library::Library, model::Model,
    open_file_in_default_program, paths::AbsolutePath, ui::printable_folder::PrintableFolder,
};

#[derive(GodotClass)]
#[class(init, base = PanelContainer)]
pub struct ModelInfoView {
    base: Base<PanelContainer>,

    model: Option<Gd<Model>>,

    #[init(node = "%Name")]
    name_label: OnReady<Gd<Label>>,
    #[init(node = "%MainImage")]
    main_image: OnReady<Gd<TextureRect>>,
    #[init(node = "%SelectCoverImageButton")]
    change_image_button: OnReady<Gd<Button>>,
    #[init(node = "%Path")]
    path_label: OnReady<Gd<Label>>,
    #[init(node = "%OpenFolderButton")]
    open_folder_button: OnReady<Gd<Button>>,
    #[init(node = "%ScrollContainer")]
    scroll: OnReady<Gd<ScrollContainer>>,
    #[init(node = "%PrintableFolders")]
    printable_folders: OnReady<Gd<VBoxContainer>>,
    #[init(node = "%CoverImageDialog")]
    cover_image_dialog: OnReady<Gd<FileDialog>>,
    #[init(node = "%RenderAmountLabel")]
    render_amount_label: OnReady<Gd<Label>>,

    #[init(load = "res://ui/printable_folder.tscn")]
    printable_folder_scene: OnReady<Gd<PackedScene>>,

    model_cover_connection: Option<ConnectHandle>,
}

#[godot_api]
impl IPanelContainer for ModelInfoView {
    fn ready(&mut self) {
        connect_signals!(self, [
            Library::singleton(), scan_complete => Self::clear_all;
            Library::singleton(), model_selected => Self::on_model_selected;
            BackgroundRender::singleton(), render_queue_changed => Self::on_background_render_queue_changed;
            self.open_folder_button, pressed => Self::on_open_folder_button_pressed;
            self.change_image_button, pressed => Self::on_select_cover_image_pressed;
            self.cover_image_dialog, file_selected => Self::on_cover_image_selected;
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
        if let Some(previous) = self.model_cover_connection.take() {
            {
                if previous.is_connected() {
                    previous.disconnect();
                }
            }
        }

        self.model = None;

        self.name_label.set_text("");
        self.main_image.set_texture(Gd::null_arg());
        self.path_label.set_text("");
        self.scroll.set_v_scroll(0);
        self.render_amount_label.set_text("");

        for mut child in self.printable_folders.get_children().iter_shared() {
            child.queue_free();
        }
    }

    fn on_model_selected(&mut self, model: Gd<Model>) {
        self.clear_all();

        self.model = Some(model.clone());

        self.model_cover_connection = Some(
            model
                .signals()
                .cover_image_changed()
                .builder()
                .flags(ConnectFlags::DEFERRED)
                .connect_other_mut(self, Self::on_model_cover_changed),
        );

        let model_r = model.bind();

        self.name_label.set_text(model_r.name());
        self.name_label.set_tooltip_text(model_r.name());

        if let Some(cover) = model_r.cover_image() {
            self.main_image.set_texture(cover);
        } else {
            self.main_image.set_texture(Gd::null_arg());
        }

        self.path_label.set_text(model_r.path_in_library().as_str());
        self.path_label
            .set_tooltip_text(model_r.path_in_library().as_str());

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
                model_path,
                model_r.render_orientation(),
            );
        }
    }

    fn on_open_folder_button_pressed(&mut self) {
        let Some(model) = &self.model else {
            return;
        };

        open_file_in_default_program(model.bind().absolute_path());
    }

    fn on_model_cover_changed(&mut self) {
        if let Some(model) = &self.model {
            if let Some(cover) = model.bind().cover_image() {
                self.main_image.set_texture(cover);
            } else {
                self.main_image.set_texture(Gd::null_arg());
            }
        }
    }

    fn on_select_cover_image_pressed(&mut self) {
        if let Some(model) = &self.model {
            // Only allow selecting images in the folder of the model.
            self.cover_image_dialog
                .set_root_subfolder(model.bind().absolute_path().as_str());
            self.cover_image_dialog.show();
        }
    }

    fn on_cover_image_selected(&mut self, path: GString) {
        if let Some(model) = &mut self.model
            && let Ok(absolute_path) = AbsolutePath::new(Utf8Path::new(&path.to_string()))
        {
            model.bind_mut().set_cover_image_override(absolute_path);
        }
    }

    fn on_background_render_queue_changed(&mut self) {
        let length = BackgroundRender::singleton().bind().render_queue_len();
        if length == 0 {
            self.render_amount_label.set_text("");
        } else {
            self.render_amount_label
                .set_text(&format!("Rendering {}", length));
        }
    }
}
