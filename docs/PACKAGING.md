# Packaging for Orchard

[`packaging/orchard`](../packaging/orchard) has the layout of a package in
[OrchardLinux/packages](https://github.com/OrchardLinux/packages): copy it to `packages/tinyasr-dictate/` there.

    source.json                     the pinned source, following this repository's releases
    arch/PKGBUILD                   the recipe
    arch/tinyasr-dictate.install    says how to choose it as the dictation engine
    tests/installed                 the installed package in a fresh container

## What the package does

| Path | What |
|---|---|
| `/usr/bin/tinyasr-dictate` | the program |
| `/usr/bin/omarchy-dictation-tinyasr` | the adapter that `omarchy-dictation` looks for |
| `/usr/share/tinyasr-dictate/models/` | the models, unpacked: 46 MB |
| `/usr/share/applications/tinyasr-dictate.desktop` | the icon |
| `/usr/share/doc/tinyasr-dictate/config.toml` | the settings with their defaults |

Installing it changes nothing: no service, no file in a home directory, no engine chosen. Its user runs
`omarchy-dictation-use tinyasr`. If the package is removed while it is chosen, `omarchy-dictation` says that the engine
is not installed.

- **Both architectures.** `aarch64` and `armv7h`. The 32-bit build needs `+neon`: tinyasr's kernels are written in it,
  and Rust's `armv7` target leaves it out. Rust warns that this flag may stop working one day.
- **Offline after `prepare`.** Crates are fetched with `--locked` and built with `--frozen`. The models are sources of
  their own, pinned to tinyasr's commit and by checksum.
- **Tests.** `check()` runs the unit tests. The control tests recognize speech many times, too slow under emulation;
  [this repository's CI](../.github/workflows/test.yml) runs them on x86-64 and arm64.

## A release

1. Set the version in `Cargo.toml` and `CHANGELOG.md`, run the tests, commit.
2. Tag `vX.Y.Z` and make a GitHub release: `tools/pkgrepo bump` follows releases only.
3. Put the tag's commit and the checksum of its archive (`.../archive/COMMIT.tar.gz`) into `source.json` and `PKGBUILD`
   here. In OrchardLinux/packages `bump` does it.

If `vendor/tinyasr` moves to another commit, `_models` and the models' checksums in the recipe move with it, by hand.

The recipe is still that of 0.1.0. The next version also needs `curl` and `gzip` in `depends`, for
`tinyasr-dictate languages add`.

## The first pull request

Besides the directory, OrchardLinux/packages wants:

- `README.md`, the table of packages: `tinyasr-dictate`, yes for both architectures, one line of what it is.
- `CHANGELOG.md`, under *Unreleased*: `### tinyasr-dictate 0.1.0-1 (new)` and what a user would notice.
- `NOTICE`: this program and tinyasr with its models, GPL-3.0-or-later, with their addresses.

An entry in Omarchy's menu (*Setup > Defaults > Dictation*) would be a change to
[omarchy-a](https://github.com/OrchardLinux/omarchy-a), in a pull request of its own.
