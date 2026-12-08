//! Small line icons, drawn in the colour of the text around them.

use leptoskit::native::LineCap;
use leptoskit::native::LineJoin;
use leptoskit::native::Paint;
use leptoskit::native::PathData;
use leptoskit::native::Stroke;
use leptoskit::native::VectorPath;
use leptoskit::native::ViewBox;
use leptoskit::prelude::Element;
use leptoskit::prelude::Vector;

/// Every icon the studio draws, on a 24-unit grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
	/// An open book: the studio's mark, and the ePub.
	Book,
	/// Four pages: proofs.
	Pages,
	/// A strip of frames: the storyboard.
	Boards,
	/// A play button: the preview video.
	Play,
	/// A printer: print PDFs.
	Print,
	ArrowLeft,
	ArrowRight,
	ArrowDown,
	Download,
	ChevronDown,
	ChevronUp,
	/// A file with a folded corner.
	File,
	Check,
	/// A circle with an exclamation mark.
	Alert,
	/// A quarter turn, spun while something is being made.
	Spinner,
	/// Two people: a world's cast.
	Folk,
	/// A folder: where things made are kept.
	Folder,
	/// A four-pointed twinkle, as the books scatter round their covers.
	Sparkle,
	/// Text lines: the script.
	Lines,
	/// One column of pages: reading the proofs through.
	Column,
}

impl Icon {
	fn path(self) -> &'static str {
		match self {
			Icon::Book => {
				"M3 5.5C5.5 4.5 8.5 4.5 12 6.5C15.5 4.5 18.5 4.5 21 5.5V19C18.5 18 15.5 18 12 \
				 20C8.5 18 5.5 18 3 19Z M12 6.5V20"
			}
			Icon::Pages => "M4 4H10V10H4Z M14 4H20V10H14Z M4 14H10V20H4Z M14 14H20V20H14Z",
			Icon::Boards => "M3 6H21V18H3Z M9 6V18 M15 6V18 M3 9.5H21 M3 14.5H21",
			Icon::Play => "M12 3A9 9 0 1 0 12 21A9 9 0 1 0 12 3Z M10 8.5L15.5 12L10 15.5Z",
			Icon::Print => "M7 9V3H17V9 M7 17H4V10H20V17H17 M7 14H17V21H7Z",
			Icon::ArrowLeft => "M19 12H5 M11 6L5 12L11 18",
			Icon::ArrowRight => "M5 12H19 M13 6L19 12L13 18",
			Icon::ArrowDown => "M12 5V19 M6 13L12 19L18 13",
			Icon::Download => "M12 4V15 M7 10L12 15L17 10 M5 20H19",
			Icon::ChevronDown => "M6 9L12 15L18 9",
			Icon::ChevronUp => "M6 15L12 9L18 15",
			Icon::File => "M6 3H14L18 7V21H6Z M14 3V7H18",
			Icon::Check => "M5 12.5L9.5 17L19 7.5",
			Icon::Alert => "M12 3A9 9 0 1 0 12 21A9 9 0 1 0 12 3Z M12 7.5V13 M12 16.5V16.6",
			Icon::Spinner => "M12 3A9 9 0 0 1 21 12",
			Icon::Folk => {
				"M9 11A3.5 3.5 0 1 0 9 4A3.5 3.5 0 1 0 9 11Z M3 20C3 16.5 5.5 14 9 14C12.5 14 15 \
				 16.5 15 20 M16 4.5A3 3 0 0 1 16 10.5 M18 14.5C20 15.3 21 17.3 21 20"
			}
			Icon::Folder => {
				"M3 6.5C3 5.5 3.5 5 4.5 5H9L11 7.5H19.5C20.5 7.5 21 8 21 9V18C21 19 20.5 19.5 19.5 \
				 19.5H4.5C3.5 19.5 3 19 3 18Z"
			}
			Icon::Sparkle => {
				"M12 3C12.5 8.5 15.5 11.5 21 12C15.5 12.5 12.5 15.5 12 21C11.5 15.5 8.5 12.5 3 \
				 12C8.5 11.5 11.5 8.5 12 3Z"
			}
			Icon::Lines => "M5 6H19 M5 10H19 M5 14H19 M5 18H13",
			Icon::Column => "M7 3H17V10H7Z M7 14H17V21H7Z",
		}
	}
}

/// `icon`, sized and coloured by `class` (such as `size-5 text-[var(--tomato)]`),
/// and hidden from screen readers: the text beside it says what it means.
pub fn icon(icon: Icon, class: &str) -> Element {
	let data = PathData::parse(icon.path()).expect("icon paths are valid");
	let stroke = Stroke::new(Paint::CurrentColor, 2.0)
		.expect("a positive width")
		.cap(LineCap::Round)
		.join(LineJoin::Round);
	let view_box = ViewBox::new(0.0, 0.0, 24.0, 24.0).expect("a positive size");

	Vector(view_box)
		.path(VectorPath::new(data).stroke(stroke))
		.aria_hidden(true)
		.class("shrink-0")
		.class(class)
}
