# Languages

English and Russian are on from the start. tinyasr has models for 73 languages, and one command adds them:

    tinyasr-dictate languages add de

It downloads the model, checks it, and writes the language into the settings. The next recording knows it. If the
download fails, the settings stay as they were.

| Command | What it does |
|---|---|
| `languages` | shows the languages in use, their models, and whether these are installed |
| `languages all` | the same, then every other language there is |
| `languages add de es` | adds German and Spanish |
| `languages remove ru` | takes Russian out; its model stays on the disk |
| `languages set en de` | exactly these two |

The network is used only for a model that is missing: 30 to 40 MB each, a little more unpacked.

## How many to have

With one language nothing is detected, and text comes a little sooner. With several, the language is chosen from the
first 3 to 5 seconds of each recording and stays for that recording. Choose only those you speak: close languages, such
as Russian and Ukrainian or Czech and Slovak, are easier to confuse.

One model holds one to eight languages. The program finds the fewest models that cover yours. When the language you
speak is in another model than your first one, that model is loaded once the language is known, 0.1 s on a PC and
about 0.25 s on an iPhone XR; only one is in memory at a time. So put the language you use most first:
`languages set de en`.

## By hand

The command changes one line in `~/.config/tinyasr-dictate/config.toml`, which you can also write yourself:

    languages = ["en", "ru", "de"]

Models are looked for in `~/.local/share/tinyasr/models`, then in `/usr/share/tinyasr-dictate/models`. `models` names
another folder instead of both. A `.gz` you downloaded into the folder from
[tinyasr](https://github.com/dkaraush/tinyasr/tree/8bdecc4d2bdd3eb53f3c7961372f8b102ea86dd0/models) is unpacked by
`languages add` and not downloaded again.

`model = "en-fa.tzf"` prefers that model where another would do as well. With a file that is not one of tinyasr's,
that file serves all the languages. To free the space of a model you no longer use, delete its file.

## For other programs

A keyboard or a settings window can run the command. Standard output has a line for each language, in columns
separated by spaces:

    * en                en-ru-uk.tzf                installed
    * de                fr-de.tzf                   33 MB to download
      es                en-es-it-pt.tzf             33 MB to download

`*` marks a language in use; the lines without it, after them, come only with `all`. The order of the first is that of
the settings. Then the code, the model's file, and `installed` or the size of the download. A language may be in several
lines of `all`, once for each model that has it. The code of any line can be given to `add`, `remove` and `set`.

Progress and errors go to standard error, and the exit status is 0 only when it is all done. After `add`, `remove` and
`set` the languages now in use are printed. A download takes a while, so don't wait for it in the thread that draws.

## All languages

A plain code is enough. Variants, where there are some, can be asked for by their own codes.

| Language | Code | Variants | Models |
|---|---|---|---|
| Afrikaans | `af` |  | `nl-sv-no-da-is-af` |
| Albanian | `sq` |  | `ro-sq` |
| Amharic | `am` |  | `am` |
| Arabic | `ar` | `ar-EG`, `ar-Levantine`, `ar-Gulf`, `ar-IQ`, `ar-MA`, `ar-DZ`, `ar-TN`, `ar-LY`, `ar-SD`, `ar-YE`, `ar-MR` | `ar` |
| Armenian | `hy` |  | `ka-hy` |
| Assamese | `as` |  | `gu-bn-pa-si-or-as` |
| Azerbaijani | `az` |  | `tr-az` |
| Bashkir | `ba` |  | `tt-ba` |
| Belarusian | `be` |  | `be` |
| Bengali | `bn` |  | `bn`, `gu-bn-pa-si-or-as` |
| Bosnian | `bs` |  | `bg-sr-hr-bs-sl-mk` |
| Bulgarian | `bg` |  | `bg-sr-hr-bs-sl-mk` |
| Burmese | `my` |  | `my` |
| Cantonese | `yue` |  | `yue` |
| Chinese | `zh` | `zh-Hans`, `zh-Hant` | `zh` |
| Croatian | `hr` |  | `bg-sr-hr-bs-sl-mk` |
| Czech | `cs` |  | `pl-cs-sk` |
| Danish | `da` |  | `nl-sv-no-da-is-af` |
| Dutch | `nl` |  | `nl-sv-no-da-is-af` |
| English | `en` |  | `en-ru-uk`, `en-es-it-pt`, `en-km`, `en-fa`, `uz` |
| Estonian | `et` |  | `hu-fi-et` |
| Finnish | `fi` |  | `hu-fi-et` |
| French | `fr` |  | `fr-de` |
| Georgian | `ka` |  | `ka-hy` |
| German | `de` |  | `fr-de` |
| Greek | `el` |  | `el` |
| Gujarati | `gu` |  | `gu-bn-pa-si-or-as` |
| Hebrew | `he` |  | `he` |
| Hindi | `hi` | `hi-Deva` | `hi-mr-ur` |
| Hungarian | `hu` |  | `hu-fi-et` |
| Icelandic | `is` |  | `nl-sv-no-da-is-af` |
| Indonesian | `id` |  | `id-ms` |
| Italian | `it` |  | `en-es-it-pt` |
| Japanese | `ja` | `ja-Hira`, `ja-Kana` | `ja` |
| Kannada | `kn` |  | `ta-te-kn-ml` |
| Kazakh | `kk` |  | `kk-ky` |
| Khmer | `km` |  | `en-km` |
| Korean | `ko` |  | `ko` |
| Kurdish | `ku` | `ku-Kurmanji`, `ku-Sorani` | `ku` |
| Kyrgyz | `ky` |  | `kk-ky` |
| Lao | `lo` |  | `th-lo` |
| Latvian | `lv` |  | `lt-lv` |
| Lithuanian | `lt` |  | `lt-lv` |
| Macedonian | `mk` |  | `bg-sr-hr-bs-sl-mk` |
| Malay | `ms` |  | `id-ms` |
| Malayalam | `ml` |  | `ta-te-kn-ml` |
| Marathi | `mr` | `mr-Deva` | `hi-mr-ur` |
| Mongolian | `mn` |  | `mn` |
| Norwegian | `no` | `no-Bokmål`, `no-Nynorsk` | `nl-sv-no-da-is-af` |
| Odia | `or` |  | `gu-bn-pa-si-or-as` |
| Persian | `fa` |  | `fa`, `en-fa` |
| Polish | `pl` |  | `pl-cs-sk` |
| Portuguese | `pt` |  | `en-es-it-pt` |
| Punjabi | `pa` |  | `gu-bn-pa-si-or-as` |
| Romanian | `ro` |  | `ro-sq` |
| Russian | `ru` |  | `en-ru-uk` |
| Serbian | `sr` | `sr_latn` | `bg-sr-hr-bs-sl-mk` |
| Sinhala | `si` |  | `gu-bn-pa-si-or-as` |
| Slovak | `sk` |  | `pl-cs-sk` |
| Slovenian | `sl` |  | `bg-sr-hr-bs-sl-mk` |
| Spanish | `es` |  | `en-es-it-pt` |
| Swedish | `sv` |  | `nl-sv-no-da-is-af` |
| Tajik | `tg` |  | `tg` |
| Tamil | `ta` |  | `ta-te-kn-ml` |
| Tatar | `tt` |  | `tt-ba` |
| Telugu | `te` |  | `ta-te-kn-ml` |
| Thai | `th` |  | `th-lo` |
| Turkish | `tr` |  | `tr-az` |
| Turkmen | `tk` |  | `tk` |
| Ukrainian | `uk` |  | `en-ru-uk` |
| Urdu | `ur` |  | `hi-mr-ur` |
| Uzbek | `uz` | `uz-Latn`, `uz-Latin-Russian`, `uz-Cyrl` | `uz` |
| Vietnamese | `vi` |  | `vi` |

The models of all were loaded, and an English recording was told apart from each. Real speech was tried in English,
Russian, German and Spanish; how good the others are is for their speakers to say.
