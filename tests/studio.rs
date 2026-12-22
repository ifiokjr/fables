//! The studio as a server uses it: every operation names worlds, books, characters, settings and
//! props by slug, so nothing outside the root can be read or written, whoever is asking.

use std::path::Path;

use fables::studio::CharacterBrief;
use fables::studio::Frames;
use fables::studio::SettingWeather;
use fables::studio::StoryBrief;
use fables::studio::Studio;
use fables::studio::VideoShape;
use fables::studio::VoiceChoice;
use fables::studio::WorldBrief;

const WORLD: &str = "nibbleton";
const SCRIPT: &str = "+++\ntitle = \"Probe\"\nauthor = \"A\"\n+++\n# park\nHi.\n";

/// A settings file outside the root, with the parts a setting needs, so only the sandbox can
/// refuse copying it in.
const DECOY: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-160 -160 2720 2720" data-ground="2080">
  <title>Decoy</title>
  <path id="near-secret-vault" d="M0 0 L100 100 Z" fill="moss"/>
</svg>"#;

fn world(name: &str) -> WorldBrief {
	WorldBrief {
		name: name.into(),
		about: None,
		style: None,
		author: None,
	}
}

fn character(id: &str) -> CharacterBrief {
	serde_json::from_value(serde_json::json!({
		"id": id,
		"name": "Nell Nibbles",
		"colours": {
			"skin": "#f4c766", "hair": "#7a4a35", "top": "#ec7aa6", "trim": "#fff8ef",
			"bottom": "#2e9a90", "shoes": "#7a5cb8", "eyes": "#5d9e5a"
		}
	}))
	.unwrap()
}

/// A studio with a world, somebody in it, a book, a setting and a prop, so that a relative `..`
/// has folders to walk through.
fn studio(root: &Path) -> Studio {
	let studio = Studio::new(root);
	studio.create_world(&world("Nibbleton")).unwrap();
	studio.create_character(WORLD, &character("nell")).unwrap();
	studio.write_story(WORLD, "nell-nibbles", SCRIPT).unwrap();
	studio
		.create_setting(WORLD, "harbour", "The harbour wall", None)
		.unwrap();
	studio.create_prop(WORLD, "lamp", "A lamp", None).unwrap();
	studio
}

/// Every operation that takes a name, given `name`: which ones accepted it.
fn accepted(studio: &Studio, name: &str) -> Vec<&'static str> {
	let shape = VideoShape::Landscape;
	let say = VoiceChoice {
		provider: "say".into(),
		name: Some("Daniel".into()),
		..VoiceChoice::default()
	};
	let day = SettingWeather::default();
	let start = StoryBrief {
		title: "Probe".into(),
		star: "nell".into(),
		friend: None,
		flow: None,
		author: Some("A".into()),
	};

	[
		("world", studio.world(name).is_ok()),
		("describe_world", studio.describe_world(name).is_ok()),
		("flows", studio.flows(name).is_ok()),
		("start_story", studio.start_story(name, &start).is_ok()),
		("settings", studio.settings(name).is_ok()),
		("props", studio.props(name).is_ok()),
		(
			"create_character",
			studio.create_character(WORLD, &character(name)).is_ok(),
		),
		(
			"character_parts",
			studio.character_parts(WORLD, name, &[]).is_ok(),
		),
		("set_parts", studio.set_parts(WORLD, name, &[], &[]).is_ok()),
		(
			"template_puppet",
			studio.template_puppet(WORLD, name, None).is_ok(),
		),
		(
			"character_sheets",
			studio.character_sheets(WORLD, name, &[]).is_ok(),
		),
		("cast_voice", studio.cast_voice(WORLD, name, &say).is_ok()),
		(
			"audition",
			studio.audition(WORLD, name, "Hi.", None).is_ok(),
		),
		("keep_voice", studio.keep_voice(WORLD, name, 1).is_ok()),
		(
			"write_story",
			studio.write_story(WORLD, name, SCRIPT).is_ok(),
		),
		("read_story", studio.read_story(WORLD, name).is_ok()),
		("check_story", studio.check_story(WORLD, name).is_ok()),
		("review_story", studio.review_story(WORLD, name).is_ok()),
		("render_book", studio.render_book(WORLD, name, &[]).is_ok()),
		("render_page", studio.render_page(WORLD, name, 1).is_ok()),
		("storyboard", studio.storyboard(WORLD, name, shape).is_ok()),
		(
			"pin_story",
			studio.pin_story(WORLD, name, None, false, shape).is_ok(),
		),
		(
			"render_animatic",
			studio.render_animatic(WORLD, name, shape, true).is_ok(),
		),
		(
			"video_frames",
			studio
				.video_frames(WORLD, name, &Frames::Times(vec![0.0]), shape)
				.is_ok(),
		),
		(
			"render_video",
			studio.render_video(WORLD, name, shape, true).is_ok(),
		),
		(
			"create_setting",
			studio.create_setting(WORLD, name, "Probe", None).is_ok(),
		),
		(
			"create_setting from",
			studio
				.create_setting(WORLD, "stolen", "Probe", Some(name))
				.is_ok(),
		),
		("setting_parts", studio.setting_parts(WORLD, name).is_ok()),
		(
			"set_setting_parts",
			studio.set_setting_parts(WORLD, name, &[], &[]).is_ok(),
		),
		(
			"render_setting",
			studio.render_setting(WORLD, name, day).is_ok(),
		),
		(
			"create_prop",
			studio.create_prop(WORLD, name, "Probe", None).is_ok(),
		),
		(
			"create_prop from",
			studio
				.create_prop(WORLD, "stolen", "Probe", Some(name))
				.is_ok(),
		),
		("prop_parts", studio.prop_parts(WORLD, name).is_ok()),
		(
			"set_prop_parts",
			studio.set_prop_parts(WORLD, name, &[], &[]).is_ok(),
		),
		("render_prop", studio.render_prop(WORLD, name).is_ok()),
	]
	.into_iter()
	.filter_map(|(operation, worked)| worked.then_some(operation))
	.collect()
}

#[test]
fn a_path_outside_the_root_is_refused_by_every_operation() {
	// The root and the decoy are siblings, so the relative `..` forms really do leave the root.
	let base = tempfile::tempdir().unwrap();
	let root = base.path().join("root");
	let outside = base.path().join("outside");
	std::fs::create_dir_all(&root).unwrap();
	let decoy = outside.join("decoy.svg");
	let away = outside.join("worlds/away");
	std::fs::create_dir_all(away.join("stories/book")).unwrap();
	std::fs::write(&decoy, DECOY).unwrap();
	std::fs::write(away.join("world.toml"), "name = \"Away\"\n").unwrap();
	std::fs::write(away.join("stories/book/story.md"), SCRIPT).unwrap();

	let studio = studio(&root);

	for name in [
		// Starting a setting appends `.svg`, so the decoy is named without it too.
		decoy.with_extension("").display().to_string(),
		decoy.display().to_string(),
		"../../../outside/decoy".into(),
		"../../../../outside/decoy".into(),
		"../worlds/away".into(),
		"/etc/passwd".into(),
		"..".into(),
	] {
		assert_eq!(accepted(&studio, &name), Vec::<&str>::new(), "`{name}`");
	}

	// A display name is slugified rather than refused, and lands under `worlds/`.
	let created = studio.create_world(&world("../../outside")).unwrap();
	assert_eq!(created.folder, "outside");
	assert!(root.join("worlds/outside").is_dir());
	assert!(!outside.join("outside").exists() && !root.join("outside").exists());

	assert_eq!(std::fs::read_to_string(&decoy).unwrap(), DECOY, "untouched");
	for stolen in ["settings/stolen.svg", "props/stolen.svg"] {
		assert!(!root.join("worlds").join(WORLD).join(stolen).exists());
	}
}

#[test]
fn the_plan_is_pinned_unpinned_and_cut_as_an_animatic() {
	let root = tempfile::tempdir().unwrap();
	let studio = studio(root.path());
	let shape = VideoShape::Landscape;
	let script = "+++\ntitle = \"Nell Nibbles\"\nauthor = \"A\"\nstar = \"nell\"\n+++\n# \
	              park\n@nell x=0.5 happy wave\nNell nibbled her nails, and waited for the bus.\n";
	studio.write_story(WORLD, "nell-nibbles", script).unwrap();

	let pinned = studio
		.pin_story(WORLD, "nell-nibbles", None, false, shape)
		.unwrap();
	assert!(pinned.pinned > 0 && pinned.script.contains("// pinned"));

	let unpinned = studio
		.pin_story(WORLD, "nell-nibbles", None, true, shape)
		.unwrap();
	assert_eq!(unpinned.unpinned, pinned.pinned);
	assert_eq!(unpinned.script, script);

	// `silent` records nothing, so this runs on any machine with ffmpeg, voice or none.
	let animatic = studio
		.render_animatic(WORLD, "nell-nibbles", shape, true)
		.unwrap();
	assert!(root.path().join(&animatic.file).is_file(), "{animatic:?}");
	assert!(animatic.seconds > 0.0);
	assert!(
		animatic.shot_list.contains("shot list (landscape)"),
		"{animatic:?}"
	);
}
