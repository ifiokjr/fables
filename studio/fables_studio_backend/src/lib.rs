//! The studio's server side: the fables library, run on this machine, over the
//! repository the studio sits in. Kept out of the browser bundle.
//!
//! The screens reach it through the server functions in the app's `api`
//! module; [`router`] serves what it makes under `/out/` and the book fonts
//! under `/fonts/`, and [`rpc`] answers `GET /api/health` and describes it
//! for `leptoskit rpc spec`.

use std::collections::HashMap;
use std::path::Path;
use std::path::PathBuf;
use std::sync::LazyLock;
use std::sync::Mutex;
use std::time::Instant;
use std::time::SystemTime;

use anyhow::Context;
use anyhow::Result;
use anyhow::ensure;
use fables::publish;
use fables::story::Beat;
use fables::story::Medium;
use fables::story::Story;
use fables::studio::Output;
use fables::studio::Studio;
use fables::studio::VideoShape;
use fables::studio::WorldSummary;
use fables::world;
use fables_studio_shared::Link;
use fables_studio_shared::Made;
use fables_studio_shared::Make;
use fables_studio_shared::MakeRequest;
use fables_studio_shared::Only;
use fables_studio_shared::ScriptLine;
use fables_studio_shared::ScriptPage;
use fables_studio_shared::Shot;
use fables_studio_shared::StoryCard;
use fables_studio_shared::StoryPage;
use fables_studio_shared::WorldCard;
use fables_studio_shared::WorldPage;
use leptoskit::server::axum;

pub mod rpc;

/// The backend's own axum routes: everything under the repository's `out/`,
/// where the pictures, books and videos it makes are written, and the fonts
/// the books are set in, which the studio is set in too.
pub fn router<S>() -> axum::Router<S>
where
	S: Clone + Send + Sync + 'static,
{
	axum::Router::new()
		.merge(rpc::router())
		.nest_service("/out", leptoskit::server::static_files(&root().join("out")))
		.nest_service(
			"/fonts",
			leptoskit::server::static_files(&root().join("assets/fonts")),
		)
}

/// The fables repository the studio works in: `FABLES_ROOT` when it is set,
/// else the one this crate was built from.
pub fn root() -> PathBuf {
	std::env::var_os("FABLES_ROOT")
		.filter(|value| !value.is_empty())
		.map_or_else(
			|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
			PathBuf::from,
		)
}

/// Runs `work` on a blocking thread, so a long render never stalls the server,
/// and words its failure for the screen.
pub async fn run<T: Send + 'static>(
	work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T, String> {
	leptoskit::server::tokio::task::spawn_blocking(work)
		.await
		.map_err(|error| error.to_string())?
		.map_err(|error| format!("{error:#}"))
}

fn studio() -> Studio {
	Studio::new(&root())
}

/// Every world, by folder, each with its books' titles and a cover to show.
pub fn worlds() -> Result<Vec<WorldCard>> {
	let studio = studio();

	studio
		.worlds()?
		.into_iter()
		.map(|summary| {
			let report = studio.describe_world(&summary.folder)?;
			let stories = stories(&studio, &summary.folder, &report.stories)?;
			Ok(card(summary, &stories))
		})
		.collect()
}

/// A world's cast and books.
pub fn world(folder: &str) -> Result<WorldPage> {
	let studio = studio();
	let report = studio.describe_world(known_world(folder)?)?;
	let stories = stories(&studio, folder, &report.stories)?;

	Ok(WorldPage {
		card: card(report.summary, &stories),
		cast: report.cast.into_iter().map(|member| member.name).collect(),
		stories,
	})
}

/// A book: its script page by page, what has been made from it before,
/// and what is being made from it now.
pub fn story(folder: &str, story: &str) -> Result<StoryPage> {
	let studio = studio();
	let report = studio.describe_world(known_world(folder)?)?;
	let stories = stories(&studio, folder, &report.stories)?;
	let source = studio.read_story(folder, story).map_err(|_| {
		anyhow::anyhow!(
			"There's no book called “{story}” in {}.",
			report.summary.name
		)
	})?;
	let script = fables::story::parse(&source)
		.with_context(|| format!("in worlds/{folder}/stories/{story}/story.md"))?;
	let cast = report
		.cast
		.iter()
		.map(|member| (member.id.clone(), member.name.clone()))
		.collect::<HashMap<_, _>>();
	let now = SystemTime::now();
	let made = Make::ALL
		.into_iter()
		.filter_map(|make| found(&script.slug, make, now, written(folder, story)).transpose())
		.collect::<Result<Vec<_>>>()?;
	let making = MAKING
		.lock()
		.expect("the record of what is being made is never left poisoned")
		.get(&(folder.to_owned(), story.to_owned()))
		.map(|(make, since)| (*make, since.elapsed().as_secs() as u32));

	Ok(StoryPage {
		world: card(report.summary, &stories),
		card: story_card(&studio, folder, story)?,
		author: script.meta.author.clone(),
		dedication: script.meta.dedication.clone(),
		moral: script.meta.moral.clone(),
		pages: pages(&script, &source, &cast),
		made: made.into_iter().map(|(_, made)| made).collect(),
		making,
	})
}

/// `folder`, if `worlds/` has a world there, else a message for the screen.
fn known_world(folder: &str) -> Result<&str> {
	let known = studio()
		.worlds()?
		.into_iter()
		.any(|summary| summary.folder == folder);
	ensure!(known, "There's no world called “{folder}”.");
	Ok(folder)
}

fn stories(studio: &Studio, folder: &str, names: &[String]) -> Result<Vec<StoryCard>> {
	names
		.iter()
		.map(|story| story_card(studio, folder, story))
		.collect()
}

/// The script's pages as the library reads them: its words, and its stage
/// directions as written in `source`.
fn pages(script: &Story, source: &str, cast: &HashMap<String, String>) -> Vec<ScriptPage> {
	let written = source.lines().collect::<Vec<_>>();
	let as_written = |line: usize| {
		direction(
			written
				.get(line.saturating_sub(1))
				.map_or("", |line| line.trim()),
			cast,
		)
	};

	script
		.pages
		.iter()
		.map(|page| {
			ScriptPage {
				setting: page.setting.clone(),
				lines: page
					.beats
					.iter()
					.map(|beat| {
						match beat {
							Beat::Say { text, medium, .. } => {
								ScriptLine::Words {
									text: text.replace("**", ""),
									only: match medium {
										Medium::Both => None,
										Medium::BookOnly => Some(Only::Book),
										Medium::VideoOnly => Some(Only::Video),
									},
								}
							}
							Beat::Direct(direction) => as_written(direction.line),
							Beat::Pause { line, .. }
							| Beat::Sfx { line, .. }
							| Beat::Hold { line, .. }
							| Beat::Music { line, .. } => as_written(*line),
						}
					})
					.collect(),
			}
		})
		.collect()
}

/// A direction as the screen shows it: `@bogey x=0.26 pick grin` is Bogey
/// (by `cast`'s name for them), doing "pick, grin", at `x=0.26`.
fn direction(line: &str, cast: &HashMap<String, String>) -> ScriptLine {
	let mut words = line.split_whitespace();
	let Some(actor) = words.next().and_then(|first| first.strip_prefix('@')) else {
		return ScriptLine::Direction {
			who: None,
			doing: line.to_owned(),
			at: None,
		};
	};
	let (at, doing): (Vec<&str>, Vec<&str>) = words.partition(|word| word.contains('='));
	let id = actor.split('.').next().unwrap_or(actor);

	ScriptLine::Direction {
		who: Some(cast.get(id).cloned().unwrap_or_else(|| id.to_owned())),
		doing: doing.join(", "),
		at: (!at.is_empty()).then(|| at.join(" ")),
	}
}

/// A book, by world and book folder.
type Key = (String, String);

/// What is being made right now, by book, and since when.
static MAKING: LazyLock<Mutex<HashMap<Key, (Make, Instant)>>> = LazyLock::new(Mutex::default);

/// Marks a book as being made until it is dropped, however the making ends.
struct Making(Key);

impl Making {
	fn start(request: &MakeRequest) -> Result<Self> {
		let key = (request.world.clone(), request.story.clone());
		let mut making = MAKING
			.lock()
			.expect("the record of what is being made is never left poisoned");
		if let Some((make, _)) = making.get(&key) {
			anyhow::bail!(
				"The {} is still being made. Wait for it to finish, then try again.",
				make.noun()
			);
		}
		making.insert(key.clone(), (request.make, Instant::now()));
		Ok(Making(key))
	}
}

impl Drop for Making {
	fn drop(&mut self) {
		if let Ok(mut making) = MAKING.lock() {
			making.remove(&self.0);
		}
	}
}

/// Makes what was asked for, as the matching `fables` command would, and
/// shows what it made the same way as what was made before.
pub fn make(request: &MakeRequest) -> Result<Made> {
	let _making = Making::start(request)?;
	let studio = studio();
	let (world, story) = (request.world.as_str(), request.story.as_str());
	let (script, cast) = book(&studio, world, story)?;

	match request.make {
		Make::Proofs => drop(studio.render_book(world, story, &[Output::Proofs])?),
		Make::Storyboard => {
			drop(publish::storyboard(
				&script,
				&cast,
				&root().join("out"),
				false,
			)?)
		}
		Make::Preview => drop(studio.render_video(world, story, VideoShape::Landscape, true)?),
		Make::Ebook => drop(studio.render_book(world, story, &[Output::Ebook])?),
		Make::Print => drop(studio.render_book(world, story, &[Output::Print])?),
	}

	let (_, made) = found(
		&script.slug,
		request.make,
		SystemTime::now(),
		written(world, story),
	)?
	.with_context(|| {
		format!(
			"the {} was made, but not found under out/",
			request.make.noun()
		)
	})?;

	Ok(made)
}

/// When a book's script was last written.
fn written(folder: &str, story: &str) -> Option<SystemTime> {
	let path = root()
		.join("worlds")
		.join(folder)
		.join("stories")
		.join(story)
		.join("story.md");
	std::fs::metadata(path).ok()?.modified().ok()
}

/// The latest `make` found under the book's `out/` folder, with when it was
/// made and whether the script was `written` since, or `None` if it has
/// never been made.
fn found(
	slug: &str,
	make: Make,
	now: SystemTime,
	written: Option<SystemTime>,
) -> Result<Option<(SystemTime, Made)>> {
	let book = root().join("out").join(slug);
	let Ok(editions) = std::fs::read_dir(&book) else {
		return Ok(None);
	};
	// A book drawn in several page styles has a folder for each: the newest wins.
	let newest = editions
		.filter_map(|entry| Some(entry.ok()?.path().join(make.folder())))
		.filter_map(|dir| Some((std::fs::metadata(&dir).ok()?.modified().ok()?, dir)))
		.max_by_key(|(at, _)| *at);
	let Some((_, dir)) = newest else {
		return Ok(None);
	};
	let mut paths = std::fs::read_dir(&dir)?
		.filter_map(|entry| Some(entry.ok()?.path()))
		.filter(|path| path.is_file())
		.collect::<Vec<_>>();
	if paths.is_empty() {
		return Ok(None);
	}
	// Pages are numbered, so their names sort; storyboard boards are
	// `storyboard.png`, then `storyboard-2.png` on, up past `-9`.
	paths.sort_by_key(|path| {
		let name = file_name(path);
		let board = make == Make::Storyboard;
		(
			board && name.contains('-'),
			if board { name.len() } else { 0 },
			name,
		)
	});
	let at = paths
		.iter()
		.filter_map(|path| std::fs::metadata(path).ok()?.modified().ok())
		.max()
		.unwrap_or(now);
	let mut files = Vec::new();
	let mut pictures = Vec::new();
	let mut shots = Vec::new();

	for path in &paths {
		let link = link(path)?;
		let name = link.file.as_str();
		if make == Make::Storyboard && name.ends_with(".md") {
			shots = shot_list(&std::fs::read_to_string(path)?);
		}
		if is_picture(name) && !name.starts_with("contact-sheet") {
			pictures.push(link);
		} else {
			files.push(link);
		}
	}

	Ok(Some((
		at,
		Made {
			make,
			when: ago(now.duration_since(at).unwrap_or_default().as_secs()),
			behind: written.is_some_and(|written| written > at),
			folder: dir
				.strip_prefix(root())
				.map(|folder| format!("{}/", folder.display()))
				.unwrap_or_default(),
			files,
			pictures,
			shots,
		},
	)))
}

/// A storyboard's shot list, from the Markdown table `fables storyboard`
/// writes: one row a shot, its columns named in the header row.
fn shot_list(table: &str) -> Vec<Shot> {
	let rows = table
		.lines()
		.filter(|line| line.trim_start().starts_with('|'))
		.map(|line| {
			line.trim()
				.trim_matches('|')
				.split('|')
				.map(|cell| cell.trim().to_owned())
				.collect::<Vec<_>>()
		})
		// The row under the header is only dashes.
		.filter(|cells| {
			!cells
				.iter()
				.all(|cell| cell.chars().all(|ch| ch == '-' || ch == ':'))
		})
		.collect::<Vec<_>>();
	let Some((header, rows)) = rows.split_first() else {
		return Vec::new();
	};
	let column = |name: &str| header.iter().position(|cell| cell == name);
	let (at, length, framing, spoken) = (
		column("at"),
		column("length"),
		column("shot"),
		column("spoken"),
	);
	let cell = |row: &[String], index: Option<usize>| {
		index
			.and_then(|index| row.get(index))
			.filter(|cell| cell.as_str() != "—")
			.cloned()
	};

	rows.iter()
		.map(|row| {
			Shot {
				at: cell(row, at).unwrap_or_default(),
				length: cell(row, length).unwrap_or_default(),
				framing: cell(row, framing),
				spoken: cell(row, spoken).unwrap_or_default().replace(" / ", " "),
			}
		})
		.collect()
}

fn is_picture(name: &str) -> bool {
	[".png", ".jpg", ".jpeg"]
		.iter()
		.any(|extension| name.to_ascii_lowercase().ends_with(extension))
}

fn file_name(path: &Path) -> String {
	path.file_name()
		.map(|name| name.to_string_lossy().into_owned())
		.unwrap_or_default()
}

/// What a file the library makes is, from its name: `04-story-01.png` is
/// "Page 1", `stinky-interior.pdf` the "Interior PDF".
fn describe(file: &str) -> String {
	let (stem, extension) = file.rsplit_once('.').unwrap_or((file, ""));
	let named = |name: &str| name.to_owned();

	match extension {
		"epub" => return named("ePub"),
		"mp4" => return named("Preview video"),
		"md" => return named("Shot list"),
		"txt" if stem.starts_with("kdp") => return named("KDP setup notes"),
		"pdf" if stem.ends_with("-interior") => return named("Interior PDF"),
		"pdf" if stem.ends_with("-cover") => return named("Cover PDF"),
		"jpg" if stem == "cover" => return named("Store cover"),
		_ => {}
	}
	if stem == "contact-sheet" {
		return named("Contact sheet");
	}
	if let Some(board) = stem.strip_prefix("storyboard") {
		return format!(
			"Board {}",
			board.trim_start_matches('-').parse().unwrap_or(1)
		);
	}

	// Proof pages are numbered: `01-front-cover`, `04-story-01`.
	let name = stem
		.split_once('-')
		.filter(|(number, _)| number.chars().all(|ch| ch.is_ascii_digit()))
		.map_or(stem, |(_, name)| name);
	if let Some(page) = name.strip_prefix("story-") {
		return format!("Page {}", page.trim_start_matches('0'));
	}
	let words = name.replace('-', " ");
	let mut chars = words.chars();
	chars
		.next()
		.map(|first| first.to_uppercase().chain(chars).collect())
		.unwrap_or_else(|| file.to_owned())
}

/// `seconds` ago, in words.
fn ago(seconds: u64) -> String {
	let (count, unit) = match seconds {
		0..60 => return "just now".to_owned(),
		60..3_600 => (seconds / 60, "minute"),
		3_600..86_400 => (seconds / 3_600, "hour"),
		_ => (seconds / 86_400, "day"),
	};
	let plural = if count == 1 { "" } else { "s" };
	format!("{count} {unit}{plural} ago")
}

fn card(summary: WorldSummary, stories: &[StoryCard]) -> WorldCard {
	WorldCard {
		folder: summary.folder,
		name: summary.name,
		style: summary.style,
		about: summary.about,
		books: stories.len(),
		cover: stories.iter().find_map(|story| story.cover.clone()),
		latest: stories
			.iter()
			.filter(|story| story.made_at.is_some())
			.max_by_key(|story| story.made_at)
			.cloned(),
		titles: stories.iter().map(|story| story.title.clone()).collect(),
		only: match stories {
			[story] => Some(story.folder.clone()),
			_ => None,
		},
	}
}

fn story_card(studio: &Studio, folder: &str, story: &str) -> Result<StoryCard> {
	let script = fables::story::parse(&studio.read_story(folder, story)?)
		.with_context(|| format!("in worlds/{folder}/stories/{story}/story.md"))?;
	let made_at = made_at(&script.slug);
	let since = |at: SystemTime| SystemTime::now().duration_since(at).unwrap_or_default();

	Ok(StoryCard {
		folder: story.to_owned(),
		cover: cover(&script.slug),
		made_at: made_at.map(|at| {
			at.duration_since(SystemTime::UNIX_EPOCH)
				.unwrap_or_default()
				.as_secs()
		}),
		made_when: made_at.map(|at| ago(since(at).as_secs())),
		title: script.meta.title,
		subtitle: script.meta.subtitle,
		blurb: script.meta.blurb,
	})
}

/// When anything was last made from the book `slug`: the newest of its
/// `out/<slug>/<style>/<kind>/` folders.
fn made_at(slug: &str) -> Option<SystemTime> {
	std::fs::read_dir(root().join("out").join(slug))
		.ok()?
		.filter_map(|style| std::fs::read_dir(style.ok()?.path()).ok())
		.flatten()
		.filter_map(|kind| kind.ok()?.metadata().ok()?.modified().ok())
		.max()
}

/// The newest front-cover proof of the book `slug`, if proofs were made.
fn cover(slug: &str) -> Option<Link> {
	std::fs::read_dir(root().join("out").join(slug))
		.ok()?
		.filter_map(|entry| Some(entry.ok()?.path().join("proofs/01-front-cover.png")))
		.filter_map(|path| Some((std::fs::metadata(&path).ok()?.modified().ok()?, path)))
		.max_by_key(|(at, _)| *at)
		.and_then(|(_, path)| link(&path).ok())
}

/// A world's book, loaded with its cast and furnished by its world, as the
/// command line loads it.
fn book(studio: &Studio, folder: &str, story: &str) -> Result<(Story, fables::cast::Cast)> {
	let world = studio.world(folder)?;
	let path = world::under(&world.stories(), "story", Path::new(story).join("story.md"))?;
	ensure!(path.is_file(), "{} has no story `{story}`", world.name);
	let mut script = Story::load(&path)?;
	world.furnish(&mut script)?;
	let cast = world.cast_for(&script)?;

	Ok((script, cast))
}

/// Where the studio serves a file under `out/`, and what the file is. The
/// query names when it was made, so a browser never shows an older render
/// of the same file.
fn link(path: &Path) -> Result<Link> {
	let out = root().join("out");
	let relative = path
		.strip_prefix(&out)
		.with_context(|| format!("{} is not under out/", path.display()))?;
	let made = std::fs::metadata(path)
		.and_then(|meta| meta.modified())
		.ok()
		.and_then(|time| time.duration_since(SystemTime::UNIX_EPOCH).ok())
		.map_or(0, |since| since.as_millis());
	let parts = relative
		.components()
		.map(|part| part.as_os_str().to_string_lossy().into_owned())
		.collect::<Vec<_>>();
	let file = parts.last().cloned().unwrap_or_default();

	// Story pages are numbered after the front matter: `04-story-01.png`.
	let page = file
		.split_once("-story-")
		.and_then(|(_, page)| page.split('.').next()?.parse().ok());

	Ok(Link {
		label: describe(&file),
		page,
		file,
		href: format!("/out/{}?v={made}", parts.join("/")),
	})
}
