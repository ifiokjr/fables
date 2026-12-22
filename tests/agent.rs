//! An agent at the command line: it starts a world, adds a character, redraws a part, looks at the
//! pictures, invites a guest and looks at a book's video, with `fables` alone and no other tools.

use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Output;

fn fables(dir: &Path, args: &[&str]) -> Output {
	Command::new(env!("CARGO_BIN_EXE_fables"))
		.args(args)
		.current_dir(dir)
		.output()
		.expect("fables runs")
}

/// Runs a command that should work, and returns what it printed.
fn run(dir: &Path, args: &[&str]) -> String {
	let output = fables(dir, args);
	assert!(
		output.status.success(),
		"fables {args:?} failed:\n{}",
		String::from_utf8_lossy(&output.stderr)
	);
	String::from_utf8(output.stdout).unwrap()
}

/// Runs a command that should be refused, and returns the error.
fn refused(dir: &Path, args: &[&str]) -> String {
	let output = fables(dir, args);
	assert!(!output.status.success(), "fables {args:?} was not refused");
	String::from_utf8(output.stderr).unwrap()
}

/// Whether a file is a PNG with a picture's worth of bytes in it.
fn is_picture(path: &Path) -> bool {
	std::fs::read(path).is_ok_and(|png| png.starts_with(b"\x89PNG") && png.len() > 10_000)
}

/// Writes a book's script into a world under `dir`.
fn write_story(dir: &Path, world: &str, slug: &str, script: &str) -> PathBuf {
	let folder = dir.join("worlds").join(world).join("stories").join(slug);
	std::fs::create_dir_all(&folder).unwrap();
	let story = folder.join("story.md");
	std::fs::write(&story, script).unwrap();
	story
}

const NELL: &str = "+++\ntitle = \"Nell Nibbles\"\nauthor = \"A\"\nstar = \"nell\"\n+++\n# \
                    park\n@nell x=0.5 happy wave\nNell nibbled her nails.\n";

#[test]
fn an_agent_designs_a_character_and_looks_at_them() {
	let root = tempfile::tempdir().unwrap();
	let dir = root.path();

	assert!(run(dir, &["world", "list"]).contains("fables world new"));
	run(
		dir,
		&[
			"world",
			"new",
			"Nibbleton",
			"--style",
			"cartoon",
			"--about",
			"A town of small habits.",
		],
	);
	let worlds = run(dir, &["world", "list"]);
	assert!(
		worlds.contains("nibbleton") && worlds.contains("A town of small habits."),
		"{worlds}"
	);

	run(
		dir,
		&[
			"character",
			"new",
			"nell",
			"--name",
			"Nell Nibbles",
			"--habit",
			"Nibbles her nails.",
			"--extra",
			"glasses",
		],
	);
	let world = run(dir, &["world", "show", "nibbleton"]);
	assert!(world.contains("Nell Nibbles (kid, template)"), "{world}");
	assert!(world.contains("Nibbles her nails."), "{world}");

	// Redrawing a part gives her a file of her own; removing it goes back to the kit's.
	let ear = "M0 -20 C-16 -32 -36 -20 -34 2 C-32 22 -12 28 2 18 Z";
	run(dir, &["puppet", "set", "nell", "ear", "--d", ear]);
	let parts = run(dir, &["puppet", "parts", "nell", "ear"]);
	assert!(parts.starts_with("own"), "{parts}");
	assert!(run(dir, &["world", "show"]).contains("Nell Nibbles (kid, puppet)"));
	run(dir, &["puppet", "set", "nell", "--remove", "ear"]);
	let parts = run(dir, &["puppet", "parts", "nell", "ear"]);
	assert!(parts.starts_with("kit"), "{parts}");

	// A change that would break her is refused, and says why.
	let error = refused(dir, &["puppet", "set", "nell", "--remove", "head.front"]);
	assert!(error.contains("nothing was written"), "{error}");

	run(dir, &["puppet", "sheet", "nell", "--moods"]);
	for sheet in ["model", "parts", "moods"] {
		let file = dir.join(format!("out/puppets/nell-{sheet}.png"));
		assert!(is_picture(&file), "{}", file.display());
	}

	run(
		dir,
		&[
			"voice",
			"cast",
			"nell",
			"--provider",
			"say",
			"--name",
			"Karen",
		],
	);
	let cast = std::fs::read_to_string(dir.join("worlds/nibbleton/cast.toml")).unwrap();
	assert!(
		cast.contains("[nell.voice]") && cast.contains("name = \"Karen\""),
		"{cast}"
	);

	let missing = refused(dir, &["world", "show", "atlantis"]);
	assert!(missing.contains("fables world list"), "{missing}");
}

#[test]
fn an_agent_draws_a_place_and_a_prop() {
	let root = tempfile::tempdir().unwrap();
	let dir = root.path();
	run(dir, &["world", "new", "Nibbleton", "--style", "cartoon"]);

	run(dir, &["setting", "new", "harbour", "--from", "beach"]);
	run(dir, &["setting", "sheet", "harbour"]);
	run(dir, &["setting", "sheet", "harbour", "--night"]);
	let settings = dir.join("out/settings");
	assert!(is_picture(&settings.join("harbour.png")));
	assert!(is_picture(&settings.join("harbour-night.png")));
	assert_ne!(
		std::fs::read(settings.join("harbour.png")).unwrap(),
		std::fs::read(settings.join("harbour-night.png")).unwrap(),
		"night looks different"
	);

	run(dir, &["prop", "new", "lamp", "--from", "lantern"]);
	run(dir, &["prop", "sheet", "lamp"]);
	assert!(is_picture(&dir.join("out/props/lamp.png")));

	let shots = run(dir, &["shot", "list"]);
	for word in ["extreme-close", "tilt-up", "ease", "dissolve"] {
		assert!(shots.contains(word), "{word}: {shots}");
	}
}

#[test]
fn an_agent_looks_at_a_book_s_video_without_rendering_it() {
	let root = tempfile::tempdir().unwrap();
	let dir = root.path();
	run(dir, &["world", "new", "Nibbleton", "--style", "cartoon"]);
	run(dir, &["character", "new", "nell", "--name", "Nell Nibbles"]);
	let story = write_story(dir, "nibbleton", "nell-nibbles", NELL);
	let story = story.to_str().unwrap();

	run(dir, &["frames", story, "--every", "2"]);
	run(
		dir,
		&["frames", story, "--at", "1,2.5", "--format", "portrait"],
	);
	let frames = dir.join("out/nell-nibbles/riso/frames");
	assert!(is_picture(&frames.join("frames.png")));
	assert!(is_picture(&frames.join("frames-portrait.png")));

	let outside = refused(dir, &["frames", story, "--at", "999"]);
	assert!(outside.contains("outside the video"), "{outside}");
	refused(dir, &["frames", story]);
}

#[test]
fn an_agent_invites_a_guest_from_another_world() {
	let root = tempfile::tempdir().unwrap();
	let dir = root.path();
	let hill = dir.join("worlds/hill");
	let hill = hill.to_str().unwrap();
	let harbour = dir.join("worlds/harbour");
	let harbour = harbour.to_str().unwrap();
	run(dir, &["world", "new", "Harbour", "--style", "anime"]);
	run(dir, &["world", "new", "Hill", "--style", "cartoon"]);
	run(
		dir,
		&[
			"character",
			"new",
			"hana",
			"--name",
			"Hana",
			"--world",
			harbour,
		],
	);
	run(
		dir,
		&["character", "new", "mo", "--name", "Mo", "--world", hill],
	);

	// The host world names its neighbour and who could be invited.
	let world = run(dir, &["world", "show", "hill"]);
	assert!(world.contains("harbour/ (anime): hana"), "{world}");

	let story = write_story(
		dir,
		"hill",
		"the-visitor",
		"+++\ntitle = \"The Visitor\"\nauthor = \"A\"\nstar = \"mo\"\nguests = \
		 [\"harbour/hana\"]\n+++\n# park\n@mo x=0.3 worried\n@hana enter=right x=0.7 wave \
		 talk\n\"Hello!\" said Hana.\n@mo shocked\nMo had never met anybody from the harbour.\n",
	);
	run(dir, &["check", story.to_str().unwrap()]);
	run(dir, &["frames", story.to_str().unwrap(), "--at", "4"]);

	// A guest nobody can find is refused, naming the worlds that exist.
	let story = write_story(
		dir,
		"hill",
		"nobody",
		"+++\ntitle = \"Nobody\"\nauthor = \"A\"\nguests = [\"atlantis/pip\"]\n+++\n# park\n@pip \
		 x=0.5\nHi.\n",
	);
	let error = refused(dir, &["check", story.to_str().unwrap()]);
	assert!(
		error.contains("atlantis") && error.contains("harbour"),
		"{error}"
	);
}

#[test]
fn the_guide_starts_an_agent_off_and_serves_the_director_s_guide() {
	let dir = Path::new(".");
	let steps = run(dir, &["guide"]);
	assert!(steps.contains("fables world new"), "{steps}");
	assert!(steps.contains("workflow"), "the topics are listed: {steps}");
	assert!(run(dir, &["guide", "mixing"]).contains("Guests"));

	let error = refused(dir, &["guide", "lenses"]);
	assert!(error.contains("staging"), "{error}");
}

/// Every command the guide and the director's guide name, so neither can send somebody to one
/// that isn't there.
#[test]
fn every_command_the_guides_name_exists() {
	let guides = [
		fables::guide::START.to_owned(),
		include_str!("../docs/directing.md")
			.replace("\n   ", " ")
			.replace('\n', " "),
	];
	let mut named = 0;

	for guide in &guides {
		for command in guide.split("`fables ").skip(1) {
			let words: Vec<&str> = command
				.split('`')
				.next()
				.unwrap()
				.split_whitespace()
				.take_while(|word| word.chars().all(|c| c.is_ascii_lowercase()))
				.collect();
			let mut args = words.clone();
			args.push("--help");
			run(Path::new("."), &args);
			named += 1;
		}
	}

	assert!(named > 25, "only {named} commands found");
}
