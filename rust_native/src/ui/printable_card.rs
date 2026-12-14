use godot::{
    classes::{Button, HBoxContainer, IPanelContainer, Label, PanelContainer, StyleBox},
    prelude::*,
};

use crate::{
    connect_signals, image_utils::ImageUtils, library::Library, model::Printable,
    open_file_in_default_program, paths::AbsolutePath,
};

#[derive(GodotClass)]
#[class(init, base = PanelContainer)]
pub struct PrintableCard {
    base: Base<PanelContainer>,

    printable: Option<Printable>,
    /// Absolute path of the model directory that contains this printable.
    model_dir_path: Option<AbsolutePath>,
    /// The place of this printable in the displayed list.
    list_index: u32,

    #[init(node = "%NameLabel")]
    name: OnReady<Gd<Label>>,
    #[init(node = "%OverlayButtonContainer")]
    overlay_container: OnReady<Gd<HBoxContainer>>,
    #[init(node = "%FolderButton")]
    folder_button: OnReady<Gd<Button>>,
    #[init(node = "%ExternalButton")]
    external_button: OnReady<Gd<Button>>,
    #[init(node = "%RenderedImage")]
    image: OnReady<Gd<Button>>,

    #[init(load = "res://ui/assets/card_panel.tres")]
    unselected_panel: OnReady<Gd<StyleBox>>,
    #[init(load = "res://ui/assets/card_panel_highlight.tres")]
    selected_panel: OnReady<Gd<StyleBox>>,
}

#[godot_api]
impl IPanelContainer for PrintableCard {
    fn ready(&mut self) {
        connect_signals!(self, [
            self.folder_button, pressed => Self::on_folder_button_pressed;
            self.external_button, pressed => Self::on_external_button_pressed;
            self.image, pressed => Self::on_image_pressed;
            self.base(), mouse_entered => Self::on_mouse_entered;
            self.base(), mouse_exited => Self::on_mouse_exited;
        ]);

        self.on_mouse_exited();
    }
}

#[godot_api]
impl PrintableCard {
    #[signal]
    pub fn selected(index: u32);
}

impl PrintableCard {
    /// Call this after creating the panel. Otherwise the printable will not be a real printable.
    pub fn set_printable(
        &mut self,
        printable: Printable,
        model_path: AbsolutePath,
        list_index: u32,
    ) {
        self.name.set_text(printable.name());
        self.name.set_tooltip_text(printable.path().as_str());

        if let Some(image_path) = printable.image_path() {
            let absolute = model_path.join(image_path);

            if let Some(icon) = ImageUtils::singleton()
                .bind_mut()
                .load_and_cache_image(&absolute)
            {
                self.image.set_button_icon(&icon);
            }
        }

        self.printable = Some(printable);
        self.model_dir_path = Some(model_path);
        self.list_index = list_index;
    }

    fn on_folder_button_pressed(&mut self) {
        let (Some(print), Some(absolute_path)) = (&self.printable, &self.model_dir_path) else {
            return;
        };

        Library::singleton()
            .bind()
            .select_file_in_file_manager(&absolute_path.join(print.path()));
    }

    fn on_external_button_pressed(&mut self) {
        let (Some(print), Some(absolute_path)) = (&self.printable, &self.model_dir_path) else {
            return;
        };

        open_file_in_default_program(&absolute_path.join(print.path()));
    }

    fn on_image_pressed(&mut self) {
        let index = self.list_index;
        self.signals().selected().emit(index);
    }

    fn on_mouse_entered(&mut self) {
        self.overlay_container.show();
    }

    fn on_mouse_exited(&mut self) {
        self.overlay_container.hide();
    }

    pub fn mark_selected(&mut self, selected: bool) {
        let new_panel = if selected {
            self.selected_panel.clone()
        } else {
            self.unselected_panel.clone()
        };

        self.base_mut()
            .add_theme_stylebox_override("panel", &new_panel);
    }
}
