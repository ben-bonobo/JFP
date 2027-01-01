# State

**Version:** 0.3.0. **Engine:** mpv 0.42.0. **Platform:** Windows 10 (1809) and 11, x64.

**Works:** see [CHANGELOG.md](CHANGELOG.md). **Tested:** see [docs/TESTING.md](docs/TESTING.md).

**Updates:** signed with Ed25519 from the next release on. Until the owner runs `scripts/owner-setup.ps1` once and merges the pull request it opens, the release job stops at *Sign the update* and publishes nothing. Installs: installer, portable, Scoop (this repository is the bucket); winget manifests in `packaging/winget` wait for their first submission.

**Known gaps**
- Not code-signed: SmartScreen warns on first start
- Releases have no OpenSubtitles key until the repository secret `OPENSUBTITLES_KEY` is set; people can use their own
- All The Tropes may refuse some networks, and has little on recent titles
- Film casts have no photos
- Interface is English only and not readable by screen readers
- Never run on real HDR, gamepad or two-display hardware by CI

**Next:** 0.4 in [ROADMAP.md](ROADMAP.md), starting with code signing.
