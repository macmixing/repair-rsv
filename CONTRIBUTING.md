
# Repair RSV Contribution Guide

The guidelines below document the process for contributing to Repair RSV. Please read the whole thing.

## Goals

Repair RSV exists so nobody has to pay to get their footage back from an interrupted Sony recording. It's a community project and I want it to stay that way. Contributions aren't limited to code. I truly appreciate any help in the form of:

- Reporting which cameras and recording modes work (or don't).
- Testing on macOS and Windows.
- Translations and localization.
- Improving docs.
- Reviewing pull requests.
- Fixing typos.
- Anything that helps more people recover their footage.

## Issues

- Please check existing issues (even closed ones) before opening a new issue.
- For bug reports, please include as much information as possible:
  - Camera model and recording mode (format such as XAVC S or XAVC HS, resolution, frame rate, and audio setup such as stereo or 4 channels).
  - Whether the donor clip came from the same camera and recording mode.
  - Your operating system and version, and the Repair RSV version.
  - What happened vs. what you expected (for example: video plays but audio is noise, or the repair stops early).
  - The engine output from the command line, especially the `measured audio chunk` and `Duration of` lines. Run the engine that ships with the app:
    - macOS: `"/Applications/Repair RSV.app/Contents/Resources/bin/untrunc-rsv" -rsv donor.mp4 broken.RSV`
    - Windows (portable zip): `bin\untrunc-rsv.exe -rsv donor.mp4 broken.RSV` from the unzipped folder
- **Please don't upload private or client footage to public issues.** Logs and descriptions are usually enough. If a sample is needed, we'll figure out a way to share it privately.

## Pull Requests

### Getting Started

- Please don't open a pull request if you don't plan to see it through.
- Adhere to the existing code style.
- One logical change per PR.
- Avoid unrelated refactors. If you must refactor, do it in a separate PR.
- Keep all docs up-to-date with your changes.
- AI assisted coding is MORE than fine, but keep the codebase clean.
- Do the pull request from a new branch. Never the default branch (`main`).

### Engine Changes

If you change the recovery engine in `source/untrunc-rsv`, build it and run the RSV recovery fixtures on macOS (needs [Homebrew](https://brew.sh)):

```zsh
brew install ffmpeg pkgconf
./scripts/build-from-source.sh
./tests/rsv/run.sh bin/untrunc-rsv
```

Windows engine builds are cross-compiled on Linux with mingw-w64 using `scripts/build-windows-engine.sh`. See the [README](README.md#development) for app setup. The format notes in [RSV_FILE_FORMAT.md](source/untrunc-rsv/RSV_FILE_FORMAT.md) explain how RSV files are laid out.

### Submission

- Make sure CI is green.
- Give the pull request a clear title and description. It's your time to let everyone know why this change matters.
- Make sure the "Allow edits from maintainers" checkbox is checked. This helps pull requests move along quicker and get merged sooner.
- Reference any issues your pull request fixes (e.g. `Fixes #123`).

### Review

- Please push new commits when making changes to the pull request. Commits are squashed when merging.
- Review your diff after each commit to catch any mistakes early.
- Be patient with reviews. I'm one person at the moment, but would love help. So if that's you, reach out!

## License

By contributing, you agree that your contributions are licensed under the project's [GPL-3.0-or-later](LICENSE) license.

Thank you for your contribution! Let's help more people get their footage back. ❤️
