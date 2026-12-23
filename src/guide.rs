//! `fables guide`: how to work with fables, for a person or an agent at the command line. Without
//! a topic it is the steps from nothing to a finished book; with one, that page of the director's
//! guide.

/// The director's guide ([`docs/directing.md`](../../docs/directing.md)), compiled in so the
/// command and the file can never disagree.
const DIRECTING: &str = include_str!("../docs/directing.md");

/// The guide's topics, which are its `##` headings.
pub const TOPICS: [&str; 9] = [
	"overview", "story", "staging", "camera", "light", "acting", "mixing", "sound", "workflow",
];

/// The steps from nothing to a finished book, by command.
pub const START: &str = "\
fables makes illustrated books and cartoons. A world (a series) has a cast of characters drawn as
cut-out puppets from vector parts, in a drawing style. Everything is a text or SVG file under
worlds/, and every picture is written under out/, so look at each one before going on.

To design a character:
1. `fables world list` shows the worlds. `fables world new \"<Name>\" --style <style> --author
   \"<You>\"` starts one (`fables style list` names the styles). With more than one world, run the
   rest inside the world's folder, or add `--world worlds/<folder>`.
2. `fables style describe <style>` says which parts a figure is drawn with, the space each is drawn
   in, and the hair, brows, noses and builds each body offers.
3. `fables character new <id> --name \"<Name>\"` adds them, with their kind, colours and variants.
   They start as the style's template. Any hair or build left out is picked from their id and
   written into the cast.
4. `fables puppet sheet <id>` draws them. `fables puppet parts <id>` reads their parts back as SVG
   path data.
5. `fables puppet set <id> <part> --d \"<path>\"` redraws a part. Look at the sheet again, and \
                         repeat
   until they read as themselves: a clear silhouette, a face that shows every mood (`--moods`).

A change that would break a figure is refused, with what the check found. A person signs off every
character's model sheet before the character is used in a book.

To make a book:
1. Read the director's guide: `fables guide <topic>`.
2. `fables voice cast <id>` gives a character their voice, and `fables voice audition <id> \
                         \"<line>\"`
   lets you hear it.
3. `fables flow list` shows the shapes a story can take. `fables new \"<Title>\" --star <id> --flow
   <flow>` lays one out as a story.md: fill in the [bracketed] lines.
4. `fables check <story>` says what to fix, by line. `fables review <story>` critiques it the way a
   director would.
5. `fables storyboard <story>` draws the camera plan and lists its shots (`--pin` writes them into
   the script to edit). `fables animatic <story>` holds each shot for its real length, and
   `fables frames <story> --at 3.5,12` shows moments of the video.
6. `fables book <story>` makes the proofs, the ePub and the print files. `fables video <story>`
   narrates and animates it; try `--preview` first.";

/// The guide's `##` sections, as (heading, body), in file order.
fn sections() -> impl Iterator<Item = (&'static str, &'static str)> {
	DIRECTING.split("\n## ").skip(1).map(|section| {
		match section.split_once('\n') {
			Some((heading, body)) => (heading.trim(), body.trim()),
			None => (section.trim(), ""),
		}
	})
}

/// One page of the director's guide, by topic.
pub fn topic(name: &str) -> Option<&'static str> {
	sections()
		.find(|(heading, _)| heading.eq_ignore_ascii_case(name))
		.map(|(_, body)| body)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_guide_has_every_topic_and_only_the_topics() {
		for name in TOPICS {
			assert!(
				topic(name).is_some_and(|body| body.len() > 200),
				"the {name} section has something to say"
			);
		}

		for (heading, _) in sections() {
			assert!(
				TOPICS.iter().any(|name| heading.eq_ignore_ascii_case(name)),
				"the guide's `{heading}` section is not a topic"
			);
		}
	}
}
