# Performance

How fast fables builds a book, how much memory it takes and how many bytes it writes, measured
the same way every time so a change can be held to numbers rather than impressions.

## Measuring

```bash
scripts/bench.py                 # every quick case, three runs each, medians
scripts/bench.py --full          # also the 1080p video (minutes)
scripts/bench.py --only proofs,video-preview --json out/bench.json
```

The script builds the release binary, copies one example book's world into a scratch folder
and swaps its voices for a stand-in that writes a tone as long as each line takes to read, so
the video's timing is real and nothing depends on `say`, an API key or the network. Takes are
recorded once before anything is timed. For each case it reports:

| Column | Meaning |
| --- | --- |
| wall s | Median seconds from start to finish: the wait a person sees. |
| cpu s | Median CPU seconds, user and system, of fables and every ffmpeg it runs. |
| peak MB | The largest resident memory of any one process in the runs. |
| out MB | Bytes written to the output folder, recorded takes left out. |

Wall times on a shared machine drift by about 10% from run to run; compare CPU seconds and
bytes when two runs disagree, and run the old and new binaries back to back
(`--fables <path>`) rather than against an old table.

## Results

*Stinky McStinkbreath* (31 pages, 172 seconds of video), Linux x86-64, 4 cores, ffmpeg 6.1.

### Round two

| Case | Wall s | CPU s | Peak MB | Out MB |
| --- | --- | --- | --- | --- |
| proofs | 1.30 → 0.82 | 4.19 → 2.89 | 97 → 106 | 67.9 → 90.2 |
| storyboard | 0.96 → 0.89 | 3.06 → 2.92 | 206 → 228 | 17.4 → 19.9 |
| ebook | 1.38 → 1.49 | 4.05 → 4.22 | 195 → 193 | 8.18 → 8.18 |
| print | 4.52 → 4.43 | 13.9 → 13.9 | 434 → 430 | 58.4 → 58.4 |
| animatic | 18.4 → 14.1 | 29.0 → 38.0 | 641 → 700 | 43.2 → 39.5 |
| video --preview | 45.9 → 42.6 | 174 → 162 | 343 → 235 | 56.8 → 56.8 |

Before is `main` at ba93a8a; after is the round-two branch, run back to back. Proof and
storyboard images trade bytes for speed again (see PNGs below). Every page and every raw
video frame is still the same, pixel for pixel: the proofs and ePub pages of all 21 books
decode identically, and the frames fables hands ffmpeg for the preview video hash
identically. The video's sound decodes identically too, apart from the last 12 ms of AAC
padding. The animatic's frames are now cut in fables: still shots match the old ones to
within encoding noise (45 dB PSNR), and a push or pan now moves smoothly by fractions of a
pixel where `zoompan` stepped by whole ones.

The animatic waits a quarter less but spends more CPU: its frames now cross the pipe as
RGBA and ffmpeg converts them to YUV on one thread, where the old graph worked on small
plates. Wall time is what a person waits for, so the trade stands.

### Round one

| Case | Wall s | CPU s | Peak MB | Out MB |
| --- | --- | --- | --- | --- |
| proofs | 1.03 → 1.33 | 3.1 → 4.5 | 277 → 97 | 105.4 → 67.9 |
| storyboard | 2.26 → 0.97 | 2.2 → 3.3 | 174 → 223 | 24.2 → 17.4 |
| ebook | 1.44 → 1.54 | 4.2 → 4.7 | 174 → 194 | 8.67 → 8.18 |
| print | 5.24 → 4.92 | 16.6 → 15.5 | 428 → 436 | 58.4 → 58.4 |
| animatic | 18.5 → 19.7 | 29.0 → 31.0 | 677 → 641 | 43.2 → 43.2 |
| video --preview | 69.6 → 46.7 | 269 → 175 | 506 → 336 | 108.0 → 56.8 |
| video (1080p), one run | 388 → 307 | 1514 → 1183 | 1647 → 775 | 276.9 → 174.0 |

Before is `main` at a6d87f9. The video's output includes the 33 MB `soundtrack.wav` written
beside it; the MP4 itself went from 74 to 23 MB at preview size. Every page and every raw RGBA
video frame piped into ffmpeg was the same, pixel for pixel (x264 encoding changed as noted
below).

## What changed, and why

- **x264 is tuned for animation.** Half of a video's CPU went to the encoder. Finished videos
  now use the `faster` preset with `-tune animation` (flat colour and hard edges keep detail
  with fewer bits); previews and rig tests use `veryfast` at CRF 23 with 96 kb/s audio. On the
  books' own frames the finished file came out 29–68% smaller with 40% less encoder CPU, at a
  PSNR 0.1–0.25 dB and an SSIM 0.001–0.004 below `medium`.
- **PNGs drop an alpha channel nobody uses, at the fastest DEFLATE setting.** Opaque pages
  are written as RGB rather than RGBA, about 15% smaller for nothing. Round one also raised
  the DEFLATE level to 2, which made grainy pages a third smaller again but cost about 40 ms
  of CPU a proof page; round two went back to the fastest setting, because waiting less for
  proofs matters more than the bytes they leave on disk.
- **The paper finish runs row by row.** Grain and grade found each pixel's column with a
  division, and the paper mottling hashed four lattice points for every pixel. Hashing once per
  cell makes the crayon and storybook finish 3–4× faster on a print page; a test holds the new
  loops to the old pixel-at-a-time code.
- **JPEGs skip a copy, and ePub ones fit their Huffman tables.** The encoder reads RGBA
  directly. The ePub's pages and covers, which go to every reader (and KDP charges for ePub
  delivery by the megabyte), use fitted tables: about 3% smaller, the same pixels.
- **The animatic is cut in fables, not in an ffmpeg filter graph.** One plate is drawn per
  shot on every core; a still shot is composed once with its caption and rail, and a push or
  pan crops each frame from a wider plate. The frames go to ffmpeg the way the video's do.
  The old graph (a `zoompan` and an `overlay` per shot) ran on one thread.
- **The sound is encoded beside the picture.** A second ffmpeg masters and encodes the
  soundtrack while the frames render, and the two are put together without re-encoding.
  In one ffmpeg, `loudnorm` (which works at 192 kHz) and the AAC encoder shared a thread
  with the frames' colour conversion. The animatic plays its soundtrack as mixed, as it
  always did.
- **The storyboard draws its panels on every core.**
- **The contact sheet takes each page as it is drawn**, so the proofs never hold 31 full pages
  in memory at once.

## Tried and left out

- **A global allocator (mimalloc).** 10–15% faster on the short commands but 1.5–2.4× the peak
  memory, no gain on video, and a C dependency.
- **Building for newer x86 CPUs (`x86-64-v3`).** Identical pixels but only about 5% faster, for
  a binary that no longer runs everywhere; Apple silicon already has its vector unit.
- **Skipping repeated frames.** No two consecutive frames of a book are the same: the camera,
  the idle loops and the grain all move.
- **Progressive JPEGs.** Larger, not smaller, from this encoder.
- **Holding the video grain still.** Only 1–2% off the finished video now that x264 is tuned
  for animation, so the grain still crawls and the look is unchanged.
- **jpeg-encoder's AVX2 path.** Its colour conversion rounds differently, so pixels moved by 1.

## Where the time goes now

- **Video:** rasterising frames with resvg/tiny-skia is about two thirds of the CPU and the
  encoder one third. Fills of large paths, pattern fills (sampled bicubically) and gradients
  dominate the rasteriser.
- **Animatic:** ffmpeg's main thread, which reads the RGBA frames and converts them to
  YUV, is the limit at about 300 frames a second; x264 itself would go faster.
- **ePub fonts:** the full Andika faces are 700 KB of an 8 MB ePub. Subsetting them to the
  book's characters needs a subsetter that keeps the `cmap` table readers use.
- **CI:** the macOS test job (about 3½ minutes, a third of it installing ffmpeg) sets the pace.
