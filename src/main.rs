//! The `fables` command line.

use std::io::Write as _;
use std::path::Path;
use std::path::PathBuf;
use std::time::Instant;

use anyhow::Context;
use anyhow::Result;
use clap::Parser;
use clap::Subcommand;
use fables::art::pack::StylePack;
use fables::art::parts::Level;
use fables::art::parts::Parts;
use fables::art::settings::built_in_names;
use fables::art::style::Style;
use fables::art::style::StyleName;
use fables::book;
use fables::cast::Cast;
use fables::guide;
use fables::press;
use fables::publish;
use fables::raster;
use fables::story::Story;
use fables::studio::BuildName;
use fables::studio::CharacterBrief;
use fables::studio::Colours;
use fables::studio::Frames;
use fables::studio::Image;
use fables::studio::PartData;
use fables::studio::PhysiqueName;
use fables::studio::SettingWeather;
use fables::studio::SheetKind;
use fables::studio::Studio;
use fables::studio::VideoShape;
use fables::studio::VoiceChoice;
use fables::studio::WorldBrief;
use fables::video::frames::Format;
use fables::world::World;

/// Writes a line of the command's output, returning its error instead of panicking the way
/// `println!` does.
///
/// The reader can go away before the command has finished: `fables style list | head -1` closes
/// the pipe after its one line. [`main`] treats that broken pipe as the end of the job.
fn say(line: std::fmt::Arguments<'_>) -> Result<()> {
	writeln!(std::io::stdout().lock(), "{line}")?;
	Ok(())
}

/// Writes a line of output through [`say`].
macro_rules! say {
	($($arg:tt)*) => {
		say(format_args!($($arg)*))
	};
}

/// Turn a picture-book script into proofs, an ePub, KDP print files and narrated videos.
///
/// Every command that takes a story also takes a folder of books (e.g. a world's `stories/`), or a
/// world folder, and builds each `story.md` inside it.
///
/// New here? `fables guide` goes from nothing to a finished book, step by step.
#[derive(Parser)]
#[command(version, about)]
struct Cli {
	#[command(subcommand)]
	command: Command,
	/// Draw in these page skins instead of the script's own: riso, tv, bold, cut-paper, crayon,
	/// storybook, clear, shadow, card, a comma-separated list (bold,tv), or all. Each skin renders into its
	/// own folder. For the drawing styles figures are built with (chibi, clear-line…), see
	/// `fables style list`.
	#[arg(long, global = true)]
	style: Option<String>,
	/// The world to work in: a folder with a world.toml. Defaults to the nearest world above the
	/// script (or the current folder), or the only one in a `worlds/` folder here.
	#[arg(long, global = true)]
	world: Option<PathBuf>,
	/// The folder whose `worlds/` the studio works in (default: the current folder).
	#[arg(long, global = true, default_value = ".")]
	root: PathBuf,
}

#[derive(Subcommand)]
enum Command {
	/// How to make a character, a book and a cartoon, step by step, and the director's guide.
	///
	/// Example: `fables guide staging`
	Guide {
		/// A page of the director's guide: overview, story, staging, camera, light, acting,
		/// mixing, sound or workflow. Leave it out for the steps.
		topic: Option<String>,
	},
	/// Start a new book from a story flow, or from the world's recipe.
	New {
		/// The book (and its star's) name, e.g. "Bogey `McBogeyface`".
		title: String,
		/// The cast id of the star, from the world's cast.toml.
		#[arg(long)]
		star: String,
		/// The cast id of the second character, for a flow that stages two or a crowd.
		#[arg(long)]
		friend: Option<String>,
		/// The story flow to start from, from `fables flow list` (default: the world's
		/// recipe.md, or three-tries when it has none).
		#[arg(long)]
		flow: Option<String>,
		/// The author on the title page. Defaults to the world's `author` in world.toml.
		#[arg(long)]
		author: Option<String>,
		/// Where books live (default: the world's stories/ folder).
		#[arg(long)]
		dir: Option<PathBuf>,
	},
	/// Choose a story flow: a laid-out shape a new book can start from.
	#[command(visible_alias = "flows")]
	Flow {
		#[command(subcommand)]
		action: FlowAction,
	},
	/// List the worlds, look at one, or start one.
	World {
		#[command(subcommand)]
		action: WorldAction,
	},
	/// Add a character to a world's cast.
	Character {
		#[command(subcommand)]
		action: Box<CharacterAction>,
	},
	/// List the settings and lights a world's pages can use, look at one, or start one of its own.
	Setting {
		#[command(subcommand)]
		action: SettingAction,
	},
	/// List the camera's vocabulary: shot sizes, moves, arrivals and page transitions.
	Shot {
		#[command(subcommand)]
		action: ShotAction,
	},
	/// Check a script for mistakes without rendering anything.
	Check { story: PathBuf },
	/// Critique a script the way a director would: findings with line numbers and suggestions,
	/// never a refusal.
	Review {
		story: PathBuf,
		#[arg(long, default_value = "out")]
		out: PathBuf,
	},
	/// Render every page as a PNG plus a contact sheet.
	Proofs {
		story: PathBuf,
		#[arg(long, default_value = "out")]
		out: PathBuf,
	},
	/// Build the fixed-layout ePub and the store cover image.
	Ebook {
		story: PathBuf,
		#[arg(long, default_value = "out")]
		out: PathBuf,
	},
	/// Build the KDP paperback interior and cover PDFs.
	Print {
		story: PathBuf,
		#[arg(long, default_value = "out")]
		out: PathBuf,
	},
	/// Build everything for the book: proofs, ePub and print files.
	Book {
		story: PathBuf,
		#[arg(long, default_value = "out")]
		out: PathBuf,
	},
	/// Draw the same pages in every page skin, side by side, to choose a look.
	Styles {
		story: PathBuf,
		#[arg(long, default_value = "out")]
		out: PathBuf,
	},
	/// Render reference sheets: the whole cast, one character's moods, and every setting.
	Sheets {
		/// Also draw every mood for this cast member.
		#[arg(long)]
		moods: Option<String>,
		/// Outline, on every setting of the places sheet, where a typical text card and the
		/// actors sit.
		#[arg(long)]
		zones: bool,
		#[arg(long, default_value = "out")]
		out: PathBuf,
	},
	/// Check a character's rig: a sheet of stances and gaits with the skeleton, and a motion test video.
	Rig {
		/// The cast id to test, e.g. stinky.
		id: String,
		/// Move the way another drawing style moves, e.g. manga (default: the character's own).
		#[arg(long)]
		motion: Option<String>,
		#[arg(long, default_value = "out")]
		out: PathBuf,
	},
	/// Work with authored puppets' part files (the world's `puppets/`).
	Puppet {
		#[command(subcommand)]
		action: PuppetAction,
	},
	/// Work with props (the world's `props/`): what a character can hold or stand on stage.
	Prop {
		#[command(subcommand)]
		action: PropAction,
	},
	/// Cast and hear voices: the providers, the voices, and a line in a character's voice.
	Voice {
		#[command(subcommand)]
		action: VoiceAction,
	},
	/// Work with drawing styles (`styles/`): the finish, bodies and kit puppets are drawn with.
	#[command(name = "style")]
	DrawingStyle {
		#[command(subcommand)]
		action: StyleAction,
	},
	/// Narrate and animate the story as MP4 videos.
	Video {
		story: PathBuf,
		#[arg(long, default_value = "out")]
		out: PathBuf,
		/// Which shapes to render.
		#[arg(long, value_enum, default_value = "both")]
		format: Shape,
		/// Half resolution at 15 fps, for checking timing quickly.
		#[arg(long)]
		preview: bool,
	},
	/// Draw the video's camera plan as a comic strip and write its shot list.
	Storyboard {
		story: PathBuf,
		#[arg(long, default_value = "out")]
		out: PathBuf,
		/// Which shape's camera plan to draw.
		#[arg(long, value_enum, default_value = "landscape")]
		format: Shape,
		/// Write the director's shots into the script as editable `@camera` directions, in the
		/// `--format` shape's plan. Name pages to pin only them: `--pin page=3,5`.
		#[arg(long, num_args = 0..=1, default_missing_value = "all")]
		pin: Option<String>,
		/// Remove the directions a previous `--pin` wrote.
		#[arg(long)]
		unpin: bool,
	},
	/// Hold the storyboard's shots for their real durations over the soundtrack: an animatic
	/// that judges timing in seconds rather than rendering every frame.
	Animatic {
		story: PathBuf,
		#[arg(long, default_value = "out")]
		out: PathBuf,
		/// Which shape to cut.
		#[arg(long, value_enum, default_value = "landscape")]
		format: Shape,
		/// Leave every line silent, timed by its estimate: nothing is recorded, so it needs no
		/// voice at all. Without it, a line whose voice cannot record here is silent anyway.
		#[arg(long)]
		silent: bool,
	},
	/// Look at moments of the video as one picture, without rendering it: up to twelve frames,
	/// with their times estimated and no voice recorded.
	///
	/// Example: `fables frames story.md --at 3.5,12`
	Frames {
		story: PathBuf,
		/// The seconds to look at, from the start of the video, e.g. 3.5,12.
		#[arg(long, value_delimiter = ',', required_unless_present = "every")]
		at: Vec<f32>,
		/// Look every so many seconds instead.
		#[arg(long, value_name = "SECONDS", conflicts_with = "at")]
		every: Option<f32>,
		/// Which shape to look at.
		#[arg(long, value_enum, default_value = "landscape")]
		format: Shape,
		#[arg(long, default_value = "out")]
		out: PathBuf,
	},
	/// Build the book and both videos.
	All {
		story: PathBuf,
		#[arg(long, default_value = "out")]
		out: PathBuf,
	},
}

#[derive(Subcommand)]
enum FlowAction {
	/// List the story flows: what each is for, how many characters it stages and its length.
	List,
	/// Show a flow's beats as a table.
	///
	/// Example: `fables flow show three-tries`
	Show {
		/// The flow's name, from `fables flow list`.
		name: String,
	},
}

#[derive(Subcommand)]
enum WorldAction {
	/// List the worlds under `worlds/`: folder, drawing style, name and what each is about.
	List,
	/// Show a world: its style, narrator, cast and books, and who its books can invite from the
	/// worlds beside it.
	///
	/// Example: `fables world show mumbleton`
	Show {
		/// The world's folder, from `fables world list` (default: the world you are in, or
		/// `--world`).
		folder: Option<String>,
	},
	/// Start a world: a world.toml, an empty cast with a commented example, and stories/.
	///
	/// Example: `fables world new "Teacup Lane" --style chibi --author "Ifiok Jr."`
	New {
		/// The world's name, e.g. "Teacup Lane". Its folder is the name as a slug.
		name: String,
		/// The drawing style its folk are drawn in, from `fables style list`.
		#[arg(long)]
		style: String,
		/// A sentence or two on the world: where it is, its rule, its tone.
		#[arg(long)]
		about: Option<String>,
		/// The author credited in its books, unless a book names its own.
		#[arg(long)]
		author: Option<String>,
	},
}

#[derive(Subcommand)]
enum CharacterAction {
	/// Add a character to the world's cast, in their own colours.
	///
	/// Example: `fables character new pip --name "Pip Pocket" --top teal --draw`
	New(Box<NewCharacter>),
	/// Check a character's parts: the same check as `fables puppet check`.
	Check {
		/// The cast id to check; leave it out to check every person drawn from parts.
		id: Option<String>,
	},
}

/// A skin tone picked from the id, so the same id always gets the same one and a cast
/// made without `--skin` is not all one colour.
fn default_skin(id: &str) -> &'static str {
	let tones = fables::art::palette::SKIN_TONES;
	tones[(fables::art::seed_of(id) >> 20) as usize % tones.len()]
}

// What `fables character new` takes; boxed, so the other actions stay small.
#[derive(clap::Args)]
struct NewCharacter {
	/// The cast id scripts use after `@`: lowercase letters, digits and hyphens.
	id: String,
	/// Their full name, e.g. "Pip Pocket".
	#[arg(long)]
	name: String,
	/// kid or grown-up.
	#[arg(long, default_value = "kid", value_parser = ["kid", "grown-up"])]
	kind: String,
	/// Who they are, in a sentence.
	#[arg(long)]
	about: Option<String>,
	/// The habit their tale is about, in a sentence.
	#[arg(long)]
	habit: Option<String>,
	/// The name they were born with, before their habit gave them a new one.
	#[arg(long)]
	born: Option<String>,
	/// Something extra from the style's kit, e.g. glasses, freckles, lashes or bow. Repeat it for
	/// more than one.
	#[arg(long = "extra")]
	extras: Vec<String>,
	/// Their skin: a palette name or #rrggbb. The palette names that read as skin are
	/// cream, sand, toffee and cocoa; left out, one of those is picked from the id, the
	/// same one every time. Any colour is allowed. The palette: paper, ink, white, tangerine, sunflower, mustard, bubblegum,
	/// flamingo, blush, tomato, teal, mint, ice, sky, cornflower, grape, lilac, leaf, meadow,
	/// moss, bog, cocoa, toffee, sand, plum, slate, night, cream.
	#[arg(long)]
	skin: Option<String>,
	/// Their hair's colour: a palette name (see --skin) or #rrggbb (default: plum).
	#[arg(long = "hair-colour")]
	hair_colour: Option<String>,
	/// Their top's colour: a palette name (see --skin) or #rrggbb (default: teal).
	#[arg(long)]
	top: Option<String>,
	/// The colour of the top's trim and pattern: a palette name (see --skin) or #rrggbb
	/// (default: cream).
	#[arg(long)]
	trim: Option<String>,
	/// Their trousers' or skirt's colour: a palette name (see --skin) or #rrggbb (default:
	/// night).
	#[arg(long)]
	bottom: Option<String>,
	/// Their shoes' colour: a palette name (see --skin) or #rrggbb (default: ink).
	#[arg(long)]
	shoes: Option<String>,
	/// Their eyes' colour: a palette name (see --skin) or #rrggbb (default: cocoa).
	#[arg(long)]
	eyes: Option<String>,
	/// The pattern on the top, in the trim colour: plain, stripes, dots or star.
	#[arg(long)]
	pattern: Option<String>,
	/// A hairdo their style draws on their body (`fables style describe` lists them). Left
	/// out, one is picked from their id.
	#[arg(long)]
	hair: Option<String>,
	/// How heavily built they are. Left out, one is picked from their id.
	#[arg(long, value_parser = ["slim", "plain", "stout"])]
	build: Option<String>,
	/// Brows their style draws; left out, the style's own.
	#[arg(long)]
	brows: Option<String>,
	/// A nose their style draws, or `none`; left out, the style's own.
	#[arg(long)]
	nose: Option<String>,
	/// Also write their part file from the style's template, so it can be redrawn. The
	/// part file then draws their hair, brows and nose, so the cast file notes them in a
	/// comment instead of naming them.
	#[arg(long)]
	draw: bool,
}

#[derive(Subcommand)]
enum SettingAction {
	/// Start a world's own setting, blank or from a setting it already uses.
	///
	/// Example: `fables setting new harbour --from park --about "The harbour wall"`
	New {
		/// The setting's name, as a page heading uses it (`# harbour`).
		name: String,
		/// A setting to start from, to repaint it; leave out for a sky over the ground.
		#[arg(long)]
		from: Option<String>,
		/// A line on what the place is (default: the name in words).
		#[arg(long)]
		about: Option<String>,
	},
	/// List every setting the world's pages can use (its own and the built-in ones), every
	/// light, and the pose and mood words a direction takes. For props, `fables prop list`.
	List,
	/// Render a setting, by day or night, wilted or not.
	///
	/// Example: `fables setting sheet park --night`
	Sheet {
		/// The setting's name, from `fables setting list`.
		name: String,
		/// Draw it at night.
		#[arg(long)]
		night: bool,
		/// How far its plants have wilted, from 0 to 1.
		#[arg(long, default_value_t = 0.0)]
		wilt: f32,
		#[arg(long, default_value = "out")]
		out: PathBuf,
	},
}

#[derive(Subcommand)]
enum ShotAction {
	/// List what `@camera` and `transition=` can say: shot sizes, camera moves, how the camera
	/// arrives, and page transitions, with a sentence on each.
	List,
}

#[derive(Subcommand)]
enum PuppetAction {
	/// Check part files against the parts a figure is drawn with: missing parts, views without
	/// their pair, parts that swap instead of blending, names no figure uses, and parts that
	/// come apart when the figure is posed on its own body (a head clear of the torso, an arm or
	/// leg starting outside it).
	Check {
		/// The cast id to check; leave it out to check every person drawn from parts, their own
		/// part file or their style's template for their body.
		id: Option<String>,
	},
	/// Start a cast member's part file to redraw part by part, from the style's template or
	/// another puppet's drawings, and point their cast entry at it.
	///
	/// Every style has two bodies, a kid and a grown-up, and a template drawn for each: a cast
	/// member with `kind = "grown-up"` starts from the grown-up's torso, sleeves and legwear, cut
	/// for the taller body; anyone else starts from the kid's.
	///
	/// Example: `fables puppet template pip`
	Template {
		/// The cast id the file is for, e.g. bogey. Its `kind` in the cast file (`kid` or
		/// `grown-up`) picks the body the template is drawn for.
		id: String,
		/// The cast member whose drawings to start from (default: the style's template).
		#[arg(long)]
		from: Option<String>,
	},
	/// Print a character's parts as path data: their own (or their style's template) and the
	/// kit's, marked.
	///
	/// Example: `fables puppet parts pip head.front ear`
	Parts {
		/// The cast id, e.g. stinky.
		id: String,
		/// Parts to read; leave empty for all their own parts.
		parts: Vec<String>,
	},
	/// Write, replace or remove a character's parts. The whole figure is checked first: a change
	/// that would break it is refused with the findings.
	///
	/// Example: `fables puppet set pip ear --d "M0 -20 C-16 -32 -36 -20 -34 2 Z"`
	Set {
		/// The cast id, e.g. stinky.
		id: String,
		/// The part to write, e.g. hair.front, with `--d`.
		part: Option<String>,
		/// SVG path data for the part.
		#[arg(long, value_name = "PATH")]
		d: Option<String>,
		/// An SVG file of several parts, each path's id its name.
		#[arg(long, value_name = "FILE")]
		file: Option<PathBuf>,
		/// One of their own parts to remove, so the kit's drawing is used again (or an optional
		/// part goes). Repeat it for more than one.
		#[arg(long, value_name = "PART")]
		remove: Vec<String>,
	},
	/// Render a character: the model sheet, and every part front-on, half-turned and
	/// three-quarters.
	Sheet {
		/// The cast id, e.g. stinky.
		id: String,
		/// Also draw every mood.
		#[arg(long)]
		moods: bool,
		#[arg(long, default_value = "out")]
		out: PathBuf,
	},
}

#[derive(Subcommand)]
enum PropAction {
	/// Every prop the world can use, with where it comes from, its hands, its carry and its grip.
	List,
	/// Start a world's own prop to redraw, from a built-in or another prop.
	New {
		/// The prop's name: lowercase words joined by hyphens.
		name: String,
		/// A prop to start from (to redraw it); leave it out for a plain shape.
		#[arg(long)]
		from: Option<String>,
		/// A line on what the thing is.
		#[arg(long, default_value = "")]
		about: String,
	},
	/// Render a prop on its own, with its grip.
	Sheet {
		/// The prop's name, from `fables prop list`.
		name: String,
		#[arg(long, default_value = "out")]
		out: PathBuf,
	},
}

#[derive(Subcommand)]
enum VoiceAction {
	/// The voice providers, and which can speak right now.
	Providers,
	/// The voices a provider can use: the macOS voices for `say` (the default), or your
	/// `ElevenLabs` library with `--provider elevenlabs`.
	List {
		/// `say` or `elevenlabs`.
		#[arg(long, default_value = "say")]
		provider: String,
		/// `ElevenLabs` only: voices whose name, description or labels match.
		#[arg(long)]
		search: Option<String>,
	},
	/// Give a character their own voice, replacing any they had.
	///
	/// Example: `fables voice cast pip --provider say --name Daniel`
	Cast(Box<CastVoice>),
	/// Design `ElevenLabs` voices for a cast member (or `narrator`) from a casting note, and save
	/// the previews to listen to. Keep one with `fables voice keep`.
	Design {
		/// A cast id, or `narrator`.
		who: String,
		/// A casting note: "A warm, gravelly grandad with a soft Welsh lilt, slow and kind".
		description: String,
		/// A line of 100 to 1,000 characters for the previews to read; left out, `ElevenLabs`
		/// writes one.
		#[arg(long)]
		sample: Option<String>,
		#[arg(long, default_value = "out")]
		out: PathBuf,
	},
	/// Keep a designed voice by its number: it joins your `ElevenLabs` library and becomes the
	/// character's voice in the cast file, with their old macOS voice as the fallback. For
	/// `narrator`, prints the `world.toml` table to paste instead.
	Keep {
		/// A cast id, or `narrator`.
		who: String,
		/// The preview's number from `fables voice design`.
		number: usize,
		#[arg(long, default_value = "out")]
		out: PathBuf,
	},
	/// Speak a line in a cast member's voice (or `narrator`), and save it as a WAV.
	Audition {
		/// A cast id, or `narrator`.
		who: String,
		line: String,
		/// A mood to deliver it in, e.g. cross.
		#[arg(long)]
		mood: Option<String>,
		#[arg(long, default_value = "out")]
		out: PathBuf,
	},
}

// What `fables voice cast` takes; boxed, so the other actions stay small.
#[derive(clap::Args)]
struct CastVoice {
	/// The cast id, e.g. pip.
	id: String,
	/// Who speaks: say, command, elevenlabs, openai, cartesia or hume (`fables voice providers`
	/// says which are ready).
	#[arg(long)]
	provider: String,
	/// A macOS voice for `say` (`fables voice list`), or a built-in voice for `openai`.
	#[arg(long)]
	name: Option<String>,
	/// The provider's voice id, for `elevenlabs`, `cartesia` and `hume`.
	#[arg(long = "voice-id")]
	voice_id: Option<String>,
	/// The provider's model, if not its default.
	#[arg(long)]
	model: Option<String>,
	/// How they talk, as acting direction, for `openai` and `hume`: "A cheeky six-year-old, loud
	/// and bouncy". The cast file calls it `style`.
	#[arg(long)]
	acting: Option<String>,
	/// Words per minute, for `say`.
	#[arg(long)]
	rate: Option<u32>,
	/// `elevenlabs`: 0 to 1; lower is more expressive, higher steadier.
	#[arg(long)]
	stability: Option<f32>,
	/// `elevenlabs`: 0 to 1, how closely a take keeps to the voice's own sound.
	#[arg(long)]
	similarity: Option<f32>,
	/// `elevenlabs`: 0 to 1, exaggerates the voice's own style (not on `eleven_v4`).
	#[arg(long)]
	exaggeration: Option<f32>,
	/// `elevenlabs`: 0.7 to 1.2 (not on `eleven_v4`).
	#[arg(long)]
	speed: Option<f32>,
	/// The macOS voice that reads in its place where it cannot record (default Daniel).
	#[arg(long)]
	fallback: Option<String>,
}

#[derive(Subcommand)]
enum StyleAction {
	/// List the drawing styles, with the bodies (kid, grown-up) and page skin of each.
	List,
	/// Check a style: each body's template over its kit must draw a whole figure whose parts
	/// join up when posed, and its bodies must stand up.
	Check { name: String },
	/// Describe a style: its finish, bodies and the template each is drawn from, every part a
	/// figure is drawn with, its coordinate space and the drawing rules. Read this before
	/// drawing a part.
	///
	/// Example: `fables style describe chibi`
	Describe { name: String },
	/// Render a style: its template character on a model sheet, and its kit and template parts.
	Sheet {
		name: String,
		#[arg(long, default_value = "out")]
		out: PathBuf,
	},
}

/// Video shapes.
#[derive(Clone, Copy, PartialEq, clap::ValueEnum)]
enum Shape {
	/// 16:9 for `YouTube`.
	Landscape,
	/// 9:16 for Shorts, `TikTok` and Reels.
	Portrait,
	Both,
}

impl Shape {
	fn formats(self) -> Vec<Format> {
		match self {
			Shape::Landscape => vec![Format::Landscape],
			Shape::Portrait => vec![Format::Portrait],
			Shape::Both => vec![Format::Landscape, Format::Portrait],
		}
	}
}

fn main() {
	match run(Cli::parse()) {
		Ok(()) => {}
		Err(error) if broken_pipe(&error) => {}
		Err(error) => {
			eprintln!("error: {error:#}");
			std::process::exit(1);
		}
	}
}

/// Whether the command failed only because its reader went away (`| head -1`), which is not a
/// failure to report.
fn broken_pipe(error: &anyhow::Error) -> bool {
	error.chain().any(|cause| {
		cause
			.downcast_ref::<std::io::Error>()
			.is_some_and(|error| error.kind() == std::io::ErrorKind::BrokenPipe)
	})
}

fn run(cli: Cli) -> Result<()> {
	let Cli {
		command,
		style,
		world: flag,
		root,
	} = cli;
	let flag = flag.as_deref();
	// The world for commands that don't start from a script.
	let world = || {
		match flag {
			Some(dir) => World::load(dir),
			None => World::find(&root),
		}
	};

	match command {
		Command::Guide { topic } => guide_page(topic.as_deref()),
		Command::New {
			title,
			star,
			friend,
			flow,
			author,
			dir,
		} => {
			new_story(
				&world()?,
				&title,
				&star,
				friend.as_deref(),
				flow.as_deref(),
				author.as_deref(),
				dir.as_deref(),
			)
		}
		Command::Flow { action } => {
			let world = match flag {
				Some(dir) => Some(World::load(dir)?),
				None => World::find(&root).ok(),
			};

			match action {
				FlowAction::List => flow_list(world.as_ref()),
				FlowAction::Show { name } => flow_show(world.as_ref(), &name),
			}
		}
		Command::World { action } => {
			match action {
				WorldAction::List => world_list(&root),
				WorldAction::Show { folder } => {
					match folder {
						Some(folder) => world_show(&Studio::new(&root).world(&folder)?),
						None => world_show(&world()?),
					}
				}
				WorldAction::New {
					name,
					style,
					about,
					author,
				} => world_new(&root, &name, &style, about.as_deref(), author.as_deref()),
			}
		}
		Command::Character { action } => {
			match *action {
				CharacterAction::New(new) => {
					let NewCharacter {
						id,
						name,
						kind,
						about,
						habit,
						born,
						extras,
						skin,
						hair_colour,
						top,
						trim,
						bottom,
						shoes,
						eyes,
						pattern,
						hair,
						build,
						brows,
						nose,
						draw,
					} = *new;
					let kind = if kind == "grown-up" {
						BuildName::GrownUp
					} else {
						BuildName::Kid
					};
					let skin = skin.unwrap_or_else(|| default_skin(&id).into());
					let brief = CharacterBrief {
						id,
						name,
						kind,
						build: build.as_deref().map(physique_name).transpose()?,
						hair,
						brows,
						nose,
						born,
						about,
						habit,
						colours: Colours {
							skin,
							hair: hair_colour.unwrap_or_else(|| "plum".into()),
							top: top.unwrap_or_else(|| "teal".into()),
							trim: trim.unwrap_or_else(|| "cream".into()),
							bottom: bottom.unwrap_or_else(|| "night".into()),
							shoes: shoes.unwrap_or_else(|| "ink".into()),
							eyes: eyes.unwrap_or_else(|| "cocoa".into()),
						},
						pattern,
						extras,
						draw,
					};

					character_new(&world()?, &brief)
				}
				CharacterAction::Check { id } => puppet_check(&world()?, id.as_deref()),
			}
		}
		Command::Setting { action } => {
			match action {
				SettingAction::New { name, from, about } => {
					setting_new(&world()?, &name, from.as_deref(), about.as_deref())
				}
				SettingAction::List => setting_list(&world()?),
				SettingAction::Sheet {
					name,
					night,
					wilt,
					out,
				} => setting_sheet(&world()?, &name, SettingWeather { night, wilt }, &out),
			}
		}
		Command::Shot { action } => {
			match action {
				ShotAction::List => shot_list(),
			}
		}
		Command::Sheets { moods, zones, out } => {
			let choices = style_choices(style.as_deref())?;
			let world = world()?;
			let zones = if zones {
				Some(press::sheets::Zones::measure(&world.style()?)?)
			} else {
				None
			};

			for style in sheet_styles(&choices, &world)? {
				sheets(
					&world,
					moods.as_deref(),
					zones.as_ref(),
					&out.join("sheets").join(style.name.name()),
					style,
				)?;
			}

			Ok(())
		}
		Command::Puppet { action } => {
			match action {
				PuppetAction::Check { id } => puppet_check(&world()?, id.as_deref()),
				PuppetAction::Template { id, from } => {
					puppet_template(&world()?, &id, from.as_deref())
				}
				PuppetAction::Parts { id, parts: names } => puppet_parts(&world()?, &id, &names),
				PuppetAction::Set {
					id,
					part,
					d,
					file,
					remove,
				} => {
					puppet_set(
						&world()?,
						&id,
						part.as_deref(),
						d.as_deref(),
						file.as_deref(),
						&remove,
					)
				}
				PuppetAction::Sheet { id, moods, out } => puppet_sheet(&world()?, &id, moods, &out),
			}
		}
		Command::Prop { action } => {
			match action {
				PropAction::List => prop_list(&world()?),
				PropAction::New { name, from, about } => {
					prop_new(&world()?, &name, from.as_deref(), &about)
				}
				PropAction::Sheet { name, out } => prop_sheet(&world()?, &name, &out),
			}
		}
		Command::Voice { action } => {
			match action {
				VoiceAction::Providers => {
					for provider in Studio::voice_providers() {
						let state = if provider.ready { "ready" } else { "not ready" };
						say!("{:<11} {state:<10} {}", provider.provider, provider.needs)?;
					}

					Ok(())
				}
				VoiceAction::List { provider, search } => voice_list(&provider, search.as_deref()),
				VoiceAction::Cast(voice) => voice_cast(&world()?, *voice),
				VoiceAction::Design {
					who,
					description,
					sample,
					out,
				} => voice_design(&world()?, &who, &description, sample.as_deref(), &out),
				VoiceAction::Keep { who, number, out } => {
					let world = world()?;
					let kept =
						fables::studio::keep_voice(&world, &who, number, &out.join("voices"))?;

					if let Some(table) = &kept.world_toml {
						say!(
							"  kept as ElevenLabs voice `{}`; the narrator lives in world.toml, \
							 so put this there:\n{table}",
							kept.voice_id
						)?;
					} else {
						say!(
							"  {who} now speaks with their designed ElevenLabs voice ({}); hear \
							 it with `fables voice audition {who} \"Hello!\"`",
							world.cast_file().display()
						)?;
					}

					Ok(())
				}
				VoiceAction::Audition {
					who,
					line,
					mood,
					out,
				} => audition(&world()?, &who, &line, mood.as_deref(), &out),
			}
		}
		Command::DrawingStyle { action } => {
			match action {
				StyleAction::List => {
					for name in StylePack::names() {
						let pack = StylePack::named(name)?;
						let bodies: Vec<&str> = pack.bodies().map(|(body, _)| body).collect();
						say!(
							"{name} (skin: {}; bodies: {}): {}",
							pack.skin,
							bodies.join(", "),
							pack.description
						)?;
					}

					Ok(())
				}
				StyleAction::Check { name } => style_check(&name),
				StyleAction::Describe { name } => style_describe(&name),
				StyleAction::Sheet { name, out } => style_sheet(&name, &out),
			}
		}
		Command::Rig { id, motion, out } => {
			let choices = style_choices(style.as_deref())?;
			let world = world()?;

			for style in sheet_styles(&choices, &world)? {
				rig(
					&world,
					&id,
					motion.as_deref(),
					&out.join("rig").join(style.name.name()),
					style,
				)?;
			}

			Ok(())
		}
		Command::Styles { story, out } => {
			each(&story, |path| {
				let (story, cast, _) = load(path, None, flag)?;
				styles(&story, &cast, &out)
			})
		}
		Command::Check { story } => {
			let choices = style_choices(style.as_deref())?;
			each_style(&story, &choices, flag, check)
		}
		Command::Review { story, out } => {
			each(&story, |path| {
				let (story, cast, _) = load(path, None, flag)?;
				review(&story, &cast, &out)
			})
		}
		Command::Proofs { story, out } => {
			let choices = style_choices(style.as_deref())?;
			each_style(&story, &choices, flag, |story, cast, _| {
				proofs(story, cast, &out)
			})
		}
		Command::Ebook { story, out } => {
			let choices = style_choices(style.as_deref())?;
			each_style(&story, &choices, flag, |story, cast, _| {
				ebook(story, cast, &out)
			})
		}
		Command::Print { story, out } => {
			let choices = style_choices(style.as_deref())?;
			each_style(&story, &choices, flag, |story, cast, _| {
				print(story, cast, &out)
			})
		}
		Command::Book { story, out } => {
			let choices = style_choices(style.as_deref())?;
			each_style(&story, &choices, flag, |story, cast, _| {
				proofs(story, cast, &out)?;
				ebook(story, cast, &out)?;
				print(story, cast, &out)
			})
		}
		Command::Video {
			story,
			out,
			format,
			preview,
		} => {
			let choices = style_choices(style.as_deref())?;
			each_style(&story, &choices, flag, |story, cast, _| {
				video(story, cast, &out, &format.formats(), preview)
			})
		}
		Command::Storyboard {
			story,
			out,
			format,
			pin,
			unpin,
		} => {
			anyhow::ensure!(
				format != Shape::Both,
				"storyboard draws one shape; use --format landscape or portrait"
			);
			anyhow::ensure!(
				!(pin.is_some() && unpin),
				"--pin writes camera directions and --unpin removes them; use one"
			);
			let choices = style_choices(style.as_deref())?;

			if pin.is_some() || unpin {
				each(&story, |path| {
					match &pin {
						Some(spec) => pin_story(path, flag, spec, &out, format == Shape::Portrait),
						None => unpin_story(path),
					}
				})?;
			}

			each_style(&story, &choices, flag, |story, cast, _| {
				storyboard(story, cast, &out, format == Shape::Portrait)
			})
		}
		Command::Animatic {
			story,
			out,
			format,
			silent,
		} => {
			anyhow::ensure!(
				format != Shape::Both,
				"animatic cuts one shape; use --format landscape or portrait"
			);
			let choices = style_choices(style.as_deref())?;

			each_style(&story, &choices, flag, |story, cast, _| {
				animatic(story, cast, &out, format == Shape::Portrait, silent)
			})
		}
		Command::Frames {
			story,
			at,
			every,
			format,
			out,
		} => {
			let shape = match format {
				Shape::Landscape => VideoShape::Landscape,
				Shape::Portrait => VideoShape::Portrait,
				Shape::Both => {
					anyhow::bail!("frames looks at one shape; use --format landscape or portrait")
				}
			};
			let sample = every.map_or(Frames::Times(at), Frames::Every);
			let choices = style_choices(style.as_deref())?;

			each_style(&story, &choices, flag, |story, cast, _| {
				frames(story, cast, &out, &sample, shape)
			})
		}
		Command::All { story, out } => {
			let choices = style_choices(style.as_deref())?;
			each_style(&story, &choices, flag, |story, cast, _| {
				proofs(story, cast, &out)?;
				ebook(story, cast, &out)?;
				print(story, cast, &out)?;
				video(story, cast, &out, &Shape::Both.formats(), false)
			})
		}
	}
}

/// The page skins asked for with `--style`: one name, a comma-separated list, or `all`. `None`
/// in the list means "the skin the script or its drawing style names".
fn style_choices(argument: Option<&str>) -> Result<Vec<Option<String>>> {
	let Some(argument) = argument else {
		return Ok(vec![None]);
	};

	if argument == "all" {
		return Ok(StyleName::ALL
			.iter()
			.map(|(name, _)| Some((*name).to_owned()))
			.collect());
	}

	argument
		.split(',')
		.map(str::trim)
		.filter(|name| !name.is_empty())
		.map(|name| {
			if Style::parse(name).is_none() {
				let names: Vec<&str> = StyleName::ALL.iter().map(|(name, _)| *name).collect();
				anyhow::bail!(
					"unknown page skin `{name}`; use {}, a comma-separated list, or all (for \
					 drawing styles such as chibi, run `fables style list`)",
					names.join(", ")
				);
			}

			Ok(Some(name.to_owned()))
		})
		.collect()
}

/// Page skins for sheets and rig tests, which have no script to take a default from: the ones
/// `--style` names, else the skin the world's books print in, so a world's sheets land beside its
/// books' folders.
fn sheet_styles(choices: &[Option<String>], world: &World) -> Result<Vec<Style>> {
	let own = Style::parse(&world.style()?.skin).unwrap_or_default();

	Ok(choices
		.iter()
		.map(|choice| choice.as_deref().and_then(Style::parse).unwrap_or(own))
		.collect())
}

/// Runs `action` on every script (see [`each`]) once per chosen page skin. The third argument
/// says whether this is the first skin, so a note is printed once rather than once per skin.
fn each_style(
	path: &Path,
	choices: &[Option<String>],
	world: Option<&Path>,
	mut action: impl FnMut(&Story, &Cast, bool) -> Result<()>,
) -> Result<()> {
	each(path, |script| {
		let mut resolved = None;

		for (index, choice) in choices.iter().enumerate() {
			let (story, cast, dir) = load(script, choice.as_deref(), world)?;

			// Say which world a script resolved, so a redirected build is visible.
			if resolved.as_ref() != Some(&dir) {
				say!("  world: {}", dir.display())?;
				resolved = Some(dir);
			}

			say!(
				"  drawing: {} · skin: {}",
				story.drawing_style,
				story.style().name.name()
			)?;
			action(&story, &cast, index == 0)?;
		}

		Ok(())
	})
}

/// Runs `action` on one script, on every `story.md` in a folder of books, or on every book in a
/// world (stopping at the first failure so a broken script is never silently skipped).
fn each(path: &Path, mut action: impl FnMut(&Path) -> Result<()>) -> Result<()> {
	if path.is_file() {
		return action(path);
	}

	let stories;
	let path = if path.join(fables::world::FILE).is_file() {
		stories = World::load(path)?.stories();
		stories.as_path()
	} else {
		path
	};

	let mut scripts: Vec<PathBuf> = std::fs::read_dir(path)
		.with_context(|| {
			format!(
				"{} is neither a script nor a folder of books",
				path.display()
			)
		})?
		.filter_map(|entry| Some(entry.ok()?.path().join("story.md")))
		.filter(|script| script.is_file())
		.collect();
	scripts.sort();

	if scripts.is_empty() {
		anyhow::bail!(
			"no story.md files found in the folders under {}",
			path.display()
		);
	}

	for script in &scripts {
		say!("— {}", script.display())?;
		action(script).with_context(|| format!("while building {}", script.display()))?;
	}

	Ok(())
}

/// Starts a book from a story flow (or the world's recipe), filled in with a title, a star and
/// an author.
fn new_story(
	world: &World,
	title: &str,
	star: &str,
	friend: Option<&str>,
	flow: Option<&str>,
	author: Option<&str>,
	dir: Option<&Path>,
) -> Result<()> {
	let slug = fables::story::slugify(title);
	anyhow::ensure!(
		!slug.is_empty(),
		"the title needs at least one letter or digit: it names the book's folder"
	);
	let folder = dir
		.map_or_else(|| world.stories(), Path::to_path_buf)
		.join(&slug);
	let path = folder.join("story.md");

	if path.exists() {
		anyhow::bail!(
			"{} already exists; pick another title or edit it",
			path.display()
		);
	}

	let started = fables::flow::start(world, title, star, friend, flow, author)?;

	std::fs::create_dir_all(&folder)
		.with_context(|| format!("could not create {}", folder.display()))?;
	std::fs::write(&path, started.script)
		.with_context(|| format!("could not write {}", path.display()))?;
	say!("✓ wrote {} from {}", path.display(), started.source)?;

	if let Some(roles) = &started.roles {
		say!("  cast: {roles}")?;
	}

	if let Err(error) =
		load(&path, None, Some(&world.dir)).and_then(|(story, cast, _)| check(&story, &cast, true))
	{
		say!("  next: {error:#}")?;
		say!(
			"  (add `[{star}]` to {}, then run `fables proofs {}`)",
			world.cast_file().display(),
			path.display()
		)?;
	}

	Ok(())
}

/// Prints the story flows a book can start from, and what each is for.
fn flow_list(world: Option<&World>) -> Result<()> {
	for flow in fables::flow::list(world)? {
		say!("{} ({})", flow.name, flow.slug)?;
		say!(
			"  {}, {} story pages, {} words",
			flow.needs.line(),
			pages(flow.pages),
			pages(flow.words)
		)?;
		say!("  {}", flow.about)?;
		say!("  good for: {}", flow.good_for)?;
	}

	Ok(())
}

/// Prints one flow's beats as a table.
fn flow_show(world: Option<&World>, name: &str) -> Result<()> {
	let flow = fables::flow::find(world, name)?;
	say!("{} ({})", flow.name, flow.slug)?;
	say!(
		"  {}, {} story pages, {} words",
		flow.needs.line(),
		pages(flow.pages),
		pages(flow.words)
	)?;
	say!("  {}", flow.about)?;
	say!("  good for: {}", flow.good_for)?;
	say!("")?;

	let width = flow
		.beats
		.iter()
		.map(|beat| beat.name.len())
		.max()
		.unwrap_or(4)
		.max(4);
	say!("  {:<width$}  {:>5}  {:>7}", "beat", "pages", "words")?;

	for beat in &flow.beats {
		say!(
			"  {:<width$}  {:>5}  {:>7}",
			beat.name,
			beat.pages,
			pages((beat.words[0], beat.words[1]))
		)?;
		say!("    {}", beat.note)?;
	}

	Ok(())
}

/// A page or word range as `13–17`, or `15` when both ends agree.
fn pages((min, max): (usize, usize)) -> String {
	if min == max {
		min.to_string()
	} else {
		format!("{min}–{max}")
	}
}

/// Prints the steps from nothing to a finished book, or a page of the director's guide.
fn guide_page(topic: Option<&str>) -> Result<()> {
	let topics = guide::TOPICS.join(", ");
	let Some(name) = topic else {
		return say!(
			"{}\n\nThe director's guide: `fables guide <topic>`, where the topics are {topics}.",
			guide::START
		);
	};
	let page = guide::topic(name)
		.with_context(|| format!("the guide has no topic `{name}`; the topics are {topics}"))?;

	say!("{page}")
}

/// Lists the worlds under `<root>/worlds/`.
fn world_list(root: &Path) -> Result<()> {
	let worlds = Studio::new(root).worlds()?;

	if worlds.is_empty() {
		return say!(
			"no worlds in {}; start one with `fables world new \"<Name>\" --style <drawing style>`",
			root.join("worlds").display()
		);
	}

	for world in worlds {
		say!(
			"{:<16} {:<13} {}{}",
			world.folder,
			world.style,
			world.name,
			world
				.about
				.map(|about| format!(": {about}"))
				.unwrap_or_default()
		)?;
	}

	Ok(())
}

/// Prints a world: its style, narrator, cast and books, and the guests its books can invite.
fn world_show(world: &World) -> Result<()> {
	let report = fables::studio::describe_world(world)?;
	let summary = &report.summary;
	say!("{} ({})", summary.name, world.dir.display())?;

	if let Some(about) = &summary.about {
		say!("  {about}")?;
	}

	say!("drawing style: {}", summary.style)?;

	for (what, value) in [("author", &summary.author), ("narrator", &report.narrator)] {
		if let Some(value) = value {
			say!("{what}: {value}")?;
		}
	}

	if report.cast.is_empty() {
		say!("cast: nobody yet; add somebody with `fables character new`")?;
	} else {
		say!("cast (`@id` in a script):")?;
	}

	for member in &report.cast {
		let about = member.about.as_ref().or(member.habit.as_ref());
		say!(
			"  {:<16} {} ({}{}){}",
			member.id,
			member.name,
			member.kind,
			member
				.drawn
				.map(|drawn| format!(", {drawn}"))
				.unwrap_or_default(),
			about.map(|about| format!(": {about}")).unwrap_or_default()
		)?;
	}

	if report.stories.is_empty() {
		say!("books: none yet; start one with `fables new`")?;
	} else {
		say!("books:")?;
	}

	for story in &report.stories {
		say!(
			"  {}",
			world.stories().join(story).join("story.md").display()
		)?;
	}

	if !report.visitors.is_empty() {
		say!("guests a book can invite (`guests = [\"folder/id\"]`):")?;

		for visitor in &report.visitors {
			let ids: Vec<&str> = visitor
				.cast
				.iter()
				.map(|member| member.id.as_str())
				.collect();
			say!(
				"  {}/ ({}): {}",
				visitor.folder,
				visitor.style,
				ids.join(", ")
			)?;
		}
	}

	Ok(())
}

/// Starts a world under `<root>/worlds/`, and says what to make next.
fn world_new(
	root: &Path,
	name: &str,
	style: &str,
	about: Option<&str>,
	author: Option<&str>,
) -> Result<()> {
	let studio = Studio::new(root);
	let world = studio.create_world(&WorldBrief {
		name: name.to_owned(),
		about: about.map(str::to_owned),
		style: Some(style.to_owned()),
		author: author.map(str::to_owned),
	})?;
	let dir = root.join("worlds").join(&world.folder);
	let skin = StylePack::named(&world.style)?.skin.clone();
	say!(
		"✓ started {} in {} (drawing style {}, page skin {skin})",
		world.name,
		dir.display(),
		world.style
	)?;
	say!(
		"  next: fables character new pip --name \"Pip Pocket\" --world {}",
		dir.display()
	)?;
	Ok(())
}

/// The build `--build` names. Clap only lets the three through.
fn physique_name(name: &str) -> Result<PhysiqueName> {
	match name {
		"slim" => Ok(PhysiqueName::Slim),
		"plain" => Ok(PhysiqueName::Plain),
		"stout" => Ok(PhysiqueName::Stout),
		other => anyhow::bail!("unknown build `{other}`; use slim, plain or stout"),
	}
}

/// Adds a character to a world's cast, drawn from its style's template.
fn character_new(world: &World, brief: &CharacterBrief) -> Result<()> {
	let report = fables::studio::create_character(world, brief)?;
	let how = match report.drawn {
		Some("puppet") => {
			format!(
				"own part file {}",
				report.puppet.as_deref().unwrap_or_default()
			)
		}
		Some("template") => {
			format!(
				"drawn from {}",
				world.style()?.template_origin(brief.kind.build())
			)
		}
		_ => "drawn by the parametric puppet".to_owned(),
	};
	say!(
		"✓ added {} ({}) to {} — {how}",
		report.name,
		report.id,
		world.cast_file().display()
	)?;
	if brief.draw {
		let asked: Vec<&str> = [
			("--hair", &brief.hair),
			("--brows", &brief.brows),
			("--nose", &brief.nose),
		]
		.into_iter()
		.filter(|(_, value)| value.is_some())
		.map(|(flag, _)| flag)
		.collect();

		if !asked.is_empty() {
			say!(
				"  {} drawn into the part file, which draws their hair, brows and nose from now \
				 on; the cast file notes them in a comment, with no `hair`, `brows` or `nose` line",
				if asked.len() == 1 {
					format!("{} is", asked[0])
				} else {
					format!("{} are", asked.join(", "))
				}
			)?;
		}
	}

	let next = if brief.draw {
		format!("fables puppet parts {}", brief.id)
	} else {
		format!("fables puppet sheet {}", brief.id)
	};
	say!("  next: {next}")?;
	Ok(())
}

/// Starts a world's own setting.
fn setting_new(world: &World, name: &str, from: Option<&str>, about: Option<&str>) -> Result<()> {
	let about = about.map_or_else(|| name.replace('-', " "), str::to_owned);
	let setting = fables::studio::create_setting(world, name, &about, from)?;
	say!(
		"✓ created `{}` in {}",
		setting.name,
		world
			.dir
			.join("settings")
			.join(format!("{name}.svg"))
			.display()
	)?;
	say!("  next: redraw its parts in that file, and look with `fables setting sheet {name}`")?;
	Ok(())
}

/// Draws a setting in some weather.
fn setting_sheet(world: &World, name: &str, weather: SettingWeather, out: &Path) -> Result<()> {
	let image = fables::studio::render_setting(world, name, weather)?;
	let mut file = name.to_owned();

	if weather.night {
		file.push_str("-night");
	}

	if weather.wilt > 0.0 {
		file.push_str("-wilted");
	}

	write_image(&image, &out.join("settings").join(format!("{file}.png")))
}

/// Lists what a direction can ask of the camera.
fn shot_list() -> Result<()> {
	let shots = Studio::shots();

	for (heading, lines) in [
		("shot sizes (`@camera shot=close on=pip`):", &shots.sizes),
		("moves (`@camera shot=full move=push`):", &shots.moves),
		("arrivals (`@camera shot=close cut`):", &shots.arrivals),
		(
			"page transitions (`# park transition=dissolve`):",
			&shots.transitions,
		),
	] {
		say!("{heading}")?;

		for line in lines {
			say!("  {:<14} {}", line.name, line.about)?;
		}
	}

	Ok(())
}

/// Prints what a page heading and a direction can name: the world's settings, the lights, and
/// the pose and mood words.
fn setting_list(world: &World) -> Result<()> {
	let settings = world.settings()?;
	let own = world.dir.join("settings");

	for setting in settings.settings() {
		let from = if own.join(format!("{}.svg", setting.name())).is_file() {
			"world"
		} else {
			"built-in"
		};
		say!("{:<14} {:<9} {}", setting.name(), from, setting.about())?;
	}

	say!("\nlights (after the setting in a page heading, e.g. `# park dusk`):")?;

	for light in Studio::lights() {
		say!("{:<14} {}", light.name, light.about)?;
	}

	let words = |all: &[&str]| all.join(", ");
	say!(
		"\nposes (`@pip wave`): {}",
		words(&fables::art::figure::Pose::ALL.map(|(name, _)| name))
	)?;
	say!(
		"moods (`@pip happy`): {}",
		words(&fables::art::figure::Mood::ALL.map(|(name, _)| name))
	)?;
	say!("props (`@pip holds=ball`): fables prop list")?;

	Ok(())
}

/// Prints what a drawing style offers a character designer.
fn style_describe(name: &str) -> Result<()> {
	let report = Studio::describe_style(name)?;
	say!("{}: {}", report.name, report.description)?;
	say!(
		"page skin: {} · text card: {}{}",
		report.skin,
		report.card,
		report
			.transition
			.map(|transition| format!(" · page turn: {transition}"))
			.unwrap_or_default()
	)?;
	let finish = &report.finish;
	say!(
		"finish: line {}, detail {}, light ({}, {}), cel shadow {}, far {}",
		finish.line,
		finish.detail,
		finish.light.x,
		finish.light.y,
		finish.cel_shadow,
		finish.far
	)?;
	say!(
		"face: turn {}, radius {}, slide {} (head units)",
		report.face.turn,
		report.face.radius,
		report.face.slide
	)?;
	say!("bodies (figure units, soles at y = 0, up is negative):")?;

	for body in &report.bodies {
		say!(
			"  {:<9} neck y={}, shoulder y={}, pelvis y={}; drawn from {} ({} parts)",
			body.name,
			body.neck_y,
			body.shoulder_y,
			body.pelvis_y,
			body.template,
			body.template_parts
		)?;

		for (field, offers) in [
			("hair", &body.hair),
			("brows", &body.brows),
			("nose", &body.noses),
		] {
			say!("    {field:<6} {}", offers.join(", "))?;
		}

		say!("    {:<6} {}", "build", body.builds.join(", "))?;
	}

	say!("  (`kind = \"grown-up\"` in the cast file puts a person on the grown-up body)")?;
	say!(
		"  (a cast picks each with `hair`, `brows`, `nose` and `build`; the first is the style's \
		 own, and without a `hair` or `build` a template-drawn person gets one picked from their \
		 id)"
	)?;

	say!("parts (name, views, need, home, space):")?;

	for part in &report.parts {
		say!(
			"  {:<22} {:<8} {:<8} {:<9} {}",
			part.name,
			part.views,
			part.need,
			part.home,
			part.space
		)?;
	}

	say!("rules:")?;

	for rule in &report.rules {
		say!("  - {rule}")?;
	}

	say!("  next: fables character new pip --name \"Pip Pocket\"   (start one from the template)")?;
	Ok(())
}

/// Loads a script and its world's cast, furnished with the world's book matter and narrator.
/// Returns the resolved world folder too, so a build says which world it read.
fn load(path: &Path, style: Option<&str>, world: Option<&Path>) -> Result<(Story, Cast, PathBuf)> {
	let mut story = Story::load(path)?;

	if let Some(name) = style {
		if Style::parse(name).is_none() {
			anyhow::bail!(
				"unknown page skin `{name}`; use {} (for drawing styles, run `fables style list`)",
				StyleName::ALL.map(|(name, _)| name).join(", ")
			);
		}

		story.meta.style = Some(name.to_owned());
	}

	let world = World::for_story(&story, world)?;
	world.furnish(&mut story)?;
	let cast = world.cast_for(&story)?;

	Ok((story, cast, world.dir.clone()))
}

fn check(story: &Story, cast: &Cast, notes: bool) -> Result<()> {
	let report = publish::check(story, cast)?;
	say!(
		"✓ {} — {} script pages, {} book pages, {} words, {} cast members",
		report.title,
		report.script_pages,
		report.book_pages,
		report.words,
		report.cast_members
	)?;

	if notes {
		for note in &report.notes {
			say!("  note: {note}")?;
		}
	}

	if let Some(padding) = &report.padding {
		say!("  note: {padding}")?;
	}

	if story.age.is_none() {
		println!(
			"· no `age` in the front matter, so the narrator keeps the older pace; add `age = \
			 \"3-5\"` (or `under-3`, `5-7`) to pace the read-aloud."
		);
	}

	Ok(())
}

/// Prints a review's findings, fixes first, and the counts.
fn review(story: &Story, cast: &Cast, out: &Path) -> Result<()> {
	let findings = publish::review(story, cast, out)?;
	let fixes = findings
		.iter()
		.filter(|finding| finding.severity == fables::review::Severity::Fix)
		.count();
	let considers = findings.len() - fixes;

	for finding in &findings {
		let severity = match finding.severity {
			fables::review::Severity::Fix => "fix     ",
			fables::review::Severity::Consider => "consider",
		};

		say!(
			"{severity} line {}: {} {}",
			finding.line,
			finding.observation,
			finding.suggestion
		)?;
	}

	if findings.is_empty() {
		say!("Nothing a director would change.")?;
	}

	say!(
		"— {} ({} pages, {} words): {fixes} fix, {considers} consider.",
		story.meta.title,
		story.pages.len(),
		fables::review::story_words(story)
	)?;

	Ok(())
}

fn proofs(story: &Story, cast: &Cast, out: &Path) -> Result<()> {
	let started = Instant::now();
	done(&publish::proofs(story, cast, out)?, started)?;
	Ok(())
}

fn ebook(story: &Story, cast: &Cast, out: &Path) -> Result<()> {
	let started = Instant::now();
	done(&publish::ebook(story, cast, out)?.epub, started)?;
	Ok(())
}

fn print(story: &Story, cast: &Cast, out: &Path) -> Result<()> {
	let started = Instant::now();
	let print = publish::print(story, cast, out)?;
	done(&print.interior, started)?;
	done(&print.cover, started)?;
	say!("{}", print.specs)?;
	Ok(())
}

fn sheets(
	world: &World,
	moods: Option<&str>,
	zones: Option<&press::sheets::Zones>,
	out: &Path,
	style: Style,
) -> Result<()> {
	let started = Instant::now();
	let cast = world.cast()?;
	let slug = fables::story::slugify(&world.name);
	std::fs::create_dir_all(out).with_context(|| format!("could not create {}", out.display()))?;

	let path = out.join(format!("{slug}-cast.png"));
	std::fs::write(
		&path,
		raster::png(&press::sheets::cast_sheet(&cast, &world.name, style)?)?,
	)?;
	done(&path, started)?;

	let path = out.join(format!("{slug}-places.png"));
	std::fs::write(
		&path,
		raster::png(&press::sheets::places_sheet(
			&*world.settings()?,
			style,
			zones,
		)?)?,
	)?;
	done(&path, started)?;

	// Every prop the world can use: each alone and in the first figure's hand.
	let path = out.join(format!("{slug}-props.png"));
	std::fs::write(
		&path,
		raster::png(&press::sheets::props_sheet(
			&*world.props()?,
			&cast,
			&world.style()?,
			&world.name,
			style,
		)?)?,
	)?;
	done(&path, started)?;

	// One setting with one cast member, drawn under every light: the world's colour script.
	let settings = world.settings()?;
	let own = settings
		.names()
		.find(|name| !built_in_names().any(|built_in| built_in == *name))
		.unwrap_or("park");
	let setting = settings.find(own)?;
	let member = cast
		.members
		.values()
		.find(|member| member.kind.is_figure())
		.with_context(|| format!("{} has nobody to stand in the light", world.name))?;
	let path = out.join(format!("{slug}-lights.png"));
	std::fs::write(
		&path,
		raster::png(&press::sheets::lights_sheet(
			&world.name,
			&setting,
			member,
			style,
		)?)?,
	)?;
	done(&path, started)?;

	if let Some(id) = moods {
		let member = cast
			.member(id)
			.with_context(|| format!("`{id}` is not in {}", world.cast_file().display()))?;
		let sheet = press::sheets::mood_sheet(member, style)?
			.with_context(|| format!("`{id}` is not a person, so has no moods"))?;
		let path = out.join(format!("{id}-moods.png"));
		std::fs::write(&path, raster::png(&sheet)?)?;
		done(&path, started)?;
	}

	Ok(())
}

fn rig(world: &World, id: &str, motion: Option<&str>, out: &Path, style: Style) -> Result<()> {
	let started = Instant::now();
	let cast = world.cast()?;
	let member = cast
		.member(id)
		.with_context(|| format!("`{id}` is not in {}", world.cast_file().display()))?;
	let fables::cast::Kind::Figure(look) = &member.kind else {
		anyhow::bail!("`{id}` is not a person, so has no rig");
	};
	let dir = out.to_path_buf();
	std::fs::create_dir_all(&dir).with_context(|| format!("could not create {}", dir.display()))?;

	let sheet = dir.join(format!("{id}-rig.png"));
	std::fs::write(
		&sheet,
		raster::png(&fables::video::motion::rig_sheet(look, style)?)?,
	)?;
	done(&sheet, started)?;

	let (motion, label) = if let Some(name) = motion {
		(StylePack::named(name)?.motion, format!("-{name}"))
	} else {
		let own = look
			.puppet
			.as_ref()
			.map_or_else(Default::default, |puppet| puppet.style.motion);
		(own, String::new())
	};
	let video = dir.join(format!("{id}-motion{label}.mp4"));
	fables::video::motion::motion_test(look, &member.name, (style, &motion), &video)?;
	done(&video, started)?;

	// A second motion clip: the acting rules, in order, on this character and a scene
	// partner (the next person in the cast, or a copy of the same one).
	let partner = cast
		.members
		.values()
		.find(|other| other.id != member.id && other.kind.is_figure());
	let (partner_look, partner_name) = match partner {
		Some(other) => {
			let fables::cast::Kind::Figure(look) = &other.kind else {
				unreachable!("a figure partner");
			};

			(look.clone(), other.name.clone())
		}
		None => (look.clone(), member.name.clone()),
	};
	let acting = dir.join(format!("{id}-acting{label}.mp4"));
	fables::video::motion::acting_test(
		[look, &partner_look],
		&format!("{} & {}", member.name, partner_name),
		(style, &motion),
		&acting,
	)?;
	done(&acting, started)?;

	Ok(())
}

/// Every prop the world can use: its name, source, hands, carry, grip and what it is.
fn prop_list(world: &World) -> Result<()> {
	for prop in fables::studio::list_props(world)? {
		say!(
			"{:<12} {:<9} {:<4} {:<6} grip {:.0},{:.0}  {}",
			prop.name,
			prop.from,
			prop.hands,
			prop.carry,
			prop.grip[0],
			prop.grip[1],
			prop.about
		)?;
	}

	Ok(())
}

/// Starts a world's own prop file, a copy of one it can use or a plain shape.
fn prop_new(world: &World, name: &str, from: Option<&str>, about: &str) -> Result<()> {
	let prop = fables::studio::create_prop(world, name, about, from)?;
	say!(
		"✓ created `{}` in {} ({} hand{}, grip {:.0},{:.0})",
		prop.name,
		world
			.dir
			.join("props")
			.join(format!("{name}.svg"))
			.display(),
		prop.hands,
		if prop.hands == "one" { "" } else { "s" },
		prop.grip[0],
		prop.grip[1]
	)?;
	say!(
		"  next: redraw its parts in that file, look with `fables prop sheet {name}`, then use it \
		 as `holds={name}` or `@{name}`"
	)?;
	Ok(())
}

/// Draws a prop on its own.
fn prop_sheet(world: &World, name: &str, out: &Path) -> Result<()> {
	let image = fables::studio::render_prop(world, name)?;

	write_image(&image, &out.join("props").join(format!("{name}.png")))
}

fn puppet_check(world: &World, id: Option<&str>) -> Result<()> {
	let cast = world.cast()?;
	let ids: Vec<&str> = match id {
		Some(id) => vec![id],
		None => {
			cast.members
				.values()
				.filter(
					|member| matches!(&member.kind, fables::cast::Kind::Figure(look) if look.puppet.is_some()),
				)
				.map(|member| member.id.as_str())
				.collect()
		}
	};
	let mut errors = 0;

	for id in ids {
		let member = cast
			.member(id)
			.with_context(|| format!("`{id}` is not in {}", world.cast_file().display()))?;
		let fables::cast::Kind::Figure(look) = &member.kind else {
			anyhow::bail!("`{id}` is not a person, so has no puppet");
		};
		let Some(puppet) = &look.puppet else {
			anyhow::bail!(
				"`{id}` is drawn by the parametric puppet, so has no parts to check; start a \
				 drawing with `fables puppet template {id}`"
			);
		};
		// The parts, and whether they join up on the character's own body, posed.
		let mut findings = puppet.parts.check();
		findings.extend(fables::art::puppet::joins(puppet, look.build));
		let count = puppet.parts.iter().count();
		let source = if puppet.template {
			format!(
				"{} (no part file of their own)",
				puppet.style.template_origin(look.build)
			)
		} else {
			puppet.file.display().to_string()
		};
		say!("{id}: {count} parts from {source}")?;

		for finding in &findings {
			say!("  {finding}")?;
		}

		errors += findings
			.iter()
			.filter(|finding| finding.level == Level::Error)
			.count();
	}

	anyhow::ensure!(errors == 0, "{errors} part errors");
	Ok(())
}

/// A character's parts as path data, each marked with where it came from.
fn puppet_parts(world: &World, id: &str, names: &[String]) -> Result<()> {
	let parts = fables::studio::character_parts(world, id, names)?;

	for part in &parts {
		say!("{:<8} {:<24} {}", part.from, part.name, part.d)?;
	}

	say!("— {} parts", parts.len())?;
	say!(
		"  next: fables puppet set {id} <part> --d \"M…\"   (redraw one, checked before it is \
		 written)"
	)?;
	Ok(())
}

/// Writes and removes parts through the studio's checked operation: a change that would break the
/// figure is refused with the findings.
fn puppet_set(
	world: &World,
	id: &str,
	part: Option<&str>,
	d: Option<&str>,
	file: Option<&Path>,
	remove: &[String],
) -> Result<()> {
	let parts = match (part, d, file) {
		(Some(part), Some(d), None) => {
			vec![PartData {
				name: part.to_owned(),
				d: d.to_owned(),
			}]
		}
		(Some(part), None, None) => {
			anyhow::bail!("`{part}` needs `--d \"<path data>\"`, or use `--file <svg>`")
		}
		(None, Some(_), None) => {
			anyhow::bail!(
				"`--d` needs a part name, e.g. `fables puppet set {id} hair.front --d \"M…\"`"
			)
		}
		(None, None, Some(file)) => parts_from_file(file)?,
		(None, None, None) if !remove.is_empty() => Vec::new(),
		(None, None, None) => {
			anyhow::bail!(
				"name a part with `--d`, or an SVG file of parts with `--file`; `fables puppet \
				 parts {id}` lists the names"
			)
		}
		_ => anyhow::bail!("use either `--d` or `--file`, not both"),
	};

	anyhow::ensure!(!parts.is_empty() || !remove.is_empty(), "no parts to write");
	let update = fables::studio::set_parts(world, id, &parts, remove)?;

	for finding in &update.findings {
		say!("  {finding}")?;
	}

	anyhow::ensure!(
		update.written,
		"the change would break `{id}`'s figure, so nothing was written"
	);
	let count = |parts: usize| format!("{parts} part{}", if parts == 1 { "" } else { "s" });
	let done = match (parts.len(), remove.len()) {
		(written, 0) => format!("wrote {} to", count(written)),
		(0, removed) => format!("removed {} from", count(removed)),
		(written, removed) => {
			format!(
				"wrote {} to, and removed {} from,",
				count(written),
				count(removed)
			)
		}
	};
	say!("✓ {done} {id}'s part file ({} own parts)", update.own_parts)?;
	say!("  next: fables puppet sheet {id}")?;
	Ok(())
}

/// Parts from an SVG file: a whole document, or a fragment of elements.
fn parts_from_file(file: &Path) -> Result<Vec<PartData>> {
	let source = std::fs::read_to_string(file)
		.with_context(|| format!("could not read {}", file.display()))?;
	let document = if source.trim_start().starts_with("<svg") {
		source
	} else {
		format!("<svg xmlns=\"http://www.w3.org/2000/svg\">{source}</svg>")
	};
	let parts = Parts::parse(&document).with_context(|| format!("in {}", file.display()))?;

	Ok(parts
		.iter()
		.map(|(name, shape)| {
			PartData {
				name: name.to_owned(),
				d: shape.exact_data(),
			}
		})
		.collect())
}

/// Starts a part file and points the cast entry at it.
fn puppet_template(world: &World, id: &str, from: Option<&str>) -> Result<()> {
	let report = fables::studio::template_puppet(world, id, from)?;
	say!(
		"✓ wrote {} and set `puppet` in {}",
		report.puppet.as_deref().unwrap_or("the part file"),
		world.cast_file().display()
	)?;
	say!("  next: fables puppet sheet {id}")?;
	Ok(())
}

/// A puppet's model sheet (the one designs are signed off on), its parts sheet, and its moods if
/// asked.
fn puppet_sheet(world: &World, id: &str, moods: bool, out: &Path) -> Result<()> {
	let started = Instant::now();
	let dir = out.join("puppets");
	std::fs::create_dir_all(&dir).with_context(|| format!("could not create {}", dir.display()))?;
	let mut kinds = vec![SheetKind::Model, SheetKind::Parts];

	if moods {
		kinds.push(SheetKind::Moods);
	}

	let images = fables::studio::sheets_for(world, id, &kinds, 2600)?;

	for (kind, image) in ["model", "parts", "moods"].iter().zip(images) {
		let sheet = dir.join(format!("{id}-{kind}.png"));
		std::fs::write(&sheet, image.png)
			.with_context(|| format!("could not write {}", sheet.display()))?;
		done(&sheet, started)?;
	}

	Ok(())
}

fn voice_list(provider: &str, search: Option<&str>) -> Result<()> {
	match provider {
		"say" => {
			anyhow::ensure!(
				search.is_none(),
				"`--search` is for `--provider elevenlabs`"
			);

			for (name, language) in Studio::say_voices()? {
				say!("{name:<28} {language}")?;
			}
		}
		"elevenlabs" => {
			let voices = Studio::elevenlabs_voices(search)?;

			if voices.is_empty() {
				say!(
					"  no voices{}",
					search.map_or(String::new(), |s| format!(" match \"{s}\""))
				)?;
			}

			for voice in voices {
				say!(
					"{:<22} {:<24} {}",
					voice.voice_id,
					voice.name,
					voice.summary()
				)?;
			}
		}
		other => anyhow::bail!("`fables voice list` knows `say` and `elevenlabs`, not `{other}`"),
	}

	Ok(())
}

/// Gives a cast member a voice of their own.
fn voice_cast(world: &World, voice: CastVoice) -> Result<()> {
	let CastVoice {
		id,
		provider,
		name,
		voice_id,
		model,
		acting,
		rate,
		stability,
		similarity,
		exaggeration,
		speed,
		fallback,
	} = voice;
	let speaker = match voice_id.as_ref().or(name.as_ref()) {
		Some(voice) => format!("{voice} ({provider})"),
		None => provider.clone(),
	};
	let choice = VoiceChoice {
		provider,
		name,
		id: voice_id,
		model,
		style: acting,
		rate,
		stability,
		similarity,
		exaggeration,
		speed,
		fallback,
	};
	let member = fables::studio::cast_voice(world, &id, &choice)?;
	say!(
		"✓ {} now speaks with {speaker}, in {}",
		member.name,
		world.cast_file().display()
	)?;
	say!("  next: fables voice audition {id} \"Hello!\"")?;
	Ok(())
}

fn voice_design(
	world: &World,
	who: &str,
	description: &str,
	sample: Option<&str>,
	out: &Path,
) -> Result<()> {
	let started = Instant::now();
	let designed =
		fables::studio::design_voice(world, who, description, sample, &out.join("voices"))?;

	for voice in &designed {
		say!("  {}. {:.1}s", voice.number, voice.seconds)?;
		done(&voice.path, started)?;
	}

	say!("  keep one with `fables voice keep {who} <number>`")?;
	Ok(())
}

fn audition(world: &World, who: &str, line: &str, mood: Option<&str>, out: &Path) -> Result<()> {
	let started = Instant::now();
	let take = fables::studio::audition(world, who, line, mood, &out.join("cache/voice"))?;
	let dir = out.join("voices");
	std::fs::create_dir_all(&dir).with_context(|| format!("could not create {}", dir.display()))?;
	let path = dir.join(format!(
		"{who}-{}.wav",
		fables::story::slugify(&line.chars().take(40).collect::<String>())
	));
	std::fs::write(&path, take.wav)
		.with_context(|| format!("could not write {}", path.display()))?;
	say!("  {} ({:.1}s)", take.label, take.seconds)?;
	done(&path, started)?;
	Ok(())
}

fn style_check(name: &str) -> Result<()> {
	let pack = StylePack::named(name)?;
	let mut findings = pack.check();
	findings.extend(fables::art::puppet::props_clear_of_the_face(&pack));
	let bodies: Vec<&str> = pack.bodies().map(|(body, _)| body).collect();
	say!(
		"{name}: {} kit parts, {} kid and {} grown-up template parts, bodies: {}",
		pack.kit.iter().count(),
		pack.template_for(fables::art::figure::Build::Kid)
			.iter()
			.count(),
		pack.template_for(fables::art::figure::Build::Grownup)
			.iter()
			.count(),
		bodies.join(", ")
	)?;

	for finding in &findings {
		say!("  {finding}")?;
	}

	let errors = findings
		.iter()
		.filter(|finding| finding.level == Level::Error)
		.count();
	anyhow::ensure!(errors == 0, "{errors} errors in the {name} style");
	Ok(())
}

fn style_sheet(name: &str, out: &Path) -> Result<()> {
	let started = Instant::now();
	let dir = out.join("styles");
	std::fs::create_dir_all(&dir).with_context(|| format!("could not create {}", dir.display()))?;

	for (kind, image) in ["model", "parts", "variants"]
		.iter()
		.zip(Studio::style_sheets(name, 2600)?)
	{
		let sheet = dir.join(format!("{name}-{kind}.png"));
		std::fs::write(&sheet, image.png)
			.with_context(|| format!("could not write {}", sheet.display()))?;
		done(&sheet, started)?;
	}

	Ok(())
}

fn styles(story: &Story, cast: &Cast, out: &Path) -> Result<()> {
	let started = Instant::now();
	let pages = book::assemble(story, cast)?;
	let story_pages: Vec<&book::BookPage> = pages
		.iter()
		.filter(|page| page.label.starts_with("story-"))
		.collect();
	let mut picks = vec![book::front_cover(story, cast)?];

	for fraction in [0.15, 0.45, 0.8] {
		if let Some(page) =
			story_pages.get((fraction * story_pages.len().saturating_sub(1) as f32) as usize)
		{
			picks.push((*page).clone());
		}
	}

	let path = out.join(&story.slug).join("styles.png");
	press::board::write(&picks, &path)?;
	done(&path, started)?;

	Ok(())
}

fn video(story: &Story, cast: &Cast, out: &Path, formats: &[Format], preview: bool) -> Result<()> {
	let started = Instant::now();

	for path in publish::video(story, cast, out, formats, preview)? {
		done(&path, started)?;
	}

	Ok(())
}

/// Writes the director's shots into the script at `path` as `@camera` directions.
fn pin_story(
	path: &Path,
	world: Option<&Path>,
	spec: &str,
	out: &Path,
	portrait: bool,
) -> Result<()> {
	let (story, cast, _) = load(path, None, world)?;
	let pages = pages_spec(spec, story.pages.len())?;
	let timeline = publish::estimated_timeline(&story, &cast, out)?;
	let source = std::fs::read_to_string(path)
		.with_context(|| format!("could not read {}", path.display()))?;
	let pinned = press::storyboard::pin(&source, &story, &timeline, pages.as_deref(), portrait)?;
	std::fs::write(path, &pinned.script)
		.with_context(|| format!("could not write {}", path.display()))?;

	for note in &pinned.notes {
		say!("  {note}")?;
	}

	let list = pinned
		.pages
		.iter()
		.map(usize::to_string)
		.collect::<Vec<_>>()
		.join(", ");
	say!(
		"✓ pinned {} camera directions into {} (pages {list})",
		pinned.count,
		path.display()
	)
}

/// Removes the camera directions a previous `--pin` wrote.
fn unpin_story(path: &Path) -> Result<()> {
	let source = std::fs::read_to_string(path)
		.with_context(|| format!("could not read {}", path.display()))?;
	let (restored, removed) = press::storyboard::unpin(&source);
	std::fs::write(path, &restored)
		.with_context(|| format!("could not write {}", path.display()))?;
	say!(
		"✓ removed {removed} pinned camera directions from {}",
		path.display()
	)
}

/// The pages named by `--pin`: `all`, or `page=3,5`.
fn pages_spec(spec: &str, count: usize) -> Result<Option<Vec<usize>>> {
	let spec = spec.trim();

	if spec.is_empty() || spec == "all" {
		return Ok(None);
	}

	let list = spec.strip_prefix("page=").unwrap_or(spec);
	let mut pages = Vec::new();

	for part in list.split(',') {
		let part = part.trim();
		let page: usize = part.parse().map_err(|_| {
			anyhow::anyhow!("`{part}` is not a page number; name pages like `--pin page=3,5`")
		})?;
		anyhow::ensure!(
			(1..=count).contains(&page),
			"page {page} is not in the book, which has {count} pages"
		);
		pages.push(page);
	}

	anyhow::ensure!(!pages.is_empty(), "name pages like `--pin page=3,5`");
	Ok(Some(pages))
}

fn animatic(story: &Story, cast: &Cast, out: &Path, portrait: bool, silent: bool) -> Result<()> {
	let started = Instant::now();
	let format = if portrait {
		Format::Portrait
	} else {
		Format::Landscape
	};
	let narration = if silent {
		publish::Narration::Silent
	} else {
		publish::Narration::Voiced
	};
	let cut = publish::animatic(story, cast, out, format, narration)?;

	if let Some(note) = &cut.note {
		say!("  {note}")?;
	}

	done(&cut.path, started)
}

fn storyboard(story: &Story, cast: &Cast, out: &Path, portrait: bool) -> Result<()> {
	let started = Instant::now();
	let board = publish::storyboard(story, cast, out, portrait)?;

	say!("{}", board.text)?;

	for path in &board.images {
		done(path, started)?;
	}

	done(&board.list, started)
}

/// Moments of the video, tiled into one picture.
fn frames(
	story: &Story,
	cast: &Cast,
	out: &Path,
	sample: &Frames,
	shape: VideoShape,
) -> Result<()> {
	let image = fables::studio::video_frames(story, cast, out, sample, shape)?;
	let file = match shape {
		VideoShape::Landscape => "frames.png",
		VideoShape::Portrait => "frames-portrait.png",
	};

	write_image(
		&image,
		&publish::book_dir(out, story).join("frames").join(file),
	)
}

/// Writes a picture the studio drew, and says what it shows and where it is.
fn write_image(image: &Image, path: &Path) -> Result<()> {
	if let Some(dir) = path.parent() {
		std::fs::create_dir_all(dir)
			.with_context(|| format!("could not create {}", dir.display()))?;
	}

	std::fs::write(path, &image.png)
		.with_context(|| format!("could not write {}", path.display()))?;
	say!("  {}", image.label)?;
	say!("✓ wrote {}", path.display())
}

fn done(path: &Path, started: Instant) -> Result<()> {
	say!(
		"✓ wrote {} in {:.1}s",
		path.display(),
		started.elapsed().as_secs_f32()
	)
}

#[cfg(test)]
mod tests {
	#[test]
	fn a_default_skin_is_a_skin_tone_and_stable() {
		for id in ["pip", "nell", "otto", "wren", "gran-fennel"] {
			assert!(fables::art::palette::SKIN_TONES.contains(&default_skin(id)));
			assert_eq!(default_skin(id), default_skin(id));
		}
		let tones: std::collections::BTreeSet<_> = ["pip", "nell", "otto", "wren", "juno", "hob"]
			.map(default_skin)
			.into();
		assert!(tones.len() > 1, "a cast should not all share one tone");
	}

	use super::*;

	#[test]
	fn the_colour_flags_list_the_palette_and_its_skin_tones() {
		use clap::CommandFactory;

		let mut cli = Cli::command();
		let new = cli
			.find_subcommand_mut("character")
			.and_then(|character| character.find_subcommand_mut("new"))
			.unwrap();
		let help = new.render_long_help().to_string();
		let words: Vec<&str> = help
			.split(|letter: char| !letter.is_alphanumeric())
			.collect();

		for (name, _) in fables::art::palette::NAMED {
			assert!(words.contains(name), "`{name}` is missing from: {help}");
		}

		for name in fables::art::palette::SKIN_TONES {
			assert!(help.contains(name), "{help}");
		}

		assert!(help.contains("read as skin"), "{help}");
	}

	#[test]
	fn sheets_print_in_the_worlds_own_skin_unless_one_is_named() {
		let dir = tempfile::tempdir().unwrap();
		let world = new_world(dir.path(), "style = \"silhouette\"\n");
		let own = sheet_styles(&[None], &world).unwrap();
		assert_eq!(own[0].name.name(), "shadow");

		let named = sheet_styles(&[Some("riso".to_owned())], &world).unwrap();
		assert_eq!(named[0].name.name(), "riso");

		let other = tempfile::tempdir().unwrap();
		let plain = new_world(other.path(), "");
		assert_eq!(
			sheet_styles(&[None], &plain).unwrap()[0].name.name(),
			Style::default().name.name()
		);
	}

	#[test]
	fn the_natural_guesses_are_commands() {
		for guess in [
			&["fables", "flows", "list"][..],
			&["fables", "setting", "list"],
			&["fables", "character", "check"],
			&["fables", "character", "check", "pip"],
		] {
			assert!(Cli::try_parse_from(guess).is_ok(), "{guess:?}");
		}
	}

	/// A minimal world whose recipe `fables new` can start a book from.
	fn new_world(dir: &Path, extra: &str) -> World {
		let home = dir.join("worlds/home");
		std::fs::create_dir_all(home.join("stories")).unwrap();
		std::fs::write(
			home.join(fables::world::FILE),
			format!("name = \"Home\"\n{extra}"),
		)
		.unwrap();
		std::fs::write(
			home.join("recipe.md"),
			"+++\ntitle = \"{{title}}\"\nauthor = \"{{author}}\"\nstar = \"{{star}}\"\n+++\n# \
			 plain\nOnce upon a time.\n",
		)
		.unwrap();
		World::load(&home).unwrap()
	}

	/// Runs `new_story` and reads the book it wrote.
	fn new_book(world: &World, author: Option<&str>) -> Result<String> {
		let path = world.stories().join("a-new-tale/story.md");
		new_story(world, "A New Tale", "mo", None, None, author, None)?;
		Ok(std::fs::read_to_string(path)?)
	}

	#[test]
	fn the_author_flag_wins_over_the_world() {
		let dir = tempfile::tempdir().unwrap();
		let world = new_world(dir.path(), "author = \"World Author\"\n");
		let script = new_book(&world, Some("Flag Author")).unwrap();
		assert!(script.contains("author = \"Flag Author\""), "{script}");
	}

	#[test]
	fn the_worlds_author_is_the_default() {
		let dir = tempfile::tempdir().unwrap();
		let world = new_world(dir.path(), "author = \"World Author\"\n");
		let script = new_book(&world, None).unwrap();
		assert!(script.contains("author = \"World Author\""), "{script}");
	}

	#[test]
	fn no_author_is_an_error_that_says_what_to_do() {
		let dir = tempfile::tempdir().unwrap();
		let world = new_world(dir.path(), "");
		let error = format!("{:#}", new_book(&world, None).unwrap_err());
		assert!(
			error.contains("--author") && error.contains("world.toml"),
			"{error}"
		);
	}

	#[test]
	fn a_world_without_a_recipe_starts_from_the_default_flow() {
		let dir = tempfile::tempdir().unwrap();
		let world = new_world(dir.path(), "author = \"A. Writer\"\n");
		std::fs::remove_file(world.dir.join("recipe.md")).unwrap();

		let script = new_book(&world, None).unwrap();
		assert!(script.contains("flow = \"three-tries\""), "{script}");
		assert!(script.contains("title = \"A New Tale\""), "{script}");
	}

	#[test]
	fn a_named_flow_starts_from_that_flow() {
		let dir = tempfile::tempdir().unwrap();
		let world = new_world(dir.path(), "author = \"A. Writer\"\n");
		let path = world.stories().join("a-new-tale/story.md");
		new_story(
			&world,
			"A New Tale",
			"mo",
			None,
			Some("gag-short"),
			None,
			None,
		)
		.unwrap();
		let script = std::fs::read_to_string(path).unwrap();

		assert!(script.contains("flow = \"gag-short\""), "{script}");
		assert_eq!(script.matches("\n# ").count(), 7, "{script}");
	}

	#[test]
	fn a_flow_that_needs_a_friend_without_one_names_the_flow_and_its_cast() {
		let dir = tempfile::tempdir().unwrap();
		let world = new_world(dir.path(), "author = \"A. Writer\"\n");
		std::fs::write(
			world.cast_file(),
			"[mo]\nname = \"Mo\"\n[nan]\nname = \"Nan\"\nkind = \"grown-up\"\n",
		)
		.unwrap();

		let error = format!(
			"{:#}",
			new_story(
				&world,
				"A New Tale",
				"mo",
				None,
				Some("odd-couple"),
				None,
				None
			)
			.unwrap_err()
		);
		assert!(error.contains("two characters"), "{error}");
		assert!(error.contains("mo, nan"), "{error}");
	}

	#[test]
	fn a_new_book_starts_at_the_default_age() {
		let dir = tempfile::tempdir().unwrap();
		let world = new_world(dir.path(), "author = \"World Author\"\n");
		let script = new_book(&world, None).unwrap();
		assert!(script.contains("age = \"3-5\""), "{script}");
		assert_eq!(script.matches("\nage").count(), 1, "{script}");
	}

	#[test]
	fn a_recipe_that_names_its_own_age_keeps_it() {
		let dir = tempfile::tempdir().unwrap();
		let world = new_world(dir.path(), "author = \"World Author\"\n");
		std::fs::write(
			world.dir.join("recipe.md"),
			"+++\ntitle = \"{{title}}\"\nauthor = \"{{author}}\"\nstar = \"{{star}}\"\nage = \
			 \"5-7\"\n+++\n\n# park\nHi.\n",
		)
		.unwrap();

		let script = new_book(&world, None).unwrap();
		assert!(script.contains("age = \"5-7\""), "{script}");
		assert_eq!(script.matches("\nage").count(), 1, "{script}");
	}
}
