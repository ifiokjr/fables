//! Narrated videos: the book performed, for `YouTube` (16:9) and Shorts, `TikTok` and Reels (9:16).
//!
//! The rehearsal that lays out the book also drives the video. The narrator reads each
//! paragraph, stage directions land as the narrator reaches them, and the characters lip-flap
//! to the narration. Frames are rendered in parallel and piped straight into ffmpeg.

pub mod acting;
pub mod audio;
pub mod director;
pub mod elevenlabs;
pub mod ffmpeg;
pub mod foley;
pub mod frames;
pub mod lipsync;
pub mod motion;
pub mod perform;
pub mod recording;
pub mod timeline;
pub mod voice;

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Stdio;

use anyhow::Context;
use anyhow::Result;
use anyhow::bail;
use anyhow::ensure;
use rayon::prelude::*;

use crate::art::pt;
use crate::cast::Cast;
use crate::press::storyboard;
use crate::stage::rehearse;
use crate::story::Story;
use crate::story::plain_text;
use crate::video::director::View;
use crate::video::frames::Format;
use crate::video::frames::Renderer;
use crate::video::timeline::Timeline;

/// Frames rendered together before being handed to ffmpeg in order.
const BATCH: usize = 48;

/// The longest video fables will make: half an hour. The frame count and the soundtrack are
/// sized from the timeline's duration, so no script may ask for more than this.
pub const MAX_SECONDS: f32 = 30.0 * 60.0;

/// Refuses a timeline too long to be a book's video, before anything is allocated from its
/// duration.
pub fn check_length(duration: f32) -> Result<()> {
	ensure!(
		duration.is_finite() && duration <= MAX_SECONDS,
		"the video would run {duration:.0}s; fables makes videos of at most {MAX_SECONDS:.0} \
		 seconds (30 minutes): trim the script with `~` book-only paragraphs, or shorten a \
		 `@pause` or `@hold`"
	);

	Ok(())
}

/// Options for a video build.
#[derive(Clone, Copy, Debug)]
pub struct Options {
	/// Half resolution at 15 fps, for checking timing quickly.
	pub preview: bool,
}

/// Narrates the story and lays out the timeline (shared by every format). Every new line is
/// recorded before the timeline is laid out, online voices a few at a time; a voice that
/// cannot record here is stood in for (see [`recording`]).
pub fn plan(story: &Story, cast: &Cast, cache: &Path) -> Result<Timeline> {
	let rehearsals = rehearse(story, cast)?;

	// A first read, timed by estimate, finds every line the video will speak.
	let mut lines = Vec::new();
	timeline::build(story, cast, &rehearsals, |line: &voice::Utterance<'_>| {
		lines.push(recording::Line::of(line));
		Ok(voice::silent(line, voice::estimated_seconds(line)))
	})?;
	let session = recording::Session::prepare(&lines, cast, cache, &mut |note| {
		eprintln!("  {note}");
	})?;

	let mut spoken = 0;
	let mut characters = std::collections::BTreeSet::new();
	let mut timeline = timeline::build(story, cast, &rehearsals, |line: &voice::Utterance<'_>| {
		spoken += 1;

		if line.delivery.mood.is_some() {
			characters.insert(format!("{:?}", line.voice));
		}

		session.speak(line, cache)
	})?;

	let own_voices = cast.members.values().any(|member| member.voice.is_some());
	eprintln!(
		"  {}",
		voiced_summary(
			spoken,
			characters.len(),
			timeline.duration,
			story.meta.video.cast_voices && !own_voices
		)
	);

	let sounds = cache.parent().unwrap_or(cache).join("sound");
	timeline.foley = foley::gather(story, &timeline, &sounds, true, &mut |note| {
		eprintln!("  {note}");
	})?;

	Ok(timeline)
}

/// The line a build prints once the story is narrated. `narrator_only` is a book that asks for
/// cast voices in a world where nobody has one: it says why no character spoke.
fn voiced_summary(spoken: usize, characters: usize, seconds: f32, narrator_only: bool) -> String {
	let why = if narrator_only {
		"; `cast-voices` is on but no cast member has a voice of their own, so the narrator reads \
		 everything (give one a voice with a `[<id>.voice]` table in the cast file)"
	} else {
		""
	};

	format!("voiced {spoken} lines ({characters} character voices), {seconds:.0}s total{why}")
}

/// Builds the soundtrack, captions file and one MP4 per format. Returns the video paths.
pub fn make(
	story: &Story,
	timeline: &Timeline,
	formats: &[Format],
	options: Options,
	dir: &Path,
) -> Result<Vec<PathBuf>> {
	check_length(timeline.duration)?;
	std::fs::create_dir_all(dir).with_context(|| format!("could not create {}", dir.display()))?;

	let soundtrack = dir.join("soundtrack.wav");
	audio::write(timeline, &soundtrack)?;

	let captions = dir.join(format!("{}.srt", story.slug));
	std::fs::write(&captions, srt(timeline))
		.with_context(|| format!("could not write {}", captions.display()))?;

	write_covers(story, timeline, dir)?;

	let mut outputs = Vec::new();

	for format in formats {
		let suffix = if options.preview { "-preview" } else { "" };
		let path = dir.join(format!("{}-{}{suffix}.mp4", story.slug, format.suffix()));
		encode(story, timeline, *format, options, &soundtrack, &path)?;
		outputs.push(path);
	}

	Ok(outputs)
}

fn encode(
	story: &Story,
	timeline: &Timeline,
	format: Format,
	options: Options,
	soundtrack: &Path,
	path: &Path,
) -> Result<()> {
	let fps: u32 = if options.preview { 15 } else { 30 };
	let (width, height) = format.size(options.preview);
	let renderer = Renderer::new(timeline, story, format, width, height);
	let frames = (timeline.duration * fps as f32).ceil() as usize;
	let clip = Clip {
		width,
		height,
		fps,
		frames,
		audio: Some(soundtrack),
		label: format.suffix(),
		quality: if options.preview {
			Quality::Draft
		} else {
			Quality::Final
		},
		mastered: true,
	};

	clip.encode(path, |index| {
		renderer
			.render(index as f32 / fps as f32, index as u64)
			.map(resvg::tiny_skia::Pixmap::take)
	})
}

/// A video to encode: size, frame rate, length and an optional soundtrack.
pub struct Clip<'a> {
	pub width: u32,
	pub height: u32,
	pub fps: u32,
	pub frames: usize,
	pub audio: Option<&'a Path>,
	/// Shown in progress output.
	pub label: &'a str,
	pub quality: Quality,
	/// Whether the soundtrack is mastered to −16 LUFS on the way in, as a published video's
	/// is. An animatic plays it as mixed.
	pub mastered: bool,
}

/// How hard the encoder works on a clip.
///
/// Both tune x264 for animation: flat colour and hard edges keep more detail with fewer bits,
/// so a cartoon comes out smaller at the same quality. On the books' own frames, `faster` with
/// that tuning made files 29% smaller than the `medium` preset did, with 40% less encoder CPU
/// and SSIM within 0.004.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
	/// The finished video, to publish.
	Final,
	/// A preview or a test clip, judged for timing and motion rather than for detail: a
	/// lighter preset and a higher CRF make it several times smaller and quicker.
	Draft,
}

impl Quality {
	/// The x264 preset, its CRF and the AAC bitrate.
	fn settings(self) -> (&'static str, &'static str, &'static str) {
		match self {
			Quality::Final => ("faster", "18", "192k"),
			Quality::Draft => ("veryfast", "23", "96k"),
		}
	}
}

impl Clip<'_> {
	/// The ffmpeg arguments that encode raw RGBA frames from stdin into an H.264 MP4 at
	/// `path`, with no sound.
	fn args(&self, path: &Path) -> Vec<std::ffi::OsString> {
		let mut args: Vec<std::ffi::OsString> = Vec::new();
		let mut push = |values: &[&str]| args.extend(values.iter().map(Into::into));
		let (preset, crf, _) = self.quality.settings();

		push(&[
			"-y",
			"-loglevel",
			"error",
			"-f",
			"rawvideo",
			"-pix_fmt",
			"rgba",
			"-s",
		]);
		push(&[&format!("{}x{}", self.width, self.height)]);
		push(&["-r", &self.fps.to_string(), "-i", "-"]);
		push(&[
			"-c:v",
			"libx264",
			"-preset",
			preset,
			"-tune",
			"animation",
			"-crf",
			crf,
			"-pix_fmt",
			"yuv420p",
			"-profile:v",
			"high",
			"-colorspace",
			"bt709",
			"-color_primaries",
			"bt709",
			"-color_trc",
			"bt709",
			"-movflags",
			"+faststart",
		]);
		args.push(path.into());

		args
	}

	/// The ffmpeg arguments that encode the soundtrack `audio` as AAC at `path`, mastered to
	/// −16 LUFS when the clip asks for it.
	fn sound_args(&self, audio: &Path, path: &Path) -> Vec<std::ffi::OsString> {
		let (_, _, bitrate) = self.quality.settings();
		let mut args: Vec<std::ffi::OsString> = ["-y", "-loglevel", "error", "-i"]
			.into_iter()
			.map(Into::into)
			.collect();
		args.push(audio.into());

		if self.mastered {
			args.extend(
				["-af", "loudnorm=I=-16:TP=-1.5:LRA=11"]
					.into_iter()
					.map(Into::into),
			);
		}

		args.extend(
			["-c:a", "aac", "-b:a", bitrate, "-ar", "48000"]
				.into_iter()
				.map(Into::into),
		);
		args.push(path.into());

		args
	}

	/// The ffmpeg arguments that put the encoded `picture` and `sound` together at `path`,
	/// copying both, and ending with the shorter.
	fn mux_args(picture: &Path, sound: &Path, path: &Path) -> Vec<std::ffi::OsString> {
		let mut args: Vec<std::ffi::OsString> = ["-y", "-loglevel", "error", "-i"]
			.into_iter()
			.map(Into::into)
			.collect();
		args.push(picture.into());
		args.push("-i".into());
		args.push(sound.into());
		args.extend(
			["-c", "copy", "-shortest", "-movflags", "+faststart"]
				.into_iter()
				.map(Into::into),
		);
		args.push(path.into());

		args
	}

	/// Renders every frame with `render` (RGBA bytes) and encodes an H.264 MP4 at `path`.
	///
	/// Performance: the soundtrack is mastered and encoded by a second ffmpeg while the frames
	/// render, then the two are put together without re-encoding either. In one ffmpeg, the
	/// loudness filter and the AAC encoder shared a single thread with the frames' colour
	/// conversion, and held up both.
	pub fn encode(
		&self,
		path: &Path,
		render: impl Fn(usize) -> Result<Vec<u8>> + Sync,
	) -> Result<()> {
		let (width, height, frames) = (self.width, self.height, self.frames);
		// Encoded under working names and moved into place when whole, so `path` never holds
		// a half-written file, or one two renders wrote at once.
		let target = path;
		let working = ffmpeg::partial(target);
		let stem = target.file_stem().unwrap_or_default().to_string_lossy();
		let picture = ffmpeg::partial(&target.with_file_name(format!("{stem}-picture.mp4")));
		let sound = ffmpeg::partial(&target.with_file_name(format!("{stem}-sound.m4a")));
		let path = if self.audio.is_some() {
			picture.as_path()
		} else {
			working.as_path()
		};
		let args = self.args(path);
		let sound_args = self.audio.map(|audio| self.sound_args(audio, &sound));

		ffmpeg::require(&args)?;

		if let Some(sound_args) = &sound_args {
			ffmpeg::require(sound_args)?;
		}

		let mut mastering = sound_args
			.map(|sound_args| {
				Command::new("ffmpeg")
					.args(&sound_args)
					.stdin(Stdio::null())
					.stdout(Stdio::null())
					.spawn()
					.context("could not run ffmpeg; install it to make videos")
			})
			.transpose()?;

		let mut ffmpeg = Command::new("ffmpeg")
			.args(&args)
			.stdin(Stdio::piped())
			// Never on our stdout: under `fables mcp` that is the protocol's channel.
			.stdout(Stdio::null())
			.spawn()
			.context("could not run ffmpeg; install it to make videos")?;
		let mut stdin = ffmpeg.stdin.take().context("ffmpeg has no stdin")?;
		let (sender, receiver) = std::sync::mpsc::sync_channel::<Vec<Vec<u8>>>(2);

		// Performance: a writer thread feeds ffmpeg while the next batch renders on every core,
		// so neither the encoder nor the rasteriser sits idle; the small channel bounds memory.
		let rendered = std::thread::scope(|scope| -> Result<()> {
			let writer = scope.spawn(move || -> Result<()> {
				for batch in receiver {
					for frame in batch {
						stdin
							.write_all(&frame)
							.context("ffmpeg stopped accepting frames")?;
					}
				}

				Ok(())
			});
			let mut last_report = 0;

			for start in (0..frames).step_by(BATCH) {
				let end = (start + BATCH).min(frames);
				let batch: Vec<Vec<u8>> = (start..end)
					.into_par_iter()
					.map(&render)
					.collect::<Result<_>>()?;

				if sender.send(batch).is_err() {
					break;
				}

				let percent = end * 100 / frames.max(1);

				if percent >= last_report + 10 {
					last_report = percent / 10 * 10;
					eprint!("\r  {} {width}x{height}: {percent}%", self.label);
					let _ = std::io::stdout().flush();
				}
			}

			drop(sender);
			writer
				.join()
				.map_err(|_| anyhow::anyhow!("the frame writer panicked"))?
		});

		let status = ffmpeg.wait().context("ffmpeg did not finish")?;
		eprintln!();
		let mastered = match mastering.as_mut() {
			Some(child) => child.wait().context("ffmpeg did not finish")?.success(),
			None => true,
		};
		let mut finished = rendered.is_ok() && status.success() && mastered;

		if finished && mastering.is_some() {
			finished = Command::new("ffmpeg")
				.args(Self::mux_args(&picture, &sound, &working))
				.stdin(Stdio::null())
				.stdout(Stdio::null())
				.status()
				.context("could not run ffmpeg; install it to make videos")?
				.success();
		}

		if mastering.is_some() {
			let _ = std::fs::remove_file(&picture);
			let _ = std::fs::remove_file(&sound);
		}

		ffmpeg::settle(&working, target, finished)?;
		rendered?;

		if !finished {
			bail!("ffmpeg failed while encoding {}", target.display());
		}

		Ok(())
	}
}

/// Still images the platforms ask for: a 1280×720 `YouTube` thumbnail and a 1080×1920 cover for
/// Shorts, `TikTok` and Reels, both taken from the title card once it has popped in.
fn write_covers(story: &Story, timeline: &Timeline, dir: &Path) -> Result<()> {
	let moment = timeline
		.shots
		.first()
		.map_or(2.0, |shot| (shot.start + shot.duration() * 0.6).min(2.4));

	for (format, width, height, name) in [
		(Format::Landscape, 1280, 720, "thumbnail"),
		(Format::Portrait, 1080, 1920, "cover-9x16"),
	] {
		let renderer = Renderer::new(timeline, story, format, width, height);
		let path = dir.join(format!("{}-{name}.jpg", story.slug));
		let pixmap = renderer.render(moment, 0)?;
		std::fs::write(&path, crate::raster::jpeg(&pixmap, 90)?)
			.with_context(|| format!("could not write {}", path.display()))?;
	}

	Ok(())
}

/// `SubRip` captions for `YouTube`'s closed captions (one cue per narrated paragraph).
pub fn srt(timeline: &Timeline) -> String {
	let mut out = String::new();
	let mut index = 1;

	for shot in &timeline.shots {
		for line in &shot.lines {
			let text = plain_text(&line.text);

			if text.is_empty() {
				continue;
			}

			let end = line.start + timeline.speeches[line.speech].duration();
			let _ = write!(
				out,
				"{index}\n{} --> {}\n{text}\n\n",
				stamp(line.start),
				stamp(end)
			);
			index += 1;
		}
	}

	out
}

fn stamp(seconds: f32) -> String {
	let millis = (seconds.max(0.0) * 1000.0).round() as u64;

	format!(
		"{:02}:{:02}:{:02},{:03}",
		millis / 3_600_000,
		millis / 60_000 % 60,
		millis / 1000 % 60,
		millis % 1000
	)
}

/// The animatic's frame rate.
const ANIMATIC_FPS: u32 = 24;

/// An animatic: the storyboard's shots held for their real durations over the video's
/// soundtrack, so timing can be judged before a full render. One plate is drawn per shot, and
/// every frame is cut from it: a still shot holds its plate, and a push or pan crops across a
/// wider one. Each shot's caption sits along the bottom and a progress bar runs along the top.
/// The soundtrack is written beside it as `soundtrack.wav`, mixed exactly as the video's.
///
/// Performance: the plates are drawn on every core and the frames are piped to ffmpeg the way
/// the video's are. Cutting them in an ffmpeg filter graph instead ran on a single thread and
/// took most of the time.
pub fn animatic(
	story: &Story,
	cast: &Cast,
	timeline: &Timeline,
	format: Format,
	dir: &Path,
) -> Result<PathBuf> {
	std::fs::create_dir_all(dir).with_context(|| format!("could not create {}", dir.display()))?;
	let cut = Cut::plan(story, cast, timeline, format)?;
	let soundtrack = dir.join("soundtrack.wav");
	let path = dir.join(format!("{}-animatic.mp4", story.slug));
	audio::write(timeline, &soundtrack)?;

	let clip = Clip {
		width: cut.width,
		height: cut.height,
		fps: ANIMATIC_FPS,
		frames: cut.frames,
		audio: Some(&soundtrack),
		label: "animatic",
		quality: Quality::Draft,
		mastered: false,
	};
	clip.encode(&path, |index| {
		cut.frame(index).map(resvg::tiny_skia::Pixmap::take)
	})?;

	Ok(path)
}

/// An animatic's shots, ready to cut frames from.
struct Cut {
	width: u32,
	height: u32,
	frames: usize,
	shots: Vec<CutShot>,
	/// The progress bar's track, with a tick where each shot begins.
	rail: resvg::tiny_skia::Pixmap,
}

/// One shot of an animatic.
struct CutShot {
	/// The shot's first frame in the cut, and how many frames it holds.
	first: usize,
	frames: usize,
	/// The drawn shot. A still shot's already carries its caption and the rail, so each of
	/// its frames is a copy of it with the bar drawn on.
	plate: resvg::tiny_skia::Pixmap,
	caption: resvg::tiny_skia::Pixmap,
	/// How the camera crosses the plate, for a shot that moves.
	travel: Option<Crossing>,
}

/// A crop's top-left corner and width on its plate, in plate pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Crop {
	x: f32,
	y: f32,
	width: f32,
}

/// A move across a plate: from one crop to another between two frames of the shot, eased
/// like the video's camera.
#[derive(Clone, Copy, Debug)]
struct Crossing {
	from: Crop,
	to: Crop,
	first: usize,
	last: usize,
}

impl Crossing {
	/// The crop at frame `on` of the shot.
	fn at(&self, on: usize) -> Crop {
		let span = self.last.saturating_sub(self.first).max(1) as f32;
		let t = ((on as f32 - self.first as f32) / span).clamp(0.0, 1.0);
		let p = t * t * (3.0 - 2.0 * t);
		let mix = |a: f32, b: f32| a + (b - a) * p;

		Crop {
			x: mix(self.from.x, self.to.x),
			y: mix(self.from.y, self.to.y),
			width: mix(self.from.width, self.to.width),
		}
	}
}

impl Cut {
	/// Draws every shot's plate and caption, on every core.
	fn plan(story: &Story, cast: &Cast, timeline: &Timeline, format: Format) -> Result<Cut> {
		let portrait = format == Format::Portrait;
		let (width, height) = if portrait { (540, 960) } else { (960, 540) };
		let rows = storyboard::plan(story, timeline, cast, portrait);

		ensure!(!rows.is_empty(), "the animatic has no shots to hold");

		let views = storyboard::views(story, timeline, &rows, portrait);
		let bounds = storyboard::frame_bounds(&rows, ANIMATIC_FPS);
		let total = bounds.last().map_or(1, |(_, last)| (*last).max(1));
		let rail = progress_rail(&bounds, total, width)?;
		let mut first = 0;
		let starts: Vec<usize> = bounds
			.iter()
			.map(|(start, end)| {
				let at = first;
				first += end - start;
				at
			})
			.collect();

		let shots = rows
			.par_iter()
			.zip(&views)
			.zip(&bounds)
			.zip(&starts)
			.map(|(((row, (start, end)), (from, to)), &first)| {
				let (union, plate_aspect) = union_view(*start, *end, format.aspect());
				// A still shot is drawn at output size and held as it is. Only a move needs a
				// larger plate to crop from.
				let supersample = if row.movement.is_some() { 1.6 } else { 1.0 };
				let plate_h = (f64::from(height) * supersample).round() as u32;
				let plate_w = (f64::from(plate_h) * f64::from(plate_aspect)).round() as u32;
				let renderer = Renderer::new(timeline, story, format, plate_w, plate_h)
					.with_aspect(plate_aspect);
				let mut plate = renderer.render_view(row.start + row.hold * 0.5, 0, union)?;
				let caption = storyboard::animatic_caption(row, width, portrait)?;
				let frames = to - from;
				let scale = plate_w as f32 / union.width(plate_aspect);
				let crop = |view: View| {
					Crop {
						x: (view.centre.x
							- view.width(format.aspect()) / 2.0
							- (union.centre.x - union.width(plate_aspect) / 2.0))
							* scale,
						y: (view.centre.y
							- view.height / 2.0 - (union.centre.y - union.height / 2.0))
							* scale,
						width: view.width(format.aspect()) * scale,
					}
				};
				let opening = crop(*start);
				let travel = end.map(|end| {
					let at = |time: f32| frame(time, row.start, *from, *to, ANIMATIC_FPS);

					Crossing {
						from: opening,
						to: crop(end),
						first: row.move_start.map_or(0, at),
						last: row.move_end.map_or(frames, at),
					}
				});
				let travel = travel.filter(|travel| travel.last > travel.first);

				if travel.is_none() {
					if (plate_w, plate_h) != (width, height) {
						plate = cropped(&plate, opening, width, height)?;
					}

					overlay(&mut plate, &caption, 0, height - caption.height());
					overlay(&mut plate, &rail, 0, 0);
				}

				Ok(CutShot {
					first,
					frames,
					plate,
					caption,
					travel,
				})
			})
			.collect::<Result<Vec<_>>>()?;

		Ok(Cut {
			width,
			height,
			frames: shots.last().map_or(0, |shot| shot.first + shot.frames),
			shots,
			rail,
		})
	}

	/// Frame `index` of the cut.
	fn frame(&self, index: usize) -> Result<resvg::tiny_skia::Pixmap> {
		let at = self
			.shots
			.partition_point(|shot| shot.first <= index)
			.max(1) - 1;
		let shot = &self.shots[at];
		let mut frame = match shot.travel {
			None => shot.plate.clone(),
			Some(travel) => {
				let mut frame = cropped(
					&shot.plate,
					travel.at(index - shot.first),
					self.width,
					self.height,
				)?;
				overlay(
					&mut frame,
					&shot.caption,
					0,
					self.height - shot.caption.height(),
				);
				overlay(&mut frame, &self.rail, 0, 0);
				frame
			}
		};

		// The bar grows from the left as the cut plays: at the last frame it spans the frame.
		let reach = ((index + 1) as f32 / self.frames.max(1) as f32 * self.width as f32).floor();

		if let Some(bar) = resvg::tiny_skia::Rect::from_xywh(0.0, 0.0, reach, BAR as f32) {
			let mut paint = resvg::tiny_skia::Paint::default();
			paint.set_color_rgba8(0xff, 0xc9, 0x3c, 0xff);
			frame.fill_rect(bar, &paint, resvg::tiny_skia::Transform::identity(), None);
		}

		Ok(frame)
	}
}

/// `crop` of `plate`, scaled to fill a `width` by `height` frame.
fn cropped(
	plate: &resvg::tiny_skia::Pixmap,
	crop: Crop,
	width: u32,
	height: u32,
) -> Result<resvg::tiny_skia::Pixmap> {
	let mut frame = resvg::tiny_skia::Pixmap::new(width, height).context("frame too large")?;
	let scale = width as f32 / crop.width;
	frame.draw_pixmap(
		0,
		0,
		plate.as_ref(),
		&resvg::tiny_skia::PixmapPaint {
			quality: resvg::tiny_skia::FilterQuality::Bicubic,
			..resvg::tiny_skia::PixmapPaint::default()
		},
		resvg::tiny_skia::Transform::from_row(
			scale,
			0.0,
			0.0,
			scale,
			-crop.x * scale,
			-crop.y * scale,
		),
		None,
	);

	Ok(frame)
}

/// Lays `top` over `base` with its top-left corner at `(x, y)`.
fn overlay(base: &mut resvg::tiny_skia::Pixmap, top: &resvg::tiny_skia::Pixmap, x: u32, y: u32) {
	base.draw_pixmap(
		x as i32,
		y as i32,
		top.as_ref(),
		&resvg::tiny_skia::PixmapPaint::default(),
		resvg::tiny_skia::Transform::identity(),
		None,
	);
}

/// The progress bar's height, in pixels.
const BAR: u32 = 6;

/// The track the progress bar runs along: a dark rail with a tick where each shot begins, so
/// the bar shows where the cut is among its shots.
fn progress_rail(
	bounds: &[(usize, usize)],
	total: usize,
	width: u32,
) -> Result<resvg::tiny_skia::Pixmap> {
	let mut svg = format!(
		r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{BAR}"><rect width="{width}" height="{BAR}" fill="#2a2238" fill-opacity="0.6"/>"##
	);

	for (first, _) in bounds.iter().skip(1) {
		let x = *first as f32 / total as f32 * width as f32;
		let _ = write!(
			svg,
			r##"<rect x="{:.1}" width="2" height="{BAR}" fill="#f4ede1" fill-opacity="0.85"/>"##,
			x - 1.0
		);
	}

	svg.push_str("</svg>");

	crate::raster::render(&svg)
}

/// An absolute time as an output frame, kept inside the shot.
fn frame(time: f32, start: f32, first: usize, last: usize, fps: u32) -> usize {
	let fps = f32::from(u16::try_from(fps).unwrap_or(u16::MAX));
	let frame = ((time - start) * fps).round().max(0.0) as usize;

	frame.clamp(0, last.saturating_sub(first).max(1))
}

/// The bounding view that holds both the opening and closing views, and the plate's aspect.
fn union_view(start: View, end: Option<View>, aspect: f32) -> (View, f32) {
	let Some(end) = end else {
		return (start, aspect);
	};
	let rect = |view: View| {
		(
			view.centre.x - view.width(aspect) / 2.0,
			view.centre.y - view.height / 2.0,
			view.centre.x + view.width(aspect) / 2.0,
			view.centre.y + view.height / 2.0,
		)
	};
	let (sl, st, sr, sb) = rect(start);
	let (el, et, er, eb) = rect(end);
	let (left, right) = (sl.min(el), sr.max(er));
	let (top, bottom) = (st.min(et), sb.max(eb));
	let height = bottom - top;

	(
		View {
			centre: pt(f32::midpoint(left, right), f32::midpoint(top, bottom)),
			height,
		},
		(right - left) / height.max(1.0),
	)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_voiced_line_says_why_nobody_has_a_character_voice() {
		let plain = voiced_summary(12, 2, 61.4, false);
		assert_eq!(plain, "voiced 12 lines (2 character voices), 61s total");

		let narrator = voiced_summary(12, 0, 61.4, true);
		assert!(narrator.starts_with(&voiced_summary(12, 0, 61.4, false)));
		assert!(
			narrator.contains("no cast member has a voice of their own"),
			"{narrator}"
		);
	}

	#[test]
	fn srt_timestamps_are_well_formed() {
		assert_eq!(stamp(0.0), "00:00:00,000");
		assert_eq!(stamp(83.4567), "00:01:23,457");
		assert_eq!(stamp(3725.0), "01:02:05,000");
	}

	/// A timeline longer than fables will make, built without recording a word.
	fn long_video() -> (Story, Timeline) {
		let pages: String = (0..31).map(|_| "# park\n@pause 60\n").collect();
		let story = crate::story::parse(&format!(
			"+++\ntitle = \"Long\"\nauthor = \"A\"\n+++\n{pages}"
		))
		.unwrap();
		let cast = Cast::default();
		let rehearsals = rehearse(&story, &cast).unwrap();
		let timeline = timeline::build(&story, &cast, &rehearsals, |_| {
			Ok(voice::Speech {
				text: String::new(),
				samples: Vec::new(),
				envelope: Vec::new(),
				track: lipsync::Track::default(),
			})
		})
		.unwrap();

		(story, timeline)
	}

	/// The filters fables may use when it encodes video: all of them part of libavfilter
	/// itself, with no external library, so every ffmpeg build has them. `drawtext` (freetype)
	/// and the like are not here on purpose: Homebrew's ffmpeg, for one, ships without them.
	const ALWAYS_BUILT: &[&str] = &["loudnorm"];

	fn clip(audio: Option<&Path>, mastered: bool) -> Clip<'_> {
		Clip {
			width: 1920,
			height: 1080,
			fps: 30,
			frames: 30,
			audio,
			label: "16x9",
			quality: Quality::Final,
			mastered,
		}
	}

	#[test]
	fn the_video_encode_uses_only_what_every_ffmpeg_has() {
		let soundtrack = Path::new("soundtrack.wav");
		let out = Path::new("out.mp4");
		let mastered = clip(Some(soundtrack), true);
		let picture = mastered.args(out);
		let sound = mastered.sound_args(soundtrack, Path::new("sound.m4a"));
		let mux = Clip::mux_args(out, Path::new("sound.m4a"), Path::new("both.mp4"));

		assert_eq!(ffmpeg::encoders_in(&picture), ["libx264"]);
		assert_eq!(ffmpeg::encoders_in(&sound), ["aac"]);
		assert_eq!(ffmpeg::filters_in(&sound), ["loudnorm"]);
		assert!(
			ffmpeg::encoders_in(&mux).is_empty(),
			"the mux copies both streams"
		);
		let filters: Vec<String> = [&picture, &sound, &mux]
			.into_iter()
			.flat_map(|args| ffmpeg::filters_in(args))
			.collect();
		assert_eq!(filters, ["loudnorm"], "only the sound is filtered");

		for filter in ffmpeg::filters_in(&sound) {
			assert!(ALWAYS_BUILT.contains(&filter.as_str()), "{filter}");
		}

		let as_mixed = clip(Some(soundtrack), false).sound_args(soundtrack, out);
		assert!(
			ffmpeg::filters_in(&as_mixed).is_empty(),
			"an animatic plays as mixed"
		);
	}

	/// A story whose first shot pushes in slowly and whose second holds still.
	fn push_then_hold() -> (Story, Cast, Timeline) {
		let story = crate::story::parse(
			"+++\ntitle = \"T\"\nauthor = \"A\"\nstar = \"kid\"\n+++\n# park\n@kid x=0.3\n@camera \
			 move=push over=3\nand then they sat there quietly for a very long while indeed until \
			 the sun went down.\n# park\nThe end.\n",
		)
		.unwrap();
		let cast = Cast::parse("[kid]\nname = \"Kid\"\n").unwrap();
		let rehearsals = rehearse(&story, &cast).unwrap();
		let timeline = timeline::build(&story, &cast, &rehearsals, |line| {
			Ok(voice::silent(line, 4.0))
		})
		.unwrap();

		(story, cast, timeline)
	}

	#[test]
	fn the_animatic_holds_every_shot_for_its_time_and_crosses_a_moving_one() {
		let (story, cast, timeline) = push_then_hold();

		for format in [Format::Landscape, Format::Portrait] {
			let cut = Cut::plan(&story, &cast, &timeline, format).unwrap();
			let bounds = storyboard::frame_bounds(
				&storyboard::plan(&story, &timeline, &cast, format == Format::Portrait),
				ANIMATIC_FPS,
			);
			let held: usize = bounds.iter().map(|(first, last)| last - first).sum();

			assert_eq!(cut.frames, held, "every shot is held for its frames");
			assert!(
				cut.shots
					.windows(2)
					.all(|pair| pair[0].first + pair[0].frames == pair[1].first)
			);

			let still = cut
				.shots
				.iter()
				.find(|shot| shot.travel.is_none())
				.expect("a held shot");
			let moving = cut
				.shots
				.iter()
				.find_map(|shot| shot.travel)
				.expect("a push");
			assert_ne!(
				moving.at(moving.first),
				moving.at(moving.last),
				"the push moves"
			);
			assert_eq!(moving.at(0), moving.from);
			assert_eq!(moving.at(moving.last + 10), moving.to);

			// Two frames of a held shot differ only in how far the bar has grown.
			let a = cut.frame(still.first).unwrap();
			let b = cut.frame(still.first + still.frames - 1).unwrap();
			assert_eq!((a.width(), a.height()), (cut.width, cut.height));
			let row = a.width() as usize * 4;
			let below_bar = BAR as usize * row;
			assert_eq!(a.data()[below_bar..], b.data()[below_bar..]);
			assert_ne!(a.data()[..below_bar], b.data()[..below_bar]);
		}
	}

	#[test]
	fn a_video_longer_than_half_an_hour_is_refused_before_it_allocates() {
		let (story, timeline) = long_video();
		assert!(timeline.duration > MAX_SECONDS, "{}", timeline.duration);

		let dir = tempfile::tempdir().unwrap();
		let video = dir.path().join("video");
		let error = format!(
			"{:#}",
			make(&story, &timeline, &[], Options { preview: true }, &video).unwrap_err()
		);
		assert!(error.contains("30 minutes"), "{error}");
		assert!(!video.exists(), "nothing is made for a refused video");

		let soundtrack = dir.path().join("soundtrack.wav");
		let error = format!("{:#}", audio::write(&timeline, &soundtrack).unwrap_err());
		assert!(error.contains("30 minutes"), "{error}");
		assert!(!soundtrack.exists(), "no soundtrack is allocated");
	}
}
