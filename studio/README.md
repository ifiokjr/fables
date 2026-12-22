# fables studio

A web app for the books in this repository, built with [leptoskit](https://leptoskit.dev/). Pick a world, pick a book, read its script, and press a button to make its proofs, storyboard, preview video, ePub or print PDFs. The studio runs the same fables library as the `fables` command, on your own machine, and writes to the same `out/` folder.

## Run it

You need [Rust](https://rustup.rs), `ffmpeg` and a voice for the preview video (macOS `say` works out of the box), and the leptoskit CLI at the version the studio is built with:

```sh
cargo install leptoskit_cli --version 0.5.1 --locked   # installs `leptoskit` and its short name `lk`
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

## Notes on leptoskit 0.5.1

The studio renders every page on the server and hydrates the same tree in the browser. Each server function in `fables_studio_app/src/api.rs` is described with `#[api]` and `leptoskit_rpc`'s `#[server]`, and `api::ssr` mounts its `POST /rpc/<name>` route beside the pages, so a browser call reads a typed `FnError` and the server hands the work to `fables_studio_backend`. The old `POST /api/<name>` paths answer the same operations for clients built before the move to `/rpc`: those clients used leptos_macro 0.9.0-rc1's default `PostUrl` input, so the aliases read URL-encoded form bodies (`folder=...`, `world=...&story=...`, `request[world]=...&request[make]=Proofs`) and not JSON.

`src/main.rs` calls `leptoskit_rpc::spec::export_if_requested()` before it reads configuration or binds a port, so `leptoskit rpc spec` and `leptoskit rpc generate` see the five routes the build serves: `GET /api/health` and `POST /rpc/worlds`, `/rpc/world`, `/rpc/story`, `/rpc/make`. To write the spec without the CLI:

```sh
LEPTOSKIT_RPC_SPEC_OUT=/tmp/fables-studio-spec.json ./target/debug/fables_studio
```
