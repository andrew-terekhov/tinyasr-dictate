# Measurements

On an iPhone XR (Apple A12, 2 big and 4 small cores, 2.6 GB of memory) with Orchard, 2026-12-29. Recordings came from
files, not from the microphone. Two threads on the big cores, beam 4, languages `en` and `ru` detected.

## Whole recordings

`tinyasr-dictate file FILE --stats`. Recognition includes finding the language. Memory is the peak (`VmHWM`).

| Recording | Load | Recognition | Memory |
|---|---|---|---|
| English, 11 s | 0.24 s | 0.72 s | 84 MB |
| Russian, 25 s | 0.24 s | 1.58 s and 1.71 s, two runs | 94 MB |
| Russian, 60 s | 0.23 s | 3.33 s | 118 MB |

That is 15 to 18 times faster than real time.

## Sentence by sentence

The same 60 s with `--live`, fed as fast as it is taken: 2.86 s of work, 88 MB at most. It uses less memory because the
language model is freed early and the audio is not kept.

The whole program at the pace of real speech: 25 s of Russian and then silence, typed into a terminal in a labwc
without a screen.

| | |
|---|---|
| First sentence in the field | 6.5 s after the start |
| From enough audio heard to text appearing | 0.3 to 0.4 s |
| Processor time for 29 s of recording | 3.4 s, about 12% of one core |
| Memory while recording | 76 MB |

The pause itself comes on top: about 1.2 s of silence before a sentence comes out (from its source, not measured).

The text of these 25 s was the same as with the whole recording at once. In the 60 s recording two places differed:
one short word ("Нет") was missing and some punctuation was different.

## Typing

940 characters took 4.5 s with `omarchy-wtype`, about 5 ms each. All arrived in order, Cyrillic, `№`, dashes and quotes
included.

## Quiet speech

On a PC, 8 s of Russian made 30, 40 and 50 dB quieter were still recognized. Only the last words, where the recording
is cut off, changed. This says nothing about noise: lowering the volume lowers the noise too.

## Size

| | |
|---|---|
| Program, arm64 | 1.5 MB |
| Models, compressed | 40 MB |
| Models, unpacked | 46 MB |

## Not measured

- **Accuracy.** There was no test set, only a few recordings read through. Rare words come out wrong ("бульцмана" for
  "Больцмана"). tinyasr publishes its own [word error rates](https://github.com/dkaraush/tinyasr#readme).
- **The microphone.** All of the above was fed from files. Dictating through the microphone works on this phone, but
  nothing was timed.
- **Battery.**
- **32-bit devices.** The armv7 build recognizes English and Russian correctly under `qemu-arm`; its speed on a real
  A5 or A6 is unknown.

## Repeating it

    tinyasr-dictate file recording.wav --stats
    tinyasr-dictate file recording.wav --live --stats

The second prints, for each sentence, how much audio had been heard and how much work done by then.

## A language in another model

Languages `en`, `ru`, `de` and `es`, in three models; the English and Russian one is loaded first. German and Spanish
change it for another. Files, sentence by sentence, on the iPhone XR.

| Speech | Load | Recognition, with the change | Memory |
|---|---|---|---|
| English, 11 s, no change | 0.23 s | 0.67 s | 74 MB |
| German, 60 s | 0.24 s | 4.86 s | 107 MB |
| Spanish, 60 s | 0.25 s | 4.74 s | 113 MB |
