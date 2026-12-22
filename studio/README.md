# fables studio

A web app for the books in this repository, built with [leptoskit](https://leptoskit.dev/). Pick a world, pick a book, read its script, and press a button to make its proofs, storyboard, preview video, ePub or print PDFs. The studio runs the same fables library as the `fables` command, on your own machine, and writes to the same `out/` folder.

## Run it

You need [Rust](https://rustup.rs), `ffmpeg` and a voice for the preview video (macOS `say` works out of the box), and the leptoskit CLI at the version the studio is built with:

```sh
cargo install leptoskit_cli --version 0.4.0 --locked   # installs `leptoskit` and its short name `lk`
```

Then, from this folder:

```sh
lk dev
```

`lk dev` builds the server and the browser bundle, serves the studio at <http://127.0.0.1:3000>, and rebuilds when you save. The first build compiles everything and takes a few minutes; later ones are quick.

To build once and serve the result instead:

```sh
lk build
./target/debug/fables_studio
```

The studio works on the repository it sits in. Set `FABLES_ROOT` to point it at another checkout.

Voice keys for ElevenLabs, OpenAI, Cartesia and Hume are read from the environment, as the `fables` command reads them. `lk dev` resolves the names in `monosecret.toml` through [Monosecret](https://leptoskit.dev/docs/guide/secrets.html) when it is installed, and falls back to your shell's environment when it isn't.

## How it fits together

| Folder                  | What it holds                                                                                                                                                                                 |
| ----------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `fables_studio_app`     | The screens, written with leptoskit's shared components, and the server functions they call (`src/api.rs`). Screens are files under `src/routes/`; `src/routes.rs` is generated from them. |
| `fables_studio_backend` | The server side: calls into the `fables` library and serves what it makes under `/out/`. Never part of the browser bundle.                                                                   |
| `fables_studio_shared`  | The types that cross the wire between the two.                                                                                                                                               |
| `src/main.rs`           | The web server: renders each page, then the browser hydrates it.                                                                                                                              |

It is web-only. Rendering needs the worlds, fonts and `ffmpeg` on the machine doing the work, so the server and the screen live together.

## Checks

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
lk lint --deny-warnings
```

## Notes on leptoskit 0.4.0

Two workarounds keep this app on leptoskit 0.4.0 until a release fixes them:

- `Cargo.lock` holds the leptos family at `0.9.0-rc1`, the release leptoskit 0.4.0 was built with. A fresh `lk new` app resolves `0.9.0-rc2`, which made `LeptosOptions::site_pkg_dir` an `Option` and stops the generated `src/main.rs` from compiling.
- `src/main.rs` rewrites each `:param` route path as `{param}` before handing it to axum, which refuses the `:param` form that `leptoskit_router` 0.4.0 writes for a `[param]` route. The book routes also sit under `/worlds/`, because axum can't hold a `[param]` route beside the `+not-found` catch-all at the same level.
