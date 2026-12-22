//! `fables mcp`: the studio served over the Model Context Protocol, on stdio, with leptoskit's
//! MCP module ([`leptoskit_mcp`]).
//!
//! The tools follow the loop that drew every Kerfuffle character: start a character from the
//! style's template, redraw parts as SVG path data, look at the model sheet, fix, repeat. Sheets
//! come back as images, so the model sees what it drew. Each tool is a thin wrapper over
//! [`Studio`]; failures come back as tool errors the model can read and act on.

use std::path::Path;

use anyhow::Context as _;
use base64::Engine as _;
use leptoskit_mcp::CallToolResult;
use leptoskit_mcp::Caller;
use leptoskit_mcp::Content;
use leptoskit_mcp::DynamicTool;
use leptoskit_mcp::Guide;
use leptoskit_mcp::McpError;
use leptoskit_mcp::Server;
use schemars::JsonSchema;
use serde::Deserialize;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::studio::CharacterBrief;
use crate::studio::Frames;
use crate::studio::Image;
use crate::studio::Output;
use crate::studio::PartData;
use crate::studio::PropPart;
use crate::studio::SettingPart;
use crate::studio::SettingWeather;
use crate::studio::SheetKind;
use crate::studio::StoryBrief;
use crate::studio::Studio;
use crate::studio::VideoShape;
use crate::studio::VoiceChoice;
use crate::studio::WorldBrief;

/// The director's guide ([`docs/directing.md`](../../docs/directing.md)), compiled in so the
/// tool and the file can never disagree.
const GUIDE: &str = include_str!("../docs/directing.md");

/// The guide's topics, which are its `##` headings.
const GUIDE_TOPICS: [&str; 9] = [
	"overview", "story", "staging", "camera", "light", "acting", "mixing", "sound", "workflow",
];

/// The guide's `##` sections, as (heading, body), in file order.
fn guide_sections() -> impl Iterator<Item = (&'static str, &'static str)> {
	GUIDE.split("\n## ").skip(1).map(|section| {
		match section.split_once('\n') {
			Some((heading, body)) => (heading.trim(), body.trim()),
			None => (section.trim(), ""),
		}
	})
}

/// One `##` section of the guide, by topic.
fn guide_section(topic: &str) -> Option<&'static str> {
	guide_sections()
		.find(|(heading, _)| heading.eq_ignore_ascii_case(topic))
		.map(|(_, body)| body)
}

/// What the server tells a model before it calls anything.
const INSTRUCTIONS: &str =
	"\
fables is a studio for illustrated books and cartoons. A world (a series) has a cast of characters \
	 drawn as cut-out puppets from vector parts, in a drawing style.

To design a character:
1. `world_list`, or `world_create` for a new series.
2. `style_describe` to learn the parts a figure is drawn with, the space each is drawn in, and the \
	 hair, brows, noses and builds each body offers.
3. `character_create` with who they are, their colours, and their `kind` (kid or grown-up), \
	 `hair`, `build`, `brows` and `nose`. Their parts start as the style's template for their \
	 body (a grown-up's are cut for a grown-up) with those variants; without a `hair` or `build`, \
	 one is picked from their id and written into the cast.
4. `character_sheet` to see them. `character_parts` reads parts back as SVG path data (name kit \
	 parts to see the shared ones).
5. `character_set_parts` to redraw parts, then look at the sheet again. Repeat until they read as \
	 themselves: a clear silhouette, a face that shows every mood.

Changes that would break a figure are refused with the part check's findings. A person signs off \
	 every character's model sheet before the character is used in a book.

To make a book:
1. `guide` for the director's rules: topics overview, story, staging, camera, light, acting, \
	 mixing, sound and workflow.
2. `voice_cast` gives characters their voices; `voice_audition` lets you hear them. With \
	 ELEVENLABS_API_KEY set, `voice_library` lists ElevenLabs voices to cast, and `voice_design` \
	 then `voice_keep` make a new one from a casting note.
3. `flow_list` shows the story flows a book can take, with each one's page and word budgets; \
	 `flow_describe` prints one flow's beats. `story_start` returns the whole laid-out story.md \
	 for a flow, with the star and friend staged; fill in the [bracketed] lines and `story_write` \
	 it.
4. `story_write` saves a script (a whole story.md: TOML front matter between `+++` lines, then \
	 pages that start `# setting`, with narration and `@actor` stage directions). It is checked \
	 against the cast and refused, with the line to fix, if it doesn't work. `story_read` reads \
	 one back, for example a world's existing books, to learn the format.
5. `story_review` critiques it the way a director would: findings with line numbers and \
	 suggestions, never a refusal. `storyboard_render` returns the board and its text shot list; \
	 `storyboard_pin` writes that plan into the script as editable `@camera` lines; \
	 `animatic_render` holds each shot for its real duration over the soundtrack; `video_frames` \
	 shows moments in time.
6. `page_render` shows one page; `book_render` makes proofs (with a contact sheet of every page), \
	 the ePub and KDP print files; `video_render` narrates and animates it.";

/// For the tools that take nothing.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct NoParams {}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct WorldParams {
	/// The world's folder, from `world_list`.
	pub world: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct StyleParams {
	/// The style's name, from `style_list`.
	pub style: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GuideParams {
	/// The topic: overview, story, staging, camera, light, acting, mixing, sound or workflow. Leave
	/// it out for the overview and the topic list.
	pub topic: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateCharacterParams {
	/// The world's folder, from `world_list`.
	pub world: String,
	pub character: CharacterBrief,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CharacterPartsParams {
	/// The world's folder, from `world_list`.
	pub world: String,
	/// The character's cast id.
	pub id: String,
	/// Parts to read, from the character's file or the kit. Leave empty for all their own parts.
	#[serde(default)]
	pub names: Vec<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetPartsParams {
	/// The world's folder, from `world_list`.
	pub world: String,
	/// The character's cast id.
	pub id: String,
	/// Parts to write or replace in the character's own file.
	#[serde(default)]
	pub parts: Vec<PartData>,
	/// Own parts to remove, so the kit's drawing is used again (or an optional part goes).
	#[serde(default)]
	pub remove: Vec<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SheetParams {
	/// The world's folder, from `world_list`.
	pub world: String,
	/// The character's cast id.
	pub id: String,
	/// Which sheets: `model` (the default), `parts` or `moods`.
	#[serde(default)]
	pub sheets: Vec<SheetKind>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CastVoiceParams {
	/// The world's folder, from `world_list`.
	pub world: String,
	/// The character's cast id.
	pub id: String,
	pub voice: VoiceChoice,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AuditionParams {
	/// The world's folder, from `world_list`.
	pub world: String,
	/// A cast id, or `narrator`.
	pub who: String,
	/// The line to speak.
	pub line: String,
	/// A mood to deliver it in, e.g. `cross`, `happy`, `sad`.
	pub mood: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct LibraryParams {
	/// Only voices whose name, description or labels match, e.g. `british` or `grandad`.
	pub search: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DesignParams {
	/// The world's folder, from `world_list`.
	pub world: String,
	/// A cast id, or `narrator`.
	pub who: String,
	/// A casting note of 20 to 1,000 characters: "A warm, gravelly grandad with a soft Welsh
	/// lilt, slow and kind". Describe an adult performing a child, as studios cast them.
	pub description: String,
	/// A line of 100 to 1,000 characters for the previews to read; left out, `ElevenLabs` writes
	/// one.
	pub sample: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct KeepParams {
	/// The world's folder, from `world_list`.
	pub world: String,
	/// A cast id, or `narrator`.
	pub who: String,
	/// The designed voice's number, from `voice_design`.
	pub number: usize,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct StoryParams {
	/// The world's folder, from `world_list`.
	pub world: String,
	/// The book's folder under the world's `stories/`, e.g. `ren-runs`.
	pub story: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct WriteStoryParams {
	/// The world's folder, from `world_list`.
	pub world: String,
	/// The book's folder under the world's `stories/`: lowercase words joined by hyphens.
	pub story: String,
	/// The whole story.md.
	pub script: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct FlowParams {
	/// The world's folder, from `world_list`.
	pub world: String,
	/// The flow's name, from `flow_list`: `three-tries`, `pile-up` and the rest.
	pub flow: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct StartStoryParams {
	/// The world's folder, from `world_list`.
	pub world: String,
	/// The book's title.
	pub title: String,
	/// The cast id of the star.
	pub star: String,
	/// The cast id of the second character, for a flow that stages two or a crowd.
	pub friend: Option<String>,
	/// The flow to start from, from `flow_list`; the world's `recipe.md` when left out.
	pub flow: Option<String>,
	/// The author on the title page; the world's author when left out.
	pub author: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct BookParams {
	/// The world's folder, from `world_list`.
	pub world: String,
	/// The book's folder under the world's `stories/`, e.g. `ren-runs`.
	pub story: String,
	/// Which outputs: `proofs` (the default), `ebook`, `print`.
	#[serde(default)]
	pub outputs: Vec<Output>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct PageParams {
	/// The world's folder, from `world_list`.
	pub world: String,
	/// The book's folder under the world's `stories/`, e.g. `ren-runs`.
	pub story: String,
	/// Page 1 is the front cover, then every page in order, ending with the back cover.
	pub page: usize,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct VideoParams {
	/// The world's folder, from `world_list`.
	pub world: String,
	/// The book's folder under the world's `stories/`, e.g. `ren-runs`.
	pub story: String,
	/// `portrait` (9:16, the default) or `landscape` (16:9).
	#[serde(default)]
	pub shape: VideoShape,
	/// Half size at 15 frames a second, for checking timing quickly.
	#[serde(default)]
	pub preview: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct StoryboardParams {
	/// The world's folder, from `world_list`.
	pub world: String,
	/// The book's folder under the world's `stories/`, e.g. `ren-runs`.
	pub story: String,
	/// `landscape` (16:9, the default) or `portrait` (9:16).
	#[serde(default)]
	pub shape: Option<VideoShape>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct StoryboardPinParams {
	/// The world's folder, from `world_list`.
	pub world: String,
	/// The book's folder under the world's `stories/`, e.g. `ren-runs`.
	pub story: String,
	/// Pages to pin, counting from one; leave empty for every page.
	#[serde(default)]
	pub pages: Vec<usize>,
	/// Remove the directions a previous pin wrote instead of pinning.
	#[serde(default)]
	pub unpin: bool,
	/// Whose plan to pin: `landscape` (the default) or `portrait`.
	#[serde(default)]
	pub shape: Option<VideoShape>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AnimaticParams {
	/// The world's folder, from `world_list`.
	pub world: String,
	/// The book's folder under the world's `stories/`, e.g. `ren-runs`.
	pub story: String,
	/// `landscape` (16:9, the default) or `portrait` (9:16).
	#[serde(default)]
	pub shape: Option<VideoShape>,
	/// Leave every line silent, timed by its estimate, so nothing is recorded and no voice is
	/// needed: a quick timing check.
	#[serde(default)]
	pub silent: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct VideoFramesParams {
	/// The world's folder, from `world_list`.
	pub world: String,
	/// The book's folder under the world's `stories/`, e.g. `ren-runs`.
	pub story: String,
	/// Seconds to look at, from the start of the video, e.g. [3.5, 12].
	#[serde(default)]
	pub times: Vec<f32>,
	/// Look every n seconds instead of naming times. At most 12 frames come back.
	pub every: Option<f32>,
	/// `portrait` (9:16, the default) or `landscape` (16:9).
	#[serde(default)]
	pub shape: VideoShape,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SettingParams {
	/// The world's folder, from `world_list`.
	pub world: String,
	/// The setting's name, as a page heading uses it (`# park`).
	pub setting: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateSettingParams {
	/// The world's folder, from `world_list`.
	pub world: String,
	/// The new setting's name: lowercase words joined by hyphens.
	pub setting: String,
	/// A line on what the place is.
	pub about: String,
	/// A setting to start from (to repaint it); leave out for a sky over the ground.
	pub from: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetSettingPartsParams {
	/// The world's folder, from `world_list`.
	pub world: String,
	/// The setting's name, as a page heading uses it (`# park`).
	pub setting: String,
	/// Parts to write or replace, each one SVG element.
	#[serde(default)]
	pub parts: Vec<SettingPart>,
	/// Part ids to remove.
	#[serde(default)]
	pub remove: Vec<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RenderSettingParams {
	/// The world's folder, from `world_list`.
	pub world: String,
	/// The setting's name, as a page heading uses it (`# park`).
	pub setting: String,
	#[serde(default, flatten)]
	pub weather: SettingWeather,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct PropParams {
	/// The world's folder, from `world_list`.
	pub world: String,
	/// The prop's name, as `holds=` or a stage direction uses it (`holds=kite`).
	pub prop: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreatePropParams {
	/// The world's folder, from `world_list`.
	pub world: String,
	/// The new prop's name: lowercase words joined by hyphens.
	pub prop: String,
	/// A line on what the thing is.
	pub about: String,
	/// A prop to start from (to redraw it); leave out for a plain shape.
	pub from: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetPropPartsParams {
	/// The world's folder, from `world_list`.
	pub world: String,
	/// The prop's name, as `holds=` or a stage direction uses it (`holds=kite`).
	pub prop: String,
	/// Parts to write or replace, each one SVG element.
	#[serde(default)]
	pub parts: Vec<PropPart>,
	/// Part ids to remove.
	#[serde(default)]
	pub remove: Vec<String>,
}

#[derive(Serialize)]
struct SayVoice {
	name: String,
	language: String,
}

#[derive(Serialize)]
struct StyleLine {
	name: String,
	description: String,
}

/// A JSON result, or the error as text the model can read.
fn json<T: Serialize>(result: anyhow::Result<T>) -> CallToolResult {
	text(result.and_then(|value| Ok(serde_json::to_string_pretty(&value)?)))
}

/// A text result, or the error as text the model can read.
fn text(result: anyhow::Result<String>) -> CallToolResult {
	match result {
		Ok(text) => CallToolResult::text(text),
		Err(error) => failed(&error),
	}
}

/// Images, each after a line saying what it is.
fn images(result: anyhow::Result<Vec<Image>>) -> CallToolResult {
	match result {
		Ok(images) => content(images.into_iter().flat_map(labelled).collect()),
		Err(error) => failed(&error),
	}
}

/// One image, after a line saying what it is.
fn image(result: anyhow::Result<Image>) -> CallToolResult {
	images(result.map(|image| vec![image]))
}

/// An image as content: its label, then its pixels.
fn labelled(image: Image) -> [Content; 2] {
	[
		Content::text(image.label),
		Content::Image {
			data: base64::engine::general_purpose::STANDARD.encode(&image.png),
			mime_type: "image/png".into(),
		},
	]
}

/// A sound as content: a line saying what it is, then the recording.
fn sound(label: String, recording: &[u8], mime_type: &str) -> [Content; 2] {
	[
		Content::text(label),
		Content::Audio {
			data: base64::engine::general_purpose::STANDARD.encode(recording),
			mime_type: mime_type.into(),
		},
	]
}

/// A result of several blocks.
fn content(blocks: Vec<Content>) -> CallToolResult {
	let mut result = CallToolResult::text("");
	result.content = blocks;
	result
}

fn failed(error: &anyhow::Error) -> CallToolResult {
	CallToolResult::error(format!("{error:#}"))
}

/// A tool that only looks: it changes no file, so a client can run it without asking.
fn reads<P: DeserializeOwned + JsonSchema + Send + 'static>(
	studio: &Studio,
	name: &str,
	description: &str,
	run: fn(&Studio, P) -> CallToolResult,
) -> DynamicTool {
	tool(studio, name, description, run).read_only()
}

/// A tool that makes something new, and leaves what was there alone.
fn adds<P: DeserializeOwned + JsonSchema + Send + 'static>(
	studio: &Studio,
	name: &str,
	description: &str,
	run: fn(&Studio, P) -> CallToolResult,
) -> DynamicTool {
	let mut tool = tool(studio, name, description, run);
	tool.annotations.read_only_hint = Some(false);
	tool.annotations.destructive_hint = Some(false);
	tool
}

/// A tool that writes over something a person or an agent made before.
fn replaces<P: DeserializeOwned + JsonSchema + Send + 'static>(
	studio: &Studio,
	name: &str,
	description: &str,
	run: fn(&Studio, P) -> CallToolResult,
) -> DynamicTool {
	tool(studio, name, description, run).destructive()
}

/// A tool over `studio`. Drawing and encoding block, so each call runs on a thread of its own;
/// arguments that don't fit come back as a tool error, which a model reads and corrects.
fn tool<P: DeserializeOwned + JsonSchema + Send + 'static>(
	studio: &Studio,
	name: &str,
	description: &str,
	run: fn(&Studio, P) -> CallToolResult,
) -> DynamicTool {
	let studio = studio.clone();
	let mut schema = schemars::schema_for!(P);
	// What the type is called, and says of itself, is for whoever reads this file.
	for note in ["$schema", "title", "description"] {
		schema.remove(note);
	}

	DynamicTool::new(name, description, schema.to_value(), move |_, arguments| {
		let studio = studio.clone();

		async move {
			tokio::task::spawn_blocking(move || {
				match serde_json::from_value(arguments) {
					Ok(params) => run(&studio, params),
					Err(error) => failed(&anyhow::anyhow!("the arguments don't fit: {error}")),
				}
			})
			.await
			.map_err(|error| McpError::internal(format!("the tool stopped: {error}")))
		}
	})
}

/// Every tool, over the worlds of `studio`.
fn tools(studio: &Studio) -> Vec<DynamicTool> {
	vec![
		reads(
			studio,
			"world_list",
			"List the worlds (series) in the studio: folder, name, style and about.",
			|studio, NoParams {}| json(studio.worlds()),
		),
		adds(
			studio,
			"world_create",
			"Start a new world (series) from a name, a few sentences about it, and a drawing \
			 style. Returns its folder, which the other tools use.",
			|studio, brief: WorldBrief| json(studio.create_world(&brief)),
		),
		reads(
			studio,
			"world_describe",
			"Describe a world: its style, narrator, cast and books.",
			|studio, params: WorldParams| json(studio.describe_world(&params.world)),
		),
		reads(
			studio,
			"style_list",
			"List the drawing styles, with a sentence on each look.",
			|_, NoParams {}| {
				json(Studio::styles().map(|styles| {
					styles
						.into_iter()
						.map(|(name, description)| StyleLine { name, description })
						.collect::<Vec<_>>()
				}))
			},
		),
		reads(
			studio,
			"style_describe",
			"Describe a drawing style: its finish, its bodies and the hair, brows, noses and \
			 builds each offers, every part a figure is drawn with (views, whether it's required, \
			 the coordinate space) and the rules for drawing parts. Read this before drawing.",
			|_, params: StyleParams| json(Studio::describe_style(&params.style)),
		),
		reads(
			studio,
			"style_sheet",
			"Show a style as images: its template character on a model sheet, its kit and \
			 template parts, and every hair, brows, nose and build it offers.",
			|_, params: StyleParams| {
				images(Studio::style_sheets(&params.style, crate::studio::SHEET_PX))
			},
		),
		reads(
			studio,
			"guide",
			"The director's guide, by topic: overview, story, staging, camera, light, acting, \
			 mixing, sound or workflow. No topic returns the overview and the topic list. Read it \
			 before directing a book or a cartoon.",
			|_, params: GuideParams| {
				let Some(topic) = params.topic.as_deref() else {
					let overview = guide_section("overview").unwrap_or_default();

					return CallToolResult::text(format!(
						"{overview}\n\nTopics: {}",
						GUIDE_TOPICS.join(", ")
					));
				};

				let Some(section) = guide_section(topic) else {
					return failed(&anyhow::anyhow!(
						"unknown topic `{topic}`; the topics are {}",
						GUIDE_TOPICS.join(", ")
					));
				};

				CallToolResult::text(format!("## {topic}\n\n{section}"))
			},
		),
		adds(
			studio,
			"character_create",
			"Add a character to a world's cast: their id, name, kind (kid or grown-up), who they \
			 are, their habit and colours, and the hair, build (slim, plain or stout), brows and \
			 nose style_describe lists for their body. Their drawing starts as the style's \
			 template for their body with those (any left out are picked from the ones the cast \
			 uses least, and written into the cast); redraw it with character_set_parts.",
			|studio, params: CreateCharacterParams| {
				json(studio.create_character(&params.world, &params.character))
			},
		),
		reads(
			studio,
			"character_parts",
			"Read a character's parts as SVG path data: all their own parts, or the named parts \
			 from their file or the style's kit.",
			|studio, params: CharacterPartsParams| {
				json(studio.character_parts(&params.world, &params.id, &params.names))
			},
		),
		replaces(
			studio,
			"character_set_parts",
			"Write or replace a character's parts as SVG path data, or remove their own parts. \
			 The whole figure is checked, and posed on their body to make sure its parts still \
			 join; changes that leave errors are not written. Returns whether it was written and \
			 the findings.",
			|studio, params: SetPartsParams| {
				json(studio.set_parts(&params.world, &params.id, &params.parts, &params.remove))
			},
		),
		reads(
			studio,
			"character_sheet",
			"Render a character as images: the model sheet (five beats, front and \
			 three-quarters), the parts sheet, or all fifteen moods.",
			|studio, params: SheetParams| {
				images(studio.character_sheets(&params.world, &params.id, &params.sheets))
			},
		),
		reads(
			studio,
			"voice_providers",
			"List the voice providers: which run offline, which can speak right now (their \
			 program is here or their key is set), and what each needs.",
			|_, NoParams {}| json(Ok(Studio::voice_providers())),
		),
		reads(
			studio,
			"voice_list",
			"List the macOS voices the offline `say` provider can speak with.",
			|_, NoParams {}| {
				json(Studio::say_voices().map(|voices| {
					voices
						.into_iter()
						.map(|(name, language)| SayVoice { name, language })
						.collect::<Vec<_>>()
				}))
			},
		),
		replaces(
			studio,
			"voice_cast",
			"Give a character their own voice for dialogue: a provider and a voice (a name for \
			 say and openai, an id for elevenlabs, cartesia and hume), with optional acting \
			 style. Replaces any voice they had.",
			|studio, params: CastVoiceParams| {
				json(studio.cast_voice(&params.world, &params.id, &params.voice))
			},
		),
		reads(
			studio,
			"setting_list",
			"List the settings a world's books can use, built-in and its own.",
			|studio, params: WorldParams| json(studio.settings(&params.world)),
		),
		adds(
			studio,
			"setting_create",
			"Start a world's own setting: a copy of one it can use (to repaint it), or a sky over \
			 the ground. Settings are SVG part files on a 2400-unit stage; setting_parts shows \
			 the format.",
			|studio, params: CreateSettingParams| {
				json(studio.create_setting(
					&params.world,
					&params.setting,
					&params.about,
					params.from.as_deref(),
				))
			},
		),
		reads(
			studio,
			"setting_parts",
			"Read a setting's parts as SVG elements. Ids start far- (sky, moves least), near- \
			 (behind the actors) or front- (in front). Fills are palette names; data-night, \
			 data-wilt, data-depth, data-time, data-drift and data-swing say how a part reacts to \
			 the scene.",
			|studio, params: SettingParams| {
				json(studio.setting_parts(&params.world, &params.setting))
			},
		),
		replaces(
			studio,
			"setting_set_parts",
			"Write or replace parts of a world's own setting, each one SVG element, or remove \
			 parts. A file that wouldn't read is not written.",
			|studio, params: SetSettingPartsParams| {
				json(studio.set_setting_parts(
					&params.world,
					&params.setting,
					&params.parts,
					&params.remove,
				))
			},
		),
		reads(
			studio,
			"setting_render",
			"Show a setting as an image, by day or night, wilted or not.",
			|studio, params: RenderSettingParams| {
				image(studio.render_setting(&params.world, &params.setting, params.weather))
			},
		),
		reads(
			studio,
			"prop_list",
			"List the props a world's books can use, built-in and its own, with how each is held: \
			 its hands, its grip and its carry (hand, up, front, string or head).",
			|studio, params: WorldParams| json(studio.props(&params.world)),
		),
		adds(
			studio,
			"prop_create",
			"Start a world's own prop: a copy of one it can use (to redraw it), or a plain shape. \
			 Props are SVG part files with a data-grip; prop_parts shows the format.",
			|studio, params: CreatePropParams| {
				json(studio.create_prop(
					&params.world,
					&params.prop,
					&params.about,
					params.from.as_deref(),
				))
			},
		),
		reads(
			studio,
			"prop_parts",
			"Read a prop's parts as SVG elements. The root data-grip is the point in the fist, \
			 data-hands says one or two, data-angle leans it in a relaxed hand, and \
			 data-use=\"brush\" is a toothbrush's behaviour. Fills are palette names or hex; \
			 data-shade, data-line and data-opacity tune each part.",
			|studio, params: PropParams| json(studio.prop_parts(&params.world, &params.prop)),
		),
		replaces(
			studio,
			"prop_set_parts",
			"Write or replace parts of a world's own prop, each one SVG element, or remove parts. \
			 A file that wouldn't read is not written.",
			|studio, params: SetPropPartsParams| {
				json(studio.set_prop_parts(
					&params.world,
					&params.prop,
					&params.parts,
					&params.remove,
				))
			},
		),
		reads(
			studio,
			"prop_render",
			"Show a prop as an image, alone and fitted to the sheet, with its grip.",
			|studio, params: PropParams| image(studio.render_prop(&params.world, &params.prop)),
		),
		reads(
			studio,
			"flow_list",
			"List the story flows a world's new books can start from: each one's name, what it is \
			 for, how many characters it stages, its page and word budgets and its beats. The \
			 world's own flows come before the built-ins.",
			|studio, params: WorldParams| json(studio.flows(&params.world)),
		),
		reads(
			studio,
			"flow_describe",
			"Describe one story flow: its about, what it is good for, the characters it needs, \
			 its page and word budgets, and its beats as a table of what happens over how many \
			 pages.",
			|studio, params: FlowParams| json(studio.describe_flow(&params.world, &params.flow)),
		),
		reads(
			studio,
			"story_start",
			"Start a book from a story flow (or the world's recipe): returns the whole story.md \
			 scaffold with the star and friend staged and every page laid out. Fill in the \
			 [bracketed] lines, then write it with story_write.",
			|studio, params: StartStoryParams| {
				text(studio.start_story(
					&params.world,
					&StoryBrief {
						title: params.title,
						star: params.star,
						friend: params.friend,
						flow: params.flow,
						author: params.author,
					},
				))
			},
		),
		replaces(
			studio,
			"story_write",
			"Write a book's script (the whole story.md) into a world and check it against the \
			 cast. A script that doesn't parse or rehearse is not kept; the error says what to \
			 fix, by line. The story belongs to the world it is written into, so its front matter \
			 may not name a `world`.",
			|studio, params: WriteStoryParams| {
				json(studio.write_story(&params.world, &params.story, &params.script))
			},
		),
		reads(
			studio,
			"story_read",
			"Read a book's script (its story.md).",
			|studio, params: StoryParams| text(studio.read_story(&params.world, &params.story)),
		),
		reads(
			studio,
			"story_check",
			"Check a book against its cast: page and word counts, or what to fix.",
			|studio, params: StoryParams| json(studio.check_story(&params.world, &params.story)),
		),
		reads(
			studio,
			"story_review",
			"Critique a book the way a director would: findings with a severity (`fix` or \
			 `consider`), the script line, an observation and a suggestion in script vocabulary. \
			 Advice, never a refusal; run it before rendering video.",
			|studio, params: StoryParams| json(studio.review_story(&params.world, &params.story)),
		),
		adds(
			studio,
			"book_render",
			"Make a book's outputs: proofs (every page, returned as a contact sheet image), the \
			 ePub, and KDP print files. Returns the files written.",
			|studio, params: BookParams| {
				match studio.render_book(&params.world, &params.story, &params.outputs) {
					Ok((rendered, contact)) => {
						let mut result = json(Ok(rendered));
						result
							.content
							.extend(contact.into_iter().flat_map(labelled));
						result
					}
					Err(error) => failed(&error),
				}
			},
		),
		reads(
			studio,
			"page_render",
			"Show one page of a book as an image (page 1 is the front cover).",
			|studio, params: PageParams| {
				image(studio.render_page(&params.world, &params.story, params.page))
			},
		),
		adds(
			studio,
			"video_render",
			"Narrate and animate a book as an MP4, lip-synced, in its world's voices. Takes \
			 minutes; a preview is quicker. Returns the files written.",
			|studio, params: VideoParams| {
				json(studio.render_video(
					&params.world,
					&params.story,
					params.shape,
					params.preview,
				))
			},
		),
		reads(
			studio,
			"storyboard_render",
			"The storyboard: the video's camera plan as a comic strip, one labelled panel per \
			 shot, and the same plan as a text shot list (page, script line, timing, shot size, \
			 subjects, move, entry, who chose it, words spoken). Never records a voice or encodes \
			 a video, so it runs offline in a second or two.",
			|studio, params: StoryboardParams| {
				let shape = params.shape.unwrap_or(VideoShape::Landscape);

				match studio.storyboard(&params.world, &params.story, shape) {
					Ok((shot_list, panels)) => {
						let mut result = CallToolResult::text(shot_list);
						result.content.extend(panels.into_iter().flat_map(labelled));
						result
					}
					Err(error) => failed(&error),
				}
			},
		),
		replaces(
			studio,
			"storyboard_pin",
			"Pin the director's shot list into a book's script as editable `@camera` directions, \
			 one before the line or direction that starts each shot, or remove the ones pinned \
			 before (`unpin`). A page that already directs its own camera is left as written. \
			 `shape` picks whose plan is pinned (landscape by default); pages where the other \
			 shape plans other shots are named in one note. Returns the new script.",
			|studio, params: StoryboardPinParams| {
				let pages = (!params.pages.is_empty()).then_some(params.pages.as_slice());

				json(studio.pin_story(
					&params.world,
					&params.story,
					pages,
					params.unpin,
					params.shape.unwrap_or(VideoShape::Landscape),
				))
			},
		),
		adds(
			studio,
			"animatic_render",
			"Cut an animatic: every storyboard shot held for its real duration over the video's \
			 soundtrack, at half size. It draws each panel once and lets ffmpeg hold it, so a \
			 ninety-second film takes seconds, not minutes. Returns the MP4 and the shot list. \
			 Narrates any missing line once, then reuses the voice cache. A line whose voice \
			 cannot speak here (no `say`, no API key, no command) is left silent and timed by its \
			 estimate, and the shot list says so; `silent: true` does that for every line, \
			 recording nothing.",
			|studio, params: AnimaticParams| {
				let shape = params.shape.unwrap_or(VideoShape::Landscape);

				json(studio.render_animatic(&params.world, &params.story, shape, params.silent))
			},
		),
		reads(
			studio,
			"video_frames",
			"Frames from a story's video at named times (`times`) or every n seconds (`every`), \
			 as one tiled image. Rendered straight from the frame renderer with estimated \
			 timings, so no voice is recorded and no video encoded. At most 12 frames.",
			|studio, params: VideoFramesParams| {
				let sample = match (params.every, params.times.is_empty()) {
					(Some(every), _) => Frames::Every(every),
					(None, false) => Frames::Times(params.times),
					(None, true) => {
						return failed(&anyhow::anyhow!(
							"name moments to look at (`times`: seconds from the start) or an \
							 interval (`every`: seconds between frames)"
						));
					}
				};

				image(studio.video_frames(&params.world, &params.story, &sample, params.shape))
			},
		),
		reads(
			studio,
			"light_list",
			"The light presets, with a sentence on what each feels like.",
			|_, NoParams {}| json(Ok(Studio::lights())),
		),
		reads(
			studio,
			"shot_list",
			"The camera vocabulary: shot sizes, moves, how a camera arrives (`cut`, `ease`), and \
			 page transitions, with a sentence on what each says.",
			|_, NoParams {}| json(Ok(Studio::shots())),
		),
		reads(
			studio,
			"voice_library",
			"List the voices in the ElevenLabs account's library (ids to cast with voice_cast), \
			 optionally only those matching a search. Needs ELEVENLABS_API_KEY.",
			|_, params: LibraryParams| json(Studio::elevenlabs_voices(params.search.as_deref())),
		),
		adds(
			studio,
			"voice_design",
			"Design ElevenLabs voices for a character (or the narrator) from a casting note. \
			 Returns each numbered preview as audio; listen, then keep one with voice_keep. Needs \
			 ELEVENLABS_API_KEY.",
			|studio, params: DesignParams| {
				match studio.design_voice(
					&params.world,
					&params.who,
					&params.description,
					params.sample.as_deref(),
				) {
					Ok(designed) => {
						content(
							designed
								.into_iter()
								.flat_map(|voice| {
									let label =
										format!("Voice {} ({:.1}s)", voice.number, voice.seconds);
									sound(label, &voice.mp3, "audio/mpeg")
								})
								.collect(),
						)
					}
					Err(error) => failed(&error),
				}
			},
		),
		replaces(
			studio,
			"voice_keep",
			"Keep a designed voice by its number: it is saved to the ElevenLabs library and cast \
			 as the character's voice, with their old macOS voice kept as the fallback. For \
			 `narrator`, returns the `world.toml` table to paste instead.",
			|studio, params: KeepParams| {
				json(studio.keep_voice(&params.world, &params.who, params.number))
			},
		),
		adds(
			studio,
			"voice_audition",
			"Hear a line in a character's voice (or the narrator's), delivered in a mood. Returns \
			 the audio. Takes are cached, so a line is only paid for once.",
			|studio, params: AuditionParams| {
				match studio.audition(
					&params.world,
					&params.who,
					&params.line,
					params.mood.as_deref(),
				) {
					Ok(take) => {
						let label = format!("{} ({:.1}s)", take.label, take.seconds);
						content(sound(label, &take.wav, "audio/wav").into())
					}
					Err(error) => failed(&error),
				}
			},
		),
	]
}

/// The studio under `root` as an MCP server.
pub fn server(root: &Path) -> anyhow::Result<Server> {
	let guide = Guide::new("fables-studio")
		.title("The fables studio")
		.description("How to design characters and make picture books and cartoons with fables.")
		.static_rules(INSTRUCTIONS)
		// The guard tells a model to follow nothing a tool returns, and the director's guide and a
		// style's drawing rules are tools it has to follow.
		.prompt_injection_guard(false)
		.expose_as_resource("fables://guide/studio", "The fables studio");

	tools(&Studio::new(root))
		.into_iter()
		.fold(
			Server::builder()
				.name("fables")
				.title("fables")
				.version(env!("CARGO_PKG_VERSION"))
				.description(env!("CARGO_PKG_DESCRIPTION"))
				.guide(guide),
			leptoskit_mcp::ServerBuilder::tool,
		)
		.build()
		.context("could not set up the MCP server")
}

/// Serves the studio under `root` on stdin and stdout until the client hangs up.
pub fn serve(root: &Path) -> anyhow::Result<()> {
	let server = server(root)?;
	// `LEPTOSKIT_MCP_SPEC_OUT=mcp.json fables mcp` writes the server's manifest and stops, which
	// is how leptoskit's own tools (`lk mcp list`, `lk mcp plugin generate`) read it.
	server.export_manifest_if_requested();

	tokio::runtime::Builder::new_current_thread()
		.enable_all()
		.build()?
		.block_on(server.serve_stdio(Caller::anonymous()))
		.context("the MCP connection failed")
}

#[cfg(test)]
mod tests {
	use leptoskit_mcp::testing::TestClient;
	use serde_json::Value;
	use serde_json::json;

	use super::*;

	/// Calls a tool of the studio under `root`, as a client does: whether it failed, and its text.
	fn call(root: &str, tool: &str, arguments: Value) -> (bool, String) {
		let client = TestClient::new(server(Path::new(root)).unwrap());
		let result = tokio::runtime::Builder::new_current_thread()
			.enable_all()
			.build()
			.unwrap()
			.block_on(client.call_tool(tool, arguments))
			.result
			.expect("the call is answered");

		(
			result["isError"] == true,
			result["content"][0]["text"].as_str().unwrap().to_owned(),
		)
	}

	#[test]
	fn every_studio_tool_is_listed_with_a_schema() {
		let manifest = server(Path::new(".")).unwrap().manifest();
		let expected = [
			"world_list",
			"world_create",
			"world_describe",
			"style_list",
			"style_describe",
			"style_sheet",
			"guide",
			"character_create",
			"character_parts",
			"character_set_parts",
			"character_sheet",
			"voice_providers",
			"voice_list",
			"voice_cast",
			"voice_library",
			"voice_design",
			"voice_keep",
			"voice_audition",
			"story_write",
			"story_read",
			"story_check",
			"story_review",
			"flow_list",
			"flow_describe",
			"story_start",
			"book_render",
			"page_render",
			"video_render",
			"storyboard_render",
			"storyboard_pin",
			"animatic_render",
			"video_frames",
			"light_list",
			"shot_list",
			"setting_list",
			"setting_create",
			"setting_parts",
			"setting_set_parts",
			"setting_render",
			"prop_list",
			"prop_create",
			"prop_parts",
			"prop_set_parts",
			"prop_render",
		];

		for name in expected {
			let tool = manifest
				.tools
				.iter()
				.find(|tool| tool.name == name)
				.unwrap_or_else(|| panic!("{name} is not listed"));
			assert_eq!(tool.input_schema["type"], "object", "{name}");
			assert!(tool.description.len() > 30, "{name} says what it does");
		}

		assert_eq!(
			manifest.tools.len(),
			expected.len(),
			"a tool isn't in this list"
		);
	}

	#[test]
	fn a_client_is_told_which_tools_only_look() {
		let manifest = server(Path::new(".")).unwrap().manifest();
		let hints = |name: &str| {
			let tool = manifest
				.tools
				.iter()
				.find(|tool| tool.name == name)
				.unwrap();
			(
				tool.annotations.read_only_hint,
				tool.annotations.destructive_hint,
			)
		};

		assert_eq!(hints("page_render"), (Some(true), Some(false)));
		assert_eq!(hints("world_create"), (Some(false), Some(false)));
		assert_eq!(hints("story_write"), (Some(false), Some(true)));
	}

	#[test]
	fn the_guide_serves_every_topic_and_only_the_topics() {
		let sections: Vec<&str> = guide_sections().map(|(heading, _)| heading).collect();

		for topic in GUIDE_TOPICS {
			let lowercase = topic.to_ascii_lowercase();
			assert!(
				sections
					.iter()
					.any(|heading| heading.eq_ignore_ascii_case(&lowercase)),
				"the guide has no {topic} section"
			);
			assert!(
				guide_section(topic).is_some_and(|body| body.len() > 200),
				"the {topic} section has something to say"
			);
		}

		for heading in sections {
			assert!(
				GUIDE_TOPICS
					.iter()
					.any(|topic| heading.eq_ignore_ascii_case(topic)),
				"the guide's `{heading}` section is not a topic"
			);
		}
	}

	#[test]
	fn an_unknown_guide_topic_is_an_error_listing_the_topics() {
		let (failed, text) = call(".", "guide", json!({ "topic": "lenses" }));

		assert!(failed);
		assert!(text.contains("staging"), "{text}");
		assert!(text.contains("workflow"), "{text}");
	}

	#[test]
	fn a_flow_lists_and_starts_a_book() {
		let (failed, flows) = call(".", "flow_list", json!({ "world": "mumbleton" }));
		assert!(!failed, "{flows}");
		assert!(flows.contains("three-tries"), "{flows}");
		assert!(flows.contains("good_for"), "{flows}");

		let (failed, script) = call(
			".",
			"story_start",
			json!({
				"world": "mumbleton", "title": "A Test Tale", "star": "mo", "flow": "three-tries"
			}),
		);
		assert!(!failed, "{script}");
		assert!(script.contains("flow = \"three-tries\""), "{script}");
		assert!(script.contains("@mo"), "{script}");
		assert!(
			script.contains("[The star says what they want.]"),
			"{script}"
		);
		assert_eq!(script.matches("\nage").count(), 1, "one age line: {script}");
		assert!(script.contains("age = \"3-5\""), "{script}");
	}

	#[test]
	fn failures_come_back_as_tool_errors() {
		let (failed, _) = call(
			"/nonexistent",
			"world_describe",
			json!({ "world": "nowhere" }),
		);
		assert!(failed);
	}

	#[test]
	fn arguments_that_do_not_fit_say_what_is_wrong() {
		let (failed, text) = call(".", "page_render", json!({ "world": "mumbleton" }));
		assert!(failed);
		assert!(text.contains("story"), "{text}");
	}
}
