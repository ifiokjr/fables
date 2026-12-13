//! The root layout: the studio's mark, which leads home, above every screen.

use leptoskit::prelude::Children;
use leptoskit::prelude::Element;
use leptoskit::prelude::View;
use leptoskit::prelude::component;

use crate::components::frame;
use crate::routes::Navigation;

/// Wraps the matched route in the app's frame.
#[component]
pub fn Layout(children: Children, navigation: &Navigation) -> Element {
	frame(navigation, View().class("gap-8").children(children))
}
