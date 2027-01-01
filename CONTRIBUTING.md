# Contributing

Bug reports, fixes, translations and hardware tests are all welcome. For anything larger than a fix, [open an issue](https://github.com/ben-bonobo/JFP/issues/new/choose) first so nobody builds something that won't be merged.

## The one rule

JFP is simple on purpose. A feature goes in when it makes "open it, it plays" more true, works with arrows + OK + Back, and needs no explanation. Look at the [not planned](ROADMAP.md#not-planned) list before you start.

## Set up

**Windows**: [Rust](https://rustup.rs), Visual Studio Build Tools (C++), then:

```powershell
./scripts/fetch-engine.ps1
cargo run -- "C:\path\to\a film.mkv"
```

**Linux**: install `libmpv2` (or `mpv-libs`), then `cargo run`. Set `JFP_LIBMPV` to use another copy. 0.42 is what ships on Windows; older versions miss a few features.

## Before you open a pull request

```
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```

On Windows, also play something for real:

```powershell
cargo build --release
./tests/smoke.ps1 -Exe target/release/JFP.exe    # the path cargo prints, if it differs
```

CI runs all of it, plus the installer, on every pull request. `main` only takes pull requests whose `check`, `dependencies` and `windows` jobs are green (the "Protect main" ruleset, recorded in [`.github/rulesets/main.json`](.github/rulesets/main.json)), because a merge with a new version reaches every user.

### Driving the window from a script

`JFP --script "..." [file]` runs steps in the real window. That is how the smoke test works, and the fastest way to show a bug:

```
JFP --script "expect time-pos > 1; key DOWN; wait 0.5; shot controls.png; quit" film.mkv
```

Steps: `wait <s>` · `key <name>` · `mouse <x> <y>` (0 to 1) · `click` · `open <path>` · `expect <mpv property> <==|>|<|has> <value>` · `shot <file.png>` · `show <mpv property>` · `do <mpv command>` · `subtitle-settings` · `quit`. A failed `expect` exits with 1 after 20 seconds.

## Code

- Small and plain. One file per job, comments say *why*. [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) is the map.
- Logic that can be tested without a window lives in its own module and has tests (`subs`, `media`, `browse`, `queue`, `store`, `update`).
- `unsafe` only in `mpv.rs`, `platform.rs` and for Windows calls, with a `SAFETY` note.
- New dependencies need a reason in the pull request.
- Interface: [docs/DESIGN.md](docs/DESIGN.md). Include a screenshot at 1920×1080 and a small window.
- Text on screen: short, sentence case, no jargon. It is read from three metres.
- Test media must be your own or freely licensed.

## Translations

Each language is one file in [`assets/lang`](assets/lang), with one `English = Translation` per line. Corrections by native speakers are the most useful thing you can send: edit the line on GitHub and open a pull request.

- Keep `{}` where a name or a number goes, and keep names such as JFP and OpenSubtitles.
- Short beats literal: it is read from three metres. Talk to one person, politely or plainly as films do in your language.
- A new language: copy a file, translate the right side, add one line to `ALL` in [`src/lang.rs`](src/lang.rs). `cargo test` tells you what is missing.
- New text in the code goes through `tr("…")` or `trf("… {}", &[…])`, and into every file.

## Release (maintainers)

1. Change `version` in `Cargo.toml`, run `cargo check`, add a `## x.y.z` section to `CHANGELOG.md`.
2. Merge to `main`. CI tests, builds, signs the build record and the update (secret `JFP_UPDATE_KEY`), and publishes the release. Installed copies offer it within a day.
3. Optional: `./scripts/bump-packages.sh x.y.z` points the Scoop and winget manifests at it. Copies installed that way update themselves anyway, so this only matters for new installs.

By contributing you agree that your work is released under GPL-3.0-or-later. Please follow the [code of conduct](CODE_OF_CONDUCT.md).
