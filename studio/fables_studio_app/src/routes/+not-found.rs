//! Unmatched URLs.

use leptoskit::prelude::Element;
use leptoskit::prelude::component;

use crate::components::Arrival;
use crate::components::tab_title;
use crate::components::trouble;
use crate::routes::Navigation;

/// Anything the router does not match.
#[component]
pub fn Page(navigation: &Navigation) -> Element {
	let arrival = Arrival::remember();
	tab_title("Not found");
	trouble(
		navigation,
		"This page wandered off",
		"There's nothing at this address. The worlds and their books are all on the first page."
			.to_owned(),
		arrival,
		None,
	)
}
