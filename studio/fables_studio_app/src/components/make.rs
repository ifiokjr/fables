//! The make cards: one for each thing a book can be made into, each saying
//! when it was last made and making it again on a press, while the one at
//! work counts its seconds.

use std::time::Duration;

use fables_studio_shared::Make;
use fables_studio_shared::MakeRequest;
use fables_studio_shared::StoryPage;
use leptoskit::native::FocusRequest;
use leptoskit::native::aria::Role;
use leptoskit::prelude::Button;
use leptoskit::prelude::Element;
use leptoskit::prelude::Get;
use leptoskit::prelude::Heading;
use leptoskit::prelude::RwSignal;
use leptoskit::prelude::Set;
use leptoskit::prelude::Text;
use leptoskit::prelude::Update;
use leptoskit::prelude::View;
use leptoskit::prelude::remember;
use leptoskit::query::QueryClient;
use leptoskit::query::sleep;

use super::Emphasis;
use super::Icon;
use super::LINK;
use super::MAKE_CARD;
use super::META;
use super::META_STRONG;
use super::MUTED;
use super::SECTION;
use super::SMALL_TITLE;
use super::Tone;
use super::button;
use super::icon;
use super::icon_tile;
use super::made::Spot;
use super::made::look;
use super::spoken;
use super::tag;
use super::working_tile;
use crate::api::make;
use crate::api::story_scope;

/// Which book the cards make from, and the cache to tell when something new
/// has been made from it.
#[derive(Clone)]
pub struct Book {
	pub key: (String, String),
	pub client: QueryClient,
}

/// What the make cards keep between the screen's rebuilds.
#[derive(Clone, Copy)]
pub struct Maker {
	/// What a press here is making, if anything.
	making: RwSignal<Option<Make>>,
	/// Seconds since what is being made started.
	ticks: RwSignal<u32>,
	/// Which count of the seconds is the live one: a newer one stops the
	/// older.
	run: RwSignal<u32>,
	/// What was made last while the screen was open, here or elsewhere.
	ready: RwSignal<Option<Make>>,
	/// What failed last, and why.
	failed: RwSignal<Option<(Make, String)>>,
	/// Whether the screen asks every few seconds about something being made
	/// elsewhere, such as from before a reload.
	following: RwSignal<bool>,
	/// What that is, so the cards can say when it is ready.
	elsewhere: RwSignal<Option<Make>>,
	/// Focuses the card at work once a press starts it, since the button
	/// pressed goes while it works.
	working: FocusRequest,
	/// Focuses "Try again" when a make fails.
	retry: FocusRequest,
	/// Brings what was made into view.
	spot: Spot,
}

impl Maker {
	/// Call once, at the top of the screen, before it branches.
	pub fn remember(spot: Spot) -> Self {
		Maker {
			making: remember(|| None),
			ticks: remember(|| 0),
			run: remember(|| 0),
			ready: remember(|| None),
			failed: remember(|| None),
			following: remember(|| false),
			elsewhere: remember(|| None),
			working: FocusRequest::new(),
			retry: FocusRequest::new(),
			spot,
		}
	}

	/// Whether the screen should ask about the book every few seconds.
	/// It is decided from the last answer, so it is kept rather than
	/// worked out before the next.
	pub fn following(self) -> bool {
		self.following.get()
	}

	/// Notes when something this screen didn't press for starts or stops
	/// being made: the screen follows it, counting its seconds, until it
	/// is done.
	pub fn follow(self, page: &StoryPage) {
		let following = self.making.get().is_none() && page.making.is_some();
		if self.following.get() == following {
			return;
		}
		self.following.set(following);
		if let Some((make, seconds)) = page.making.filter(|_| following) {
			self.elsewhere.set(Some(make));
			self.ticks.set(seconds);
			self.tick(move |maker| maker.following.try_get() == Some(true));
		} else if let Some(make) = self.elsewhere.get() {
			self.ready.set(Some(make));
		}
	}

	/// What is being made from the book, from here or elsewhere.
	pub fn busy(self, page: &StoryPage) -> Option<Make> {
		self.making.get().or(page.making.map(|(make, _)| make))
	}

	/// Counts seconds while `going` says so, until a newer count starts. It
	/// runs as a task of its own: a timer set up while the screen builds
	/// would go at its next build.
	fn tick(self, going: impl Fn(Maker) -> bool + 'static) {
		self.run.update(|run| *run += 1);
		let run = self.run.get();
		leptoskit::reactive::spawn_local(async move {
			loop {
				sleep(Duration::from_secs(1)).await;
				if self.run.try_get() != Some(run) || !going(self) {
					break;
				}
				self.ticks.try_update(|ticks| *ticks += 1);
			}
		});
	}
}

/// "Make something": a card for each kind, then a line for screen readers
/// saying when one starts and is ready.
pub fn section(page: &StoryPage, book: &Book, maker: Maker) -> Element {
	let busy = maker.busy(page);
	let proofs_made = page.made.iter().any(|made| made.make == Make::Proofs);
	let failed = maker.failed.get();
	let ready = maker.ready.get();
	let (world, story) = &book.key;

	let mut cards = View().class("grid grid-cols-1 sm:grid-cols-2 gap-4");
	for make in Make::ALL {
		let trouble = failed
			.as_ref()
			.filter(|(failed, _)| *failed == make)
			.map(|(_, message)| message.clone());
		let made = page.made.iter().find(|made| made.make == make);
		let state = match busy {
			Some(busy) if busy == make => State::Working,
			Some(busy) => State::Waiting(busy),
			None if trouble.is_some() => State::Failed,
			None => {
				State::Ready {
					when: made.map(|made| made.when.clone()),
					fresh: ready == Some(make),
					behind: made.is_some_and(|made| made.behind),
				}
			}
		};
		cards = cards.child(card(
			Card {
				request: MakeRequest {
					world: world.clone(),
					story: story.clone(),
					make,
				},
				state,
				start_here: make == Make::Proofs && !proofs_made,
				pages: page.pages.len(),
				book: book.clone(),
			},
			maker,
		));
		if let Some(message) = trouble {
			cards = cards.child(failure(make, message));
		}
	}

	View()
		.id("make")
		.class("gap-4")
		.child(Heading(2, "Make something").class(SECTION))
		.child(cards)
		.child(status(busy, ready))
}

/// What one make card shows.
struct Card {
	request: MakeRequest,
	state: State,
	/// Whether nothing has been made yet and this is the place to start.
	start_here: bool,
	/// How many pages the book has.
	pages: usize,
	book: Book,
}

/// The state a make card is in, which decides everything it shows.
#[derive(Clone, PartialEq, Eq)]
enum State {
	/// Ready to press: made before (and when), or not yet. `fresh` if it
	/// was made while the screen was open; `behind` if the script has
	/// changed since.
	Ready {
		when: Option<String>,
		fresh: bool,
		behind: bool,
	},
	/// Being made now.
	Working,
	/// Waiting for something else to be made first.
	Waiting(Make),
	/// Its last press failed.
	Failed,
}

impl State {
	/// The card's paper and border: tomato where the eye should go first,
	/// moss for what was just made.
	fn paper(&self, start_here: bool) -> &'static str {
		match self {
			State::Waiting(_) => "bg-[var(--paper)] border-[var(--line)]",
			State::Working | State::Failed => "bg-[var(--card)] border-[var(--tomato)]",
			State::Ready { fresh: true, .. } => "bg-[var(--card)] border-[var(--moss)]",
			State::Ready { .. } if start_here => "bg-[var(--card)] border-[var(--tomato)]",
			State::Ready { .. } => "bg-[var(--card)] border-[var(--line)]",
		}
	}

	/// The line at the card's foot.
	fn footer(&self, make: Make) -> String {
		match self {
			State::Ready {
				when: Some(when),
				behind: true,
				..
			} => format!("Made {when}. The script has changed since."),
			State::Ready {
				when: Some(when), ..
			} => format!("Made {when}."),
			State::Ready { when: None, .. } => format!("Takes {}.", make.takes()),
			State::Working => format!("Takes {}. Keeps going if you reload.", make.takes()),
			State::Waiting(other) => format!("Waits for the {} to finish.", other.noun()),
			State::Failed => "Didn't finish.".to_owned(),
		}
	}

	/// The mark before the footer.
	fn sign(&self) -> Option<Element> {
		match self {
			State::Ready {
				when: Some(_),
				behind: true,
				..
			} => Some(icon(Icon::Alert, "size-4 text-[var(--sun)]")),
			State::Ready {
				when: Some(_),
				fresh,
				..
			} => {
				Some(
					icon(Icon::Check, "size-4 text-[var(--moss)]").test_id(if *fresh {
						"pop"
					} else {
						"still"
					}),
				)
			}
			State::Failed => Some(icon(Icon::Alert, "size-4 text-[var(--tomato-deep)]")),
			_ => None,
		}
	}
}

/// What the card says while `make` is being made.
fn at_work(make: Make, pages: usize) -> String {
	match make {
		Make::Proofs => format!("Drawing {pages} pages…"),
		Make::Storyboard => "Planning the shots…".to_owned(),
		Make::Preview => "Filming the cartoon…".to_owned(),
		Make::Ebook => "Binding the ePub…".to_owned(),
		Make::Print => "Laying out the PDFs…".to_owned(),
	}
}

/// One make card: what it makes, how long it takes and when it was last
/// made, with a button to make it and one to see what was made. While
/// anything is being made the others wait, and the one at work counts
/// its seconds.
fn card(card: Card, maker: Maker) -> Element {
	let Card {
		request,
		state,
		start_here,
		pages,
		book,
	} = card;
	let make = request.make;
	let (mark, tone) = look(make);
	let ticks = maker.ticks;

	let (mark, title) = match state {
		State::Working => {
			(
				working_tile(mark, tone),
				Heading(3, at_work(make, pages))
					.tab_index(-1)
					.focus_on(maker.working),
			)
		}
		State::Waiting(_) => (icon_tile(mark, Tone::Plain), Heading(3, make.label())),
		_ => (icon_tile(mark, tone), Heading(3, make.label())),
	};

	View()
		.class(MAKE_CARD)
		.class(state.paper(start_here))
		.class(if make == Make::Proofs {
			"sm:col-span-2"
		} else {
			"sm:col-span-1"
		})
		.child(
			View()
				.class("flex-row items-center gap-3")
				.child(mark)
				.child(title.class(SMALL_TITLE).class("min-w-0 shrink"))
				.children((state == State::Working).then(|| {
					Text(move || clock(ticks.get()))
						.aria_hidden(true)
						.class("ml-auto tabular-nums text-[var(--ink-soft)]")
						.class(META_STRONG)
				}))
				.children(start_here.then(|| tag("Start here", Tone::Tomato))),
		)
		.child(Text(make.about()).class(MUTED))
		.child(
			View()
				.class("mt-auto flex-col sm:flex-row sm:items-center sm:justify-between")
				.class("gap-x-3 gap-y-2")
				.child(
					View()
						.class("flex-row items-center gap-2 min-w-0 shrink")
						.children(state.sign())
						.child(Text(state.footer(make)).class(META).class("min-w-0 shrink")),
				)
				.children(buttons(&state, request, book, maker)),
		)
}

/// A card's buttons: "See it", where there is something to see, and the
/// one that makes it. A failed card's "Try again" takes focus when it
/// shows. A card at work or waiting has none.
fn buttons(state: &State, request: MakeRequest, book: Book, maker: Maker) -> Option<Element> {
	let make = request.make;
	let (press, made) = match state {
		State::Ready { when, .. } => {
			(
				if when.is_some() { "Make again" } else { "Make" },
				when.is_some(),
			)
		}
		State::Failed => ("Try again", false),
		State::Working | State::Waiting(_) => return None,
	};
	let emphasis = if make == Make::Proofs {
		Emphasis::First
	} else {
		Emphasis::Quiet
	};
	let mut again = button(press, Icon::ArrowRight, emphasis)
		.aria_label(format!("{press}: {}", make.label()))
		.on_press(move || start(request.clone(), book.clone(), maker));
	if *state == State::Failed {
		again = again.focus_on(maker.retry);
	}
	let spot = maker.spot;

	Some(
		View()
			.class("w-full sm:w-auto flex-row items-center justify-between sm:justify-end gap-2")
			.children(made.then(|| {
				Button("See it")
					.aria_label(format!("See it: the {} made so far", make.noun()))
					.on_press(move || spot.go(make))
					.class(LINK)
					.class("flex-row items-center gap-1 px-2 py-2")
					.child(icon(Icon::ArrowDown, "size-4"))
			}))
			.child(again.class("ml-auto sm:ml-0")),
	)
}

/// Minutes and seconds: `1:05`.
fn clock(seconds: u32) -> String {
	format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// Tells screen readers when something starts and when it is ready, once
/// each: the cards show it to everyone else.
fn status(busy: Option<Make>, ready: Option<Make>) -> Element {
	let words = match (busy, ready) {
		(Some(make), _) => format!("Making the {}. It takes {}.", make.noun(), make.takes()),
		(None, Some(make)) => format!("{} ready, under Made so far.", make.label()),
		(None, None) => String::new(),
	};

	View().role(Role::Status).child(spoken(words))
}

/// What went wrong with the last press, in the library's words, beneath
/// the card that failed.
fn failure(make: Make, message: String) -> Element {
	View()
		.role(Role::Alert)
		.class("sm:col-span-2 flex-row gap-3 rounded-2xl border-2 border-[var(--tomato)] p-4")
		.class(Tone::Tomato.class())
		.child(icon(Icon::Alert, "size-6"))
		.child(
			View()
				.class("flex-1 min-w-0 gap-2")
				.child(
					Text(format!("The {} didn't finish.", make.noun()))
						.class("text-base font-bold"),
				)
				.child(
					Text(message)
						.class(super::PATH)
						.class("text-sm leading-relaxed"),
				),
		)
}

/// Makes what `request` asks for on the server, counting the seconds until
/// the answer comes back, then reads the book again to show it.
fn start(request: MakeRequest, book: Book, maker: Maker) {
	let kind = request.make;
	maker.making.set(Some(kind));
	maker.failed.set(None);
	maker.ready.set(None);
	maker.ticks.set(0);
	maker.working.request();
	maker.tick(move |maker| maker.making.try_get() == Some(Some(kind)));

	leptoskit::reactive::spawn_local(async move {
		let answer = make(request)
			.await
			.map_err(|error| error.message().to_owned());
		// The screen may have closed while it was being made: every write
		// from here tries.
		match answer {
			Ok(_) => {
				book.client
					.invalidate_query(&story_scope(), &book.key)
					.await;
				maker.ready.try_set(Some(kind));
				maker.making.try_set(None);
				// Show it, unless the owner has gone to read something else
				// in the meantime.
				if focus_near_make() {
					maker.spot.go(kind);
				}
			}
			Err(message) => {
				maker.failed.try_set(Some((kind, message)));
				maker.making.try_set(None);
				maker.retry.request();
			}
		}
	});
}

/// Whether keyboard focus is on the make cards, or nowhere in particular.
fn focus_near_make() -> bool {
	#[cfg(target_arch = "wasm32")]
	{
		web_sys::window()
			.and_then(|window| window.document())
			.and_then(|document| document.active_element())
			.is_none_or(|element| {
				element.tag_name() == "BODY" || element.closest("#make").ok().flatten().is_some()
			})
	}
	#[cfg(not(target_arch = "wasm32"))]
	true
}
