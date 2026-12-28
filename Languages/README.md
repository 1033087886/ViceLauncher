# Translating ViceLauncher

| What | English | Translations |
| --- | --- | --- |
| The launcher | `Languages/en.json` | `de`, `es`, `fr`, `pt`, `ru` and `zh-CN` in `Languages/` |
| The [Vice Board](https://luckyhead11.github.io/ViceLauncher/) | `site/lang/en.json` | the same six in `site/lang/` |
| The README | `README.md` | `README.de.md` and so on |

The two `en.json` files have every text, grouped by the screen, page or script it comes from.

1. Copy the English file to one named after your language, such as `it.json` or `README.it.md`, in the
   same folder.
2. In a `.json` file, translate the text on the right of each line. Leave the text on the left as it is.
3. Keep everything in curly brackets, such as `{}`, `{name}` or `{0}`. Names and numbers go there. You can
   move them to another place in the sentence.
4. Open a pull request, or attach the file to an issue. A partly translated file is welcome too: what is
   missing stays English.

**The Vice Board** shows a translation once its language is in the `KNOWN` list at the top of
`site/assets/language.js`. It follows the reader's browser, and a menu at the bottom of each page changes it.
No translation has been checked by a native speaker yet, so corrections are very welcome. In Chinese, the page
about what is sent is still English.

**The launcher** shows a translation once it has a line in the `LANGUAGES` list at the top of
`rust/crates/vicelauncher/src/ui/language.rs`. Players choose the language on the first setup page, or under
Settings, Appearance. This starts with the version after 3.0.6. Text that comes from elsewhere stays as it is:
the options of a port, what mods say about themselves, release notes and reviews.

`python scripts/strings.py` updates both English files after texts changed, and checks the translations.
