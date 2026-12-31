# Where it all comes from

What the app shows as fact should come from a source you can check. This
page lists each one, and says plainly where the app doesn't do that yet.

**The rule:** facts come from a named source, never from an AI.

## Built in

| What | From | Licence |
|---|---|---|
| Characters and family trees: names, family, tribe, time and verses | [STEPBible.org](https://www.stepbible.org), Tyndale House, Cambridge: the same TIPNR file. We changed a few things, each written down in `tools/mkpeople.py`: people first named in 1 Chronicles 11 to 29 are in David’s time, those in the lists before have no time, who has no time stands on the tree where the text first names them, no parent lives after their child, and what is a reading of the text says “perhaps”. God’s verses are counted from their tagged Hebrew and Greek texts, TAHOT and TAGNT | CC BY 4.0 |
| Who a character was | *Illustrated Bible Dictionary*, M. G. Easton, third edition, 1897, in its own words. The text is from [JWBickel/BibleDictionaries](https://huggingface.co/datasets/JWBickel/BibleDictionaries); matched to people by the verses it cites, in `tools/mkeaston.py` | Public domain |
| Places: names, and the verses that mention them | [STEPBible.org](https://www.stepbible.org), Tyndale House, Cambridge: the TIPNR file in [STEPBible-Data](https://github.com/STEPBible/STEPBible-Data) | CC BY 4.0 |
| Places: where they are on the map | [OpenBible.info](https://www.openbible.info) | CC BY 4.0 |
| Cross-references | [OpenBible.info](https://www.openbible.info), largely from the Treasury of Scripture Knowledge | CC BY 4.0 |
| Book introductions: the text | [Wikipedia](https://en.wikipedia.org), credited on each page | CC BY-SA 4.0 |
| Coastlines, lakes and rivers | [Natural Earth](https://www.naturalearthdata.com) | public domain |
| The little friends: the six animals and how they move | drawn for this app (`scripts/pets`); what each says of itself is in the verse beside it | GPL-3.0-or-later |
| Names of languages | Debian's iso-codes | LGPL-2.1+ |
| The sung Kyrie at the start | Kyrie XI (Orbis Factor), sung by Paterm, [Wikimedia Commons](https://commons.wikimedia.org) | CC BY-SA 3.0 |
| The other startup sounds | made for this app from public-domain hymn tunes | GPL-3.0-or-later |

STEPBible's file also has short descriptions of people and places. Its own
notes say those were adapted from an AI's output, so the app doesn't use
them: only names, family, tribe, time and verses.

## Downloaded when you ask

| What | From | Licence |
|---|---|---|
| Bibles, commentaries, dictionaries, devotionals, topical indexes | [CrossWire](https://crosswire.org), [eBible.org](https://ebible.org) and the Xiphos repository | each module's own, shown in Downloads |
| Greek and Hebrew word by word, grammar and lexicons | [STEPBible.org](https://www.stepbible.org), Tyndale House, Cambridge | CC BY 4.0 |
| Church fathers | [Christian Classics Ethereal Library](https://ccel.org) (Roberts, Donaldson and Schaff) | public domain |
| Berean Standard Bible audio, read by Bob Souer | [OpenBible.com](https://openbible.com) | public domain |
| Articles on a character, for those who choose it | [Encyclopædia Britannica, 11th edition](https://en.wikisource.org/wiki/1911_Encyclop%C3%A6dia_Britannica), 1911, from Wikisource | Public domain |
| Articles and pictures: books, characters, the timeline, church history | [Wikipedia](https://en.wikipedia.org) and [Wikimedia Commons](https://commons.wikimedia.org) | CC BY-SA 4.0; each picture its own |
| Stories for children: words, pictures and recordings (read by Steve Lossing) | [Open Bible Stories](https://www.openbiblestories.org), version 9, by unfoldingWord; pictures © [Sweet Publishing](https://www.sweetpublishing.com). Written for evangelism and discipleship; the app shows it as it is | CC BY-SA 4.0 |
| The children’s Bible | The Bible in Basic English, 1949/1964, from [CrossWire](https://crosswire.org) | Public domain in the United States, as CrossWire states |
| The Quran: text and transliteration | [Tanzil](https://tanzil.net) | Tanzil's terms |

## Written for this app, with no source given yet

This app is written with a lot of help from AI, and so were these. They may
well be right, but you can't check them, so they are to be replaced from
named sources or taken out:

- **The timeline:** its events, most dates and the summaries. The reigns of
  the kings of Israel and Judah follow Edwin R. Thiele's chronology.
- **Today in church history:** the daily entries.
- **Book introductions:** the traditional author and date. (The text itself
  is Wikipedia's.)
- **The fasting calendar:** what each tradition keeps on which day.

Found something wrong, or a better source?
[Open an issue](https://github.com/fonzi/bible/issues).
