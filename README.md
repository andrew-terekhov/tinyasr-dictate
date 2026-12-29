# tinyasr-dictate

Offline dictation for Linux phones: press, talk, and each sentence is typed into the focused field as soon as you
pause. Nothing leaves the device, nothing runs while you don't dictate, and no audio is written to disk. English,
Russian and Ukrainian, with punctuation, recognized by [tinyasr](https://github.com/dkaraush/tinyasr).

On an iPhone XR a minute of speech takes about 3 s of processor time and under 120 MB of memory
([measurements](docs/MEASUREMENTS.md)).

    tinyasr-dictate toggle       starts recording; again: stops and types what is left
    tinyasr-dictate start|stop   the same, one at a time
    tinyasr-dictate cancel       drops the recording and what is not typed yet
    tinyasr-dictate status       idle, recording, recognizing or typing
    tinyasr-dictate type-test    types a sample into the focused field after 3 seconds
    tinyasr-dictate file recording.wav [--lang ru] [--live] [--stats]

Bind `toggle` to a key, a button or an icon.

## On Orchard

`omarchy-dictation-use tinyasr` makes it the dictation engine of Omarchy: then `omarchy-dictation toggle` runs it. The
icon *Dictation* works without that.

It goes well with [pkeys](https://github.com/andrew-terekhov/pkeys), an on-screen keyboard for phones: its microphone
key starts and stops dictation, and shows when it listens and when it is still writing. Any other program can
[ask the same](docs/ARCHITECTURE.md#the-socket).

Two ways to install it:

- **As a package.** The recipe for [OrchardLinux/packages](https://github.com/OrchardLinux/packages) is in
  [`packaging/orchard`](packaging/orchard) ([how it is made](docs/PACKAGING.md)). It is not published there yet.
- **In the home directory, without root.** Unpack `tinyasr-dictate-aarch64.tar.gz` from the
  [latest release](https://github.com/andrew-terekhov/tinyasr-dictate/releases/latest) on the phone (or make it with
  `./build.sh arm64 && ./pack.sh`) and run `install.sh`; if the models are missing it says how to download them (40 MB).
  `uninstall.sh` removes everything but the models and settings you changed.

## Good to know

- A sentence is typed when a pause follows it. Without pauses, text comes in pieces of at most 20 seconds.
- Text goes to whatever is focused at that moment, so stay in the field while you talk. Nothing is typed while the
  screen is locked.
- The language is chosen from the first 3 to 5 seconds of speech and stays for that recording.
- `cancel` cannot take back what is typed already.
- A line break is typed as a space, so nothing is sent by accident.
- If typing fails, the rest of the text is kept in `$XDG_RUNTIME_DIR/tinyasr-dictate/last.txt`, readable only by you,
  and a notification says so. Notifications never contain the text.
- There are no other notifications. Where nothing shows that it listens, set `notifications = "all"`.

## Settings

`~/.config/tinyasr-dictate/config.toml`, read at each start. All lines are optional; these are the defaults:

    languages = ["en", "ru"]     # to choose from; the model also knows "uk"
    max_seconds = 300            # then the recording stops by itself
    live = true                  # false: all the text at the end, not sentence by sentence
    paragraphs = false           # true: with paragraphs, always at the end; a line break is Enter
    notifications = "errors"     # or "all", or "none"
    model = "en-ru-uk.tzf"
    models = "..."               # default: ~/.local/share/tinyasr/models, then /usr/share/tinyasr-dictate/models
    type_command = "/usr/libexec/omarchy-wtype"

tinyasr has [models for more languages](https://github.com/dkaraush/tinyasr/tree/main/models). Unpack one into the
folder, then name it in `model` and its languages in `languages`. Only the default model has been tried here.

## What it needs

`pw-record` (PipeWire), `notify-send`, and a program that types its argument through the Wayland virtual keyboard.
That is `omarchy-wtype` on Omarchy; elsewhere set `type_command` to [wtype](https://github.com/atx/wtype). It is called
as `wtype -- TEXT`.

## Building

`./build.sh arm64` or `armv7` builds in Docker, into `out/`. Name an image with Rust, zig and `cargo-zigbuild` in
`TINYASR_CROSS`. On the device itself `cargo build --release` does as well (32-bit: with
`RUSTFLAGS='-C target-feature=+neon'`).

`./build.sh models && ./build.sh test` downloads the models and runs the tests; they need no microphone and no screen.

## More

- [How it works](docs/ARCHITECTURE.md), with the socket other programs can ask
- [Measurements](docs/MEASUREMENTS.md)
- [Packaging](docs/PACKAGING.md)

## License

GPL-3.0-or-later. `vendor/tinyasr` is tinyasr's source, unchanged, under the same license with an
[additional permission](vendor/tinyasr/LICENSE-EXCEPTION.md); its models are part of tinyasr.
`tests/samples/en.wav` is from John F. Kennedy's inaugural address of 1961, in the public domain.
