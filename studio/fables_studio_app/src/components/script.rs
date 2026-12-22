//! A book's script, set out to read: each page under its setting, its words
//! in the reading face, and the stage directions small beneath them.

use fables_studio_shared::Only;
use fables_studio_shared::ScriptLine;
use fables_studio_shared::ScriptPage;
use leptoskit::native::aria::Role;
use leptoskit::prelude::Element;
use leptoskit::prelude::Heading;
use leptoskit::prelude::Text;
use leptoskit::prelude::View;

use super::META;
use super::PAGE_CARD;
use super::PATH;
use super::READING;
use super::SMALL_TITLE;
use super::Tone;
use super::tag;

/// The words read aloud on `page` in the book, joined, to name its picture.
pub fn words(page: &ScriptPage) -> String {
	page.lines
		.iter()
		.filter_map(|line| {
			match line {
				ScriptLine::Words { text, only } if *only != Some(Only::Video) => {
					Some(text.as_str())
				}
				_ => None,
			}
		})
		.collect::<Vec<_>>()
		.join(" ")
}

/// The script, a card for each page.
pub fn script(pages: &[ScriptPage]) -> Element {
	View()
		.role(Role::List)
		.class("gap-4")
		.children(pages.iter().enumerate().map(|(index, page)| {
			View()
				.role(Role::ListItem)
				.id(format!("page-{}", index + 1))
				.class(PAGE_CARD)
				.child(
					View()
						.class("flex-row flex-wrap items-center gap-x-3 gap-y-1")
						.child(Heading(3, format!("Page {}", index + 1)).class(SMALL_TITLE))
						.child(Text(page.setting.clone()).class(META)),
				)
				.children(page.lines.iter().map(line))
		}))
}

fn line(line: &ScriptLine) -> Element {
	match line {
		ScriptLine::Direction { who, doing, at } => direction(who.as_deref(), doing, at.as_deref()),
		ScriptLine::Words { text, only } => {
			View()
				.class("flex-row items-start gap-2")
				.children(only.map(|only| {
					// A fixed column, so the words beside it start on one edge.
					View()
						.class("w-[100px] shrink-0 items-start pt-1")
						.child(match only {
							Only::Book => tag("book only", Tone::Sun),
							Only::Video => tag("video only", Tone::Sky),
						})
				}))
				.child(
					Text(text.clone())
						.class(READING)
						.class("min-w-0 shrink max-w-[680px]"),
				)
		}
	}
}

/// A stage direction as the cast does it: Bogey, picking and grinning, with
/// where they stand kept small.
fn direction(who: Option<&str>, doing: &str, at: Option<&str>) -> Element {
	View()
		.class("flex-row flex-wrap items-center gap-x-2 gap-y-1")
		.children(who.map(|who| tag(who, Tone::Plain)))
		.children((!doing.is_empty()).then(|| Text(doing.to_owned()).class(META).class("italic")))
		.children(at.map(|at| Text(at.to_owned()).class(PATH).class("text-xs")))
}
