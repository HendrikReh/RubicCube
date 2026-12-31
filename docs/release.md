# Releases

A release is a tag, a signed app in a ZIP and a page on GitHub. Publish one only
when the user asks for it. Version, copyright and the licence note come from
`Cargo.toml`.

## Before the tag

1. Set `version` in `Cargo.toml` and run `cargo metadata --offline > /dev/null`,
   so that `Cargo.lock` follows.
2. Move the entries under Unreleased in `CHANGELOG.md` to `## X.Y.Z · YYYY-MM-DD`.
3. Update the guide, the help and the README. Take new pictures with
   `art/build_screenshots.sh` when a page has changed, and look at each of them.
4. After a new or updated library run `python3 scripts/notices.py write`. It
   collects the licence texts of everything in the app. Where a package leaves
   its text out, it is in `scripts/licenses` with its source.
5. Run `just verify-local`, the script build, `just audit` and the tests with
   Rust 1.95.0. [Contributing](../CONTRIBUTING.md) has the commands.

`scripts/release.py --local` rehearses the package without Apple. The result is
signed for this Mac only.

## The signed app

You need a `Developer ID Application` certificate in the Keychain, the Apple
Team ID in `~/.config/hendrikreh/macos-team-id` and the notarisation profile
`HendrikReh-Notary` in the Keychain. All Mac projects of the author share
these. None of them belongs in the repository.

Commit everything, tag the commit `vX.Y.Z` and run

```bash
scripts/release.py
```

It stops if the checkout has changes, the commit lacks the tag or the changelog
lacks the section. It builds with the Rust version named in `scripts/notices.py`,
and checks that the app has the right version, commit, minimum macOS and licence
texts, none of the development tools and no folder names of this Mac. Then it signs the app with the hardened
runtime, sends it to Apple, waits for the result, attaches the ticket and packs
the ZIP. At the end it unpacks that ZIP and checks it as Gatekeeper would.

`dist/release` then holds `RubicCube-X.Y.Z-macOS-arm64.zip` and `SHA256SUMS`.
Open the unpacked app once before you publish it.

## Publish

1. Push the tag.
2. Create the GitHub release for it, with the ZIP and `SHA256SUMS`.
3. Push `master`. If `pages` has changed, this publishes the website, whose
   download link goes to the latest release.

To check a download:

```bash
shasum -a 256 -c SHA256SUMS
```

## What is supported

The bundle asks for macOS 13 and Apple silicon. Releases are tested on a Mac mini
with an M4 Pro and macOS 27. Other Macs and older systems have not been tried,
so say so in the release notes.
