# How it works

One program of about 1300 lines, and other programs for the microphone, the keyboard and notifications. There is no
service: `start` leaves a background process that ends once the text is typed.

    pw-record ──PCM──> recorder thread ──blocks──> recognizer thread ──sentences──> main thread ──> wtype
                                                                                       ^    └────> notify-send
    start / stop / toggle / cancel / status ──socket──> control thread ──events───────┘

| File | What |
|---|---|
| `src/main.rs` | The commands |
| `src/control.rs` | One recording at a time: lock, socket, background process, order of events |
| `src/recognize.rs` | Language, sentences, cores and threads |
| `src/models.rs`, `src/models.txt` | Which model has which language; downloading ([the command](LANGUAGES.md)) |
| `src/outside.rs` | `pw-record`, `notify-send`, `wtype`, the lock screen |
| `src/config.rs`, `src/text.rs`, `src/wav.rs` | Settings; words to text that is safe to type; WAV files |
| `vendor/tinyasr` | The recognizer ([why it is here](../vendor/README.md)) |

## One recording at a time

`start` takes a file lock (`flock`), binds the socket, forks and returns. The background process inherits the lock and
holds it as long as it lives, so:

- two `start` at once make one recording: the second finds the lock taken and asks the first how it is;
- a crash frees the lock, and the next `start` replaces the socket left behind;
- a `stop` right after `start` is heard, because the socket is there before `start` returns.

`omarchy-dictation` holds a lock of its own until the engine's adapter returns. So the background process starts a new
session and closes every descriptor it inherited but its own two. `pw-record` is told by the kernel when its parent
dies (`PR_SET_PDEATHSIG`): a crash never leaves the microphone on.

Files are in `$XDG_RUNTIME_DIR/tinyasr-dictate/` (mode 0700): `lock`, `socket` and, after a failure, `last.txt`
(mode 0600).

## The socket

A program that wants to show the state connects to `$XDG_RUNTIME_DIR/tinyasr-dictate/socket`, writes a line and reads
the answer up to the end:

| Line | Answer |
|---|---|
| `status` | `recording`, `recognizing` or `typing` |
| `stop`, `toggle` | the new state |
| `cancel` | `cancelled`, or `typing` when it is too late |

No socket, a refused connection or an empty answer mean idle.

## From sound to sentences

The recording starts at once; the models load meanwhile (0.25 s on an iPhone XR) and the audio waits in a queue, so
the first words are not lost. After `stop` it records 250 ms more, because the last word is often still being said.

1. **Language.** tinyasr recognizes in one language at a time and does not guess it. tinylid is asked once there are
   3 s of speech, or 5 s since it began. Then its 30 MB are freed. With one language in the settings this is skipped.
   The model of the first language is loaded from the start; if another one is needed, it takes its place now.
2. **Sentences.** tinyasr's full-context pass (`Transcription`, beam 4) is fed in blocks of a quarter of a second. Its
   end-of-turn model judges each pause; a finished sentence comes out after about 1.2 s of silence. Its streaming mode
   would show words sooner, but they change afterwards, and what is typed into another program's field cannot be
   taken back.
3. **Typing.** Each sentence is typed whole. From the first one that cannot be typed on, all go to `last.txt`: the
   field never has a gap in the middle.

With `live = false`, or with paragraphs, the whole recording is recognized after `stop`: the paragraph model reads
several sentences ahead.

The recognizer thread is pinned to the cores with the largest `cpu_capacity` and uses two threads (one if there is one
such core): a step waits for its slowest part, so small cores would slow the big ones down.

## Safety of what is typed

- Line breaks and other control characters become spaces (`text::clean`), unless paragraphs are on.
- The text is one argument after `--`, without a shell, so a text like `-M ctrl` is a text.
- Before each sentence Omarchy's shell is asked whether the screen is locked. Text would land in the password field.
  If the shell does not answer, it is taken as unlocked, since the shell is what draws the lock screen.
- Notifications carry errors, and states if asked for, never the text. There is no log.

## Things learned

- The desktop session of the phone has no `LANG`. Without a UTF-8 locale `notify-send` rejects anything but ASCII
  (`Invalid byte sequence in conversion input`), so both it and `wtype` get `LC_ALL=C.UTF-8`.
- The A12 has neither `dotprod` nor `i8mm`. tinyasr chooses its kernels while running; `target-cpu=native` from
  another machine would crash.
- On CPUs with `i8mm` tinyasr relies on an offset wrapping around for a moment. Release builds are right; debug builds
  have its overflow checks off (`Cargo.toml`).
- iPhones since the A9 run Orchard with 16 KB pages, so the arm64 build aligns its segments to 64 KB.
