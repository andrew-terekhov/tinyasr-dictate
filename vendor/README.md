# Vendored source

`tinyasr/` is the library part (`src`, `include`, `Cargo.toml` and the licenses, unchanged) of
[dkaraush/tinyasr](https://github.com/dkaraush/tinyasr) at commit `8bdecc4d2bdd3eb53f3c7961372f8b102ea86dd0`,
GPL-3.0-or-later with the additional permission in `tinyasr/LICENSE-EXCEPTION.md`.

It is here because that repository's history holds the models of every version, about 3 GB, and Cargo would fetch all
of it for each build. The version on crates.io is older than the models used here.

To move to another commit, copy the same files from it, put the commit in this file and in the model URLs
(`src/models.rs`, `build.sh`, `dist/install.sh`, `packaging/orchard/arch/PKGBUILD`, `docs/LANGUAGES.md`), make
`src/models.txt` anew from the models, then run the tests.
