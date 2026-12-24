pub use phoenix_server_pages_ui::boost_layer::*;

impl phoenix_server_pages_ui::boost_layer::BoostHost for crate::app::PhoenixApp {
    fn stub(&mut self, what: &str, cx: &mut gpui::Context<Self>) {
        crate::app::PhoenixApp::stub(self, what, cx)
    }
}
