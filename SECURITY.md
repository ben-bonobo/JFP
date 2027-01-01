# Security

## Report a problem

Please report it privately: **[Report a vulnerability](https://github.com/ben-bonobo/JFP/security/advisories/new)**. Don't open a public issue.

Include the file or steps that trigger it, and your JFP and Windows versions. You will get an answer within 7 days, and credit in the release notes if you want it. JFP is run by volunteers; there is no bounty.

Only the latest release gets fixes. JFP updates itself.

## What JFP defends against

| Threat | Defence | Where |
|---|---|---|
| A crafted media file runs a script, starts a program or opens other files | mpv's scripts, yt-dlp hook, external references and unsafe playlists are off | [`src/app.rs`](src/app.rs), [`src/thumbs.rs`](src/thumbs.rs) |
| A crafted file attacks a decoder | Current mpv and FFmpeg, updated with each release. See *Limits* | [`scripts/engine.lock`](scripts/engine.lock) |
| A file name or tag injects styling into the interface | Every string is escaped; a test covers it | [`src/draw.rs`](src/draw.rs) |
| A link uses a dangerous protocol (`file:`, `av:`, `memory:`) | Only http(s), rtsp(s), rtmp(s) and srt are accepted; a test covers it | [`src/media.rs`](src/media.rs) |
| A fake update | Signed with JFP's own release key, which is kept apart from GitHub's release files; the signature names the version, so an old file can't pass as new. HTTPS only, this repository's release path only, SHA-256 checked before the swap, the old version is kept if anything fails | [`src/update.rs`](src/update.rs) |
| A downloaded subtitle hides something | Text formats only, 5 MB at most, no archives are unpacked, stored under JFP's own name, and the answer must come from OpenSubtitles over HTTPS | [`src/online.rs`](src/online.rs) |
| A service sends something hostile | HTTPS only, answers are read as data, photos are JPEG up to 2 MB from one server, and only six known sites can be opened in your browser | [`src/info.rs`](src/info.rs), [`src/app/about.rs`](src/app/about.rs) |
| A changed engine | Pinned by SHA-256 at build time, checked again each time it is loaded | [`build.rs`](build.rs), [`src/engine.rs`](src/engine.rs) |
| A DLL planted in the Downloads folder | System libraries load from System32 only | [`src/main.rs`](src/main.rs) |
| Another program talks to JFP | The local channel belongs to your user and can do one thing: open media | [`src/platform.rs`](src/platform.rs) |
| A tampered build or dependency | Actions pinned to commits, minimal permissions, `cargo-deny`, CodeQL, signed build records | [`.github/workflows`](.github/workflows) |
| A change that skips the checks | `main` takes only commits with green CI, can't be force-pushed or deleted | [`.github/rulesets/main.json`](.github/rulesets/main.json) |

## Limits, said plainly

- **Decoders run inside the player.** They are large C programs that read untrusted data, and JFP does not isolate them in a sandbox yet. Thumbnails use the same decoders on files you only look at. If you handle hostile files for a living, use a virtual machine.
- **Releases are not code-signed yet**, so Windows warns about them. The signed build record proves where a file came from, but Windows does not look at it.
- **The release key lives in the repository's Actions secrets.** A release can't be signed without it, and nobody can read it back out, but someone who takes over the repository and its workflows could still use it. Releases made before signing began carry no signature; the copies of JFP they contain still update to signed ones.
- **The OpenSubtitles key in a release is not a secret.** It names the app, not a person, and everyone can read it in the exe. Your own account is never involved.
- A program already running as you can change JFP's files. No app without admin rights can prevent that.

## The release key

Every release carries `JFP.exe.sig`: an Ed25519 signature of the line `JFP.exe <version> <sha256>`. The player checks it with the public key built into it, the same one as [`scripts/update-key.pub.pem`](scripts/update-key.pub.pem), before it downloads anything. CI checks it too before publishing.

- The private key is the Actions secret `JFP_UPDATE_KEY`, in PEM form. It never exists anywhere else: [`scripts/owner-setup.ps1`](scripts/owner-setup.ps1) makes it, saves it as the secret and deletes its own copy. On `main`, CI's *signing-key* job signs a test line with it each time, so a mismatch shows long before a release. Without it, or when it doesn't match the public key, a release fails at *Sign the update* and nothing is published.
- The public key is built into the player from `scripts/update-key.pub.pem`; there is no second copy in the code. The player accepts a signature by any key in that file.
- To replace the key: add the new public key to that file **below** the old one and release once, still signed with the old key. Every copy now trusts both. Then change the secret to the new key, and in the next release remove the old key from the file.

Check a signature by hand:

```
printf 'JFP.exe <version> %s\n' "$(sha256sum JFP.exe | cut -d' ' -f1)" > signed.txt
xxd -r -p JFP.exe.sig > sig.bin
openssl pkeyutl -verify -pubin -inkey scripts/update-key.pub.pem -rawin -in signed.txt -sigfile sig.bin
```

## Check a download

```
gh attestation verify JFP-Setup.exe --repo ben-bonobo/JFP
```

This proves the file was built by this repository's public workflow from a known commit. Without the GitHub CLI, compare `Get-FileHash JFP-Setup.exe` with `SHA256SUMS.txt` in the release.
