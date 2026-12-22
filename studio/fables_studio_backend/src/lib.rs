//! The studio's server side: the fables library, run on this machine, over the
//! repository the studio sits in. Kept out of the browser bundle.
//!
//! The screens reach it through the server functions in the app's `api`
//! module; [`router`] serves what it makes under `/out/`, and [`rpc::health`]
//! answers `GET /api/health`.

use std::path::Path;
use std::path::PathBuf;
use std::time::Instant;
use std::time::SystemTime;

use anyhow::Context;
use anyhow::Result;
use anyhow::ensure;
use fables::publish;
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
use fables_studio_shared::StoryCard;
use fables_studio_shared::StoryPage;
use fables_studio_shared::WorldCard;
use fables_studio_shared::WorldPage;
use leptoskit::server::axum;

pub mod rpc;

/// The backend's own axum routes: everything under the repository's `out/`,
/// where the pictures, books and videos it makes are written.
pub fn router<S>() -> axum::Router<S>
where
	S: Clone + Send + Sync + 'static,
{
	axum::Router::new().nest_service("/out", leptoskit::server::static_files(&root().join("out")))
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

/// Every world, by folder.
pub fn worlds() -> Result<Vec<WorldCard>> {
	Ok(studio().worlds()?.into_iter().map(card).collect())
}

/// A world's cast and books.
pub fn world(folder: &str) -> Result<WorldPage> {
	let studio = studio();
	let report = studio.describe_world(folder)?;
	let stories = report
		.stories
		.iter()
		.map(|story| story_card(&studio, folder, story))
		.collect::<Result<_>>()?;

	Ok(WorldPage {
		card: card(report.summary),
		cast: report.cast.into_iter().map(|member| member.name).collect(),
		stories,
	})
}

/// A book's script.
pub fn story(folder: &str, story: &str) -> Result<StoryPage> {
	let studio = studio();
	let report = studio.describe_world(folder)?;

	Ok(StoryPage {
		world: card(report.summary),
		card: story_card(&studio, folder, story)?,
		script: studio.read_story(folder, story)?,
	})
}

/// Makes what was asked for, as the matching `fables` command would, and
/// says where it went.
pub fn make(request: &MakeRequest) -> Result<Made> {
	let started = Instant::now();
	let studio = studio();
	let (world, story) = (request.world.as_str(), request.story.as_str());
	let mut files = Vec::new();
	let mut pictures = Vec::new();
	let mut notes = None;

	match request.make {
		Make::Proofs => {
			let (rendered, _) = studio.render_book(world, story, &[Output::Proofs])?;
			let dir = root().join(rendered.files.first().context("no proofs were made")?);
			let mut pages = std::fs::read_dir(&dir)
				.with_context(|| format!("could not read {}", dir.display()))?
				.filter_map(|entry| Some(entry.ok()?.path()))
				.filter(|path| path.extension().is_some_and(|ext| ext == "png"))
				.collect::<Vec<_>>();
			pages.sort();

			for page in pages {
				if page.file_stem().is_some_and(|stem| stem == "contact-sheet") {
					files.push(link(&page)?);
				} else {
					pictures.push(link(&page)?);
				}
			}
		}
		Make::Storyboard => {
			let (script, cast) = book(&studio, world, story)?;
			let board = publish::storyboard(&script, &cast, &root().join("out"), false)?;
			pictures = board
				.images
				.iter()
				.map(|path| link(path))
				.collect::<Result<_>>()?;
			files.push(link(&board.list)?);
			notes = Some(board.text);
		}
		Make::Preview => {
			let rendered = studio.render_video(world, story, VideoShape::Landscape, true)?;
			files = links(&rendered.files)?;
		}
		Make::Ebook => {
			files = links(&studio.render_book(world, story, &[Output::Ebook])?.0.files)?;
		}
		Make::Print => {
			files = links(&studio.render_book(world, story, &[Output::Print])?.0.files)?;
		}
	}

	Ok(Made {
		make: request.make,
		seconds: started.elapsed().as_secs_f32(),
		files,
		pictures,
		notes,
	})
}

fn card(summary: WorldSummary) -> WorldCard {
	WorldCard {
		folder: summary.folder,
		name: summary.name,
		style: summary.style,
		about: summary.about,
	}
}

fn story_card(studio: &Studio, folder: &str, story: &str) -> Result<StoryCard> {
	let script = fables::story::parse(&studio.read_story(folder, story)?)
		.with_context(|| format!("in worlds/{folder}/stories/{story}/story.md"))?;

	Ok(StoryCard {
		folder: story.to_owned(),
		title: script.meta.title,
	})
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

fn links(files: &[String]) -> Result<Vec<Link>> {
	files.iter().map(|file| link(&root().join(file))).collect()
}

/// Where the studio serves a file under `out/`. The query names when it was
/// made, so a browser never shows an older render of the same file.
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

	Ok(Link {
		label: parts.last().cloned().unwrap_or_default(),
		href: format!("/out/{}?v={made}", parts.join("/")),
	})
}
