# For coding agents

Read [STATE.md](STATE.md) first, then [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). Design rules: [docs/DESIGN.md](docs/DESIGN.md). Scope: [ROADMAP.md](ROADMAP.md).

- Branch, pull request, green CI, merge. A merge to `main` with a new version in `Cargo.toml` publishes a release to real users.
- Check interface changes by looking: `JFP --script "...; shot x.png; quit"` at 1920×1080 and 640×480.
- mpv facts come from the docs of the version in `scripts/engine.lock`, not from memory. Linux distributions ship older ones that behave differently (right-to-left subtitles, drop, window dragging).
- Never turn on mpv scripts, yt-dlp, external references or default key bindings.
- No personal data, no copyrighted media, no secrets in the repository.
- Update `STATE.md` and `CHANGELOG.md` in the same change.
