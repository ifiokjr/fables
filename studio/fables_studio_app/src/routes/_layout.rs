//! The root layout: the studio's name, which leads home, above every screen.

use leptoskit::prelude::Children;
use leptoskit::prelude::Element;
use leptoskit::prelude::Text;
use leptoskit::prelude::View;
use leptoskit::prelude::component;

use crate::routes::Home;
use crate::routes::Navigation;

/// Wraps the matched route in the app's frame.
#[component]
pub fn Layout(navigation: &Navigation, children: Children) -> Element {
	View()
		.class("min-h-screen flex-1 items-center bg-slate-950")
		.child(
			View()
				.class("w-full max-w-[960px] gap-6 p-6")
				.child(
					navigation.link(Home, "fables studio").child(
						Text("fables studio").class("text-sm font-semibold text-indigo-300"),
					),
				)
				.children(children),
		)
}
