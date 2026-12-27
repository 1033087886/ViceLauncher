# Translating ViceLauncher

| What | English | Translations |
| --- | --- | --- |
| The launcher | `Languages/en.json` | None in use yet |
| The [Vice Board](https://luckyhead11.github.io/ViceLauncher/) | `site/lang/en.json` | `site/lang/zh-CN.json` |
| The README | `README.md` | `README.zh-CN.md` |

The two `en.json` files have every text, grouped by the screen, page or script it comes from.

1. Copy the English file to one named after your language, such as `de.json` or `README.de.md`, in the
   same folder.
2. In a `.json` file, translate the text on the right of each line. Leave the text on the left as it is.
3. Keep everything in curly brackets, such as `{}`, `{name}` or `{0}`. Names and numbers go there. You can
   move them to another place in the sentence.
4. Open a pull request, or attach the file to an issue. A partly translated file is welcome too: what is
   missing stays English.

**The Vice Board** shows a translation once its language is in the `KNOWN` list at the top of
`site/assets/language.js`. It follows the reader's browser, and a menu at the bottom of each page changes it.
The first Chinese translation needs a look from someone who speaks it, and the page about what is sent is
still English.

**The launcher** itself is still English only. The language choice comes with the first finished translation.

`python scripts/strings.py` updates both English files after texts changed, and checks the translations.
