use godot::{
    classes::{Button, HBoxContainer, IPanelContainer, Label, PanelContainer, StyleBox},
    prelude::*,
};

use crate::{
    background_render::BackgroundRender,
    connect_signals,
    image_utils::ImageUtils,
    library::Library,
    model::{Printable, RenderOrientation},
    open_file_in_default_program,
    paths::AbsolutePath,
};

#[derive(GodotClass)]
#[class(init, base = PanelContainer)]
pub struct PrintableCard {
    base: Base<PanelContainer>,

    printable: Option<Printable>,
    /// Absolute path of this printable.
    absolute_path: Option<AbsolutePath>,
    absolute_image_path: Option<AbsolutePath>,
    render_orientation: RenderOrientation,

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
            Library::singleton(), printable_selection_changed => Self::on_printable_selection_changed;
            ImageUtils::singleton(), thumbnails_loaded => Self::on_thumbnail_loaded;
        ]);

        self.on_mouse_exited();
    }
}

#[godot_api]
impl PrintableCard {}

impl PrintableCard {
    /// Call this after creating the panel. Otherwise the printable will not be a real printable.
    pub fn set_printable(
        &mut self,
        printable: Printable,
        model_path: AbsolutePath,
        orientation: RenderOrientation,
    ) {
        self.name.set_text(printable.name());
        self.name.set_tooltip_text(printable.path().as_str());

        if let Some(image_path) = printable.image_path() {
            let absolute = model_path.join(image_path);

            if let Some(image) = ImageUtils::singleton().bind().get_thumbnail(&absolute) {
                self.image.set_button_icon(&image);
            } else {
                // No image yet. Queue load.
                ImageUtils::singleton()
                    .bind()
                    .get_thumbnail_request_channel()
                    .send(absolute.clone())
                    .expect("Channel always open while program running");
            }

            self.absolute_image_path = Some(absolute);
        } else {
            // Printable does not have an image path. Queue for render.
            BackgroundRender::singleton()
                .bind_mut()
                .queue_render(&model_path.join(printable.path()), orientation);
        }

        self.absolute_path = Some(model_path.join(printable.path()));
        self.printable = Some(printable);
        self.render_orientation = orientation;
    }

    fn on_folder_button_pressed(&mut self) {
        let Some(absolute_path) = &self.absolute_path else {
            return;
        };

        Library::singleton()
            .bind()
            .select_file_in_file_manager(absolute_path);
    }

    fn on_external_button_pressed(&mut self) {
        let Some(absolute_path) = &self.absolute_path else {
            return;
        };

        open_file_in_default_program(absolute_path);
    }

    fn on_image_pressed(&mut self) {
        let (Some(printable), Some(absolute_path)) = (&self.printable, &self.absolute_path) else {
            return;
        };
        Library::singleton().bind_mut().select_printable(
            absolute_path,
            printable.name(),
            self.render_orientation,
        );
    }

    fn on_mouse_entered(&mut self) {
        self.overlay_container.show();
    }

    fn on_mouse_exited(&mut self) {
        self.overlay_container.hide();
    }

    fn on_printable_selection_changed(&mut self) {
        let Some(absolute_path) = &self.absolute_path else {
            return;
        };
        match Library::singleton().bind().get_selected_printable() {
            Some((path, _, _)) => {
                self.mark_selected(path == absolute_path);
            }
            None => self.mark_selected(false),
        }
    }

    fn mark_selected(&mut self, selected: bool) {
        let new_panel = if selected {
            self.selected_panel.clone()
        } else {
            self.unselected_panel.clone()
        };

        self.base_mut()
            .add_theme_stylebox_override("panel", &new_panel);
    }

    fn on_thumbnail_loaded(&mut self) {
        if self.image.get_button_icon().is_some() {
            // Nothing to do.
            return;
        }

        if let Some(path) = &self.absolute_image_path
            && let Some(image) = ImageUtils::singleton().bind().get_thumbnail(path)
        {
            self.image.set_button_icon(&image);
        }
    }
}
