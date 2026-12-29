# Changelog

## 0.1.0 - 2026-12-29

First version.

- Records with PipeWire, recognizes on the device and types into the focused field, sentence by sentence while you
  talk.
- Chooses between English and Russian by itself; Ukrainian can be added in the settings.
- Notifies only when something fails; `notifications = "all"` also tells the state.
- An engine for `omarchy-dictation`, an icon, and a socket that tells other programs the state, as the
  microphone key of [pkeys](https://github.com/andrew-terekhov/pkeys) shows it.
