use godot::{
    classes::{Button, IPanelContainer, Label, PanelContainer, Timer},
    prelude::*,
};

use crate::ui::model_renderer::ModelRenderer;

#[derive(GodotClass)]
#[class(init, base = PanelContainer)]
pub struct View3dModel {
    base: Base<PanelContainer>,

    #[init(node = "%Title")]
    title: OnReady<Gd<Label>>,
    #[init(node = "%OpenExternalButton")]
    open_external: OnReady<Gd<Button>>,
    #[init(node = "%CloseButton")]
    close_button: OnReady<Gd<Button>>,
    #[init(node = "%ModelRender")]
    renderer: OnReady<Gd<ModelRenderer>>,
    #[init(node = "%LoadingPanel")]
    loading_panel: OnReady<Gd<PanelContainer>>,
    #[init(node = "%LoadingShowTimer")]
    loading_timer: OnReady<Gd<Timer>>,
    #[init(node = "%FailedPanel")]
    failed_panel: OnReady<Gd<PanelContainer>>,
}

#[godot_api]
impl IPanelContainer for View3dModel {
    fn ready(&mut self) {}
}

impl View3dModel {}
