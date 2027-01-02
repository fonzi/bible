# Tracker

Every feature and every bug, with where it stands. CHANGELOG.md says the
same to the people who use the app, in their words; TODO.md says what's
planned. A new bug gets a line here when it's confirmed, and "fixed" only
once its test is in the app's own suite.

**Found by:** *users* are the simulated ones who walk through the real app
(not evidence of what real people think); *QA* is the bug hunt, by round;
*security* is the separate networking review.

## Features

| For 0.20.0 | Status |
|---|---|
| Bring your study over from e-Sword, theWord, MySword, Xiphos and BibleTime | done |
| The welcome, with a daily devotional suggested | done |
| Guide Me, five steps around the app | done |
| Test mode, a new install each time | done |
| Tabs in the reader | done |
| Studies: tabs kept under a name and colour | done |
| Read aloud, any translation | done |
| The player at the top of the page | done |
| Notes formatted from a bar, without knowing Markdown | done |
| Notes read as verses, not as the file's code | done |
| Keyboard alone, everywhere | done |
| Search in pages of 500, every verse it finds | done |
| Colours easier to tell apart, across the app | done |
| Problem reports, read and sent by you | done |
| A greeting at Christmas | done |
| Website: Import page and developers' page | done |
| How a word was translated (word study) | done, in 0.21.0 |
| The church fathers on this verse | done, in 0.21.0 |
| Places in order, on the map | done, in 0.21.0 |

## Bugs fixed for 0.20.0

| # | Bug | Found by | Severity |
|---|---|---|---|
| 1 | Opening a passage landed on a later verse, so a note could go on the wrong one | users | high |
| 2 | The Notes page showed the file's own code | users | medium |
| 3 | Psalm headings stacked one word a line | users | medium |
| 4 | The panel named a verse the page wasn't at | users | medium |
| 5 | Tabs shrank to "Ho…" though there was room | users | low |
| 6 | The note bar's last button was cut off | users | low |
| 7 | Stray underscores in the Greek dictionary | users | low |
| 8 | "greek new testament" lost its capitals | users | low |
| 9 | The book list didn't narrow while typing "psalm 23" | users | low |
| 10 | Hidden Markdown marks were taken out of the file on saving, highlights with them | QA 1 | critical |
| 11 | A highlight erased a note written on the Notes page or in Obsidian | QA 1 | high |
| 12 | The Notes page lost what was typed just before opening another file | QA 1 | high |
| 13 | The reader lost a note typed just before picking another verse, chapter or tab | QA 1 | high |
| 14 | A note file that isn't UTF-8 was emptied or replaced | QA 1 | high |
| 15 | Looking at a note as text wrote over changes made outside the app | QA 1 | high |
| 16 | Obsidian's tags and its way of writing highlights were dropped | QA 1 | high |
| 17 | Problem reports could hold your tags and colour names | QA 1 | high |
| 18 | A name of three letters stayed in the report | QA 1 | medium |
| 19 | A fatal GTK error wasn't recorded as a crash | QA 1 | medium |
| 20 | GTK's warnings never reached the log | QA 1 | medium |
| 21 | A message with "&" in it came up blank | QA 1 | medium |
| 22 | "Romans 8.md" of your own opened as an empty chapter | QA 1 | medium |
| 23 | With the marks hidden, Bold went on the wrong letters | QA 1 | medium |
| 24 | One bad setting reset them all, and the bookmarks | QA 1 | medium |
| 25 | A background job's failure was offered as a crash | QA 1 | low |
| 26 | A note starting with a rule was hidden as front matter | QA 1 | low |
| 27 | Italic over two italic words, and Bold over two lines | QA 1 | low |
| 28 | Taking off a quote selected the line before | QA 1 | low |
| 29 | Menu buttons had no name in the record | QA 1 | low |
| 30 | Quitting lost the last second of typing | QA 1 | high |
| 31 | Saving a note moved the cursor to its start | QA 1 | high |
| 32 | A pause while typing dropped the space before it | QA 1 | medium |
| 33 | Side by side was forgotten at the next start | QA 1 | medium |
| 34 | A very long new name deleted the study | QA 1 | high |
| 35 | "John 3:16" and "John 3-16" were one study file | QA 1 | high |
| 36 | Back from a book's introduction skipped a passage | QA 1 | low |
| 37 | Switching tabs added to the trail | QA 1 | low |
| 38 | Turning "Follow my reading" on didn't catch up | QA 1 | low |
| 39 | A renamed study kept its old name on the tabs | QA 1 | low |
| 40 | The study switcher's button named another study, and Return on "Stay Here" left | QA 1 | medium |
| 41 | The passage menu listed another tab's Bible's books | QA 1 | low |
| 42 | A highlight on words in quotes didn't show | QA 1 | medium |
| 43 | Words after a footnote mark were highlighted two letters off | QA 1 | medium |
| 44 | A verse menu vanished when a note saved under it | QA 1 | medium |
| 45 | Import: an empty journal crashed the review page | QA 1 | critical |
| 46 | Import: nothing was found in a folder with an accent | QA 1 | critical |
| 47 | Import: a short note was dropped if a longer one held its words | QA 1 | high |
| 48 | Import: MySword's own notes were never found | QA 1 | high |
| 49 | Import: doing it twice doubled verse lists and StudyPad notes | QA 1 | high |
| 50 | Import: "[see Rom 5:8]" was changed, and doubled the next time | QA 1 | high |
| 51 | Import: Greek, Hebrew and Russian came over as gibberish | QA 1 | high |
| 52 | Import: a Windows path in a note was taken for formatting | QA 1 | medium |
| 53 | Import: one damaged book ended the whole search | QA 1 | medium |
| 54 | Import: notes still in a database's side file were missed | QA 1 | medium |
| 55 | Import: notes on whole chapters were left out | QA 1 | medium |
| 56 | Import: of two backups of a commentary, one was offered | QA 1 | medium |
| 57 | Import: a long title in Hindi stopped the rest | QA 1 | medium |
| 58 | Import: "Everything's here" when it wasn't | QA 1 | medium |
| 59 | Import: a module's name could lead out of the folder | QA 1 | medium |
| 60 | Test mode could open your real notes | QA 1 | medium |
| 61 | Import: a run into the next chapter lost its range | QA 1 | low |
| 62 | Import: a note changed here got its old text added again | QA 1 | low |
| 63 | Import: untitled journal entries lost their dates | QA 1 | low |
| 64 | Import: notes stored as Windows text were skipped | QA 1 | low |
| 65 | Import: emoji, table cells, empty italics and entities | QA 1 | low |
| 66 | Import: "&" in a folder's name blanked its line | QA 1 | low |
| 67 | Import: closed partitions were listed twice | QA 1 | low |
| 68 | Import: the copy button stuck on "Copying…" | QA 1 | low |
| 69 | Import: two searches at once could mix up | QA 1 | low |
| 70 | Import: OneDrive and folders in other languages weren't searched | QA 1 | medium |
| 71 | A second test-mode window emptied the first one's profile | QA 1 | low |
| 72 | Clicking a verse could write over a note made on it in Obsidian | QA 2 | high |
| 73 | The open verse's note, changed elsewhere too, was written over | QA 2 | high |
| 74 | The reader dropped a note the disk had refused | QA 2 | high |
| 75 | So did the Notes page | QA 2 | high |
| 76 | With no notes yet, the pencil opened an editor that never saved | QA 2 | high |
| 77 | A note just typed wasn't on the Notes page yet | QA 2 | medium |
| 78 | Return right after typing opened another study | QA 2 | medium |
| 79 | Bookmarks with a tag like "prayer/family" couldn't be exported | QA 2 | low |
| 80 | Every verse menu opened stayed in memory | QA 2 | low |
| 81 | Import: two long files alike in their first megabyte were taken for one | review | high |
| 82 | A media key, or play in GNOME's panel, crashed the app | QA 2 | high |
| 83 | Guide Me's bubble stayed on a verse that had gone, and could crash | QA 2 | high |
| 84 | "Work offline" was ignored when a link or a GNOME search opened Bible | QA 2 | medium |
| 85 | In Spanish, one click on "Stop plan" cleared a plan; so did "Switch" in any language | QA 2 | high |
| 86 | Two themes of yours with like names: the second replaced the first | QA 2 | high |
| 87 | When the desktop's voice couldn't speak, the pages raced on | QA 2 | medium |
| 88 | Pause and Stop from the media controls didn't stop the voice | QA 2 | medium |
| 89 | After the last chapter, the next one opened read itself aloud | QA 2 | low |
| 90 | A download ending while the voice read broke the player | QA 2 | medium |
| 91 | Changing Bible while words were being indexed: no answer | QA 2 | medium |
| 92 | Stopping at once left "Reading 3:5" on the page | QA 2 | low |
| 93 | An update was installed without checking what was downloaded | security | medium |
| 94 | A secure download could be sent on to an insecure address | security | medium |
| 95 | Installing one module could replace another | security | medium |
| 96 | No limit on what a downloaded archive unpacks to | security | low |
| 97 | Temporary files had names another account could guess | security | low |
| 98 | Settings and the record could be read by other accounts | security | low |
| 99 | A picture's caption could link anywhere | security | low |
| 100 | A study kept at one passage opened at another, once you'd read on | users 2 | high |
| 101 | Back in the trail slid out of sight, and the hidden player took half the row | users 2 | high |
| 102 | Search found nothing for a verse remembered by its sense | users 2 | high |
| 103 | Word study stopped at a download the King James doesn't need | users 2 | medium |
| 104 | Cross-references said "pick a verse" with one picked | users 2 | medium |
| 105 | Bringing notes over spoke of "partitions" and didn't say where to look | users 2 | medium |
| 106 | With two Bibles side by side, clicking a verse jumped to the top of the chapter | users 3 | high |
| 107 | A right click could open the panel and lose its menu | users 3 | medium |
| 108 | Tab was trapped in the note box, which had no name for a screen reader | users 3 | high |
| 109 | A verse with a note or a highlight sounded like any other | users 3 | medium |
| 110 | Failed downloads and "Saved" weren't spoken | users 3 | medium |
| 111 | The Greek pane kept another verse's word as "in this verse" | users 3 | medium |
| 112 | Kept trails and imported topics showed as raw Markdown | users 3 | high |
| 113 | Search looked in the Bible you'd read before, not the one open | users 3 | medium |
| 114 | Three open panel sections left one a thin strip | users 3 | medium |
| 115 | The arrow beside Cross-references drew the whole Bible, not your verse | users 3 | medium |
| 116 | "From above," and "from above." counted as two translations | users 3 | low |
| 117 | A Greek adverb was called Aramaic | users 3 | low |
| 118 | A commentary on the whole chapter opened at its top, not at your verse | users 3 | medium |
| 119 | The import said "Everything's here" with books left behind | users 3 | medium |
| 120 | "Show in Files" said nothing when nothing opened | users 3 | low |
| 121 | Strong's entries showed beta code ("A)/NWQEN") | users 3 | low |
| 122 | Today quoted a note with its raw marks | users 3 | low |
| 123 | A passage opened from a link at start wasn't scrolled to | pictures | medium |
| 124 | With wide fonts, a narrow window cut the trail's current passage | CI | low |
| 125 | The splash opened on a grey box before it was see-through | the owner | medium |
| 126 | A search result opened in another Bible than the one searched | users 4 | high |
| 127 | Another Bible picked on Search changed nothing | users 4, the owner | high |
| 128 | Back returned to the top of the chapter, not to your verse | users 4 | high |
| 129 | Opening the study you're in dropped what you'd changed, without a word | users 4 | high |
| 130 | "Verse map" opened the last drawing instead | users 4 | medium |
| 131 | References on two lines ran together ("28 - 1") and broke a link | users 4 | medium |
| 132 | The commentary opened partway down a chapter | users 4 | medium |
| 133 | The commentary didn't say when it has no part on your verse | users 4 | medium |
| 134 | A new word's dictionary entry opened partway down | users 4 | low |
| 135 | A locked book was counted twice in the import | users 4 | low |
| 136 | The player hid part of a tab when a study was open | users 4 | low |
| 137 | The main menu's items had no names for a screen reader | users 4 | high |
| 138 | Search results were read out without their words | users 4 | medium |
| 139 | Ctrl+L did nothing outside the Bible page, and Ctrl+F kept the old search | users 4 | medium |
| 140 | A menu on a page no longer in a window crashed GTK (may be the crash seen once) | review | high |
| 141 | A Strong's number searched in a Bible without them blamed its wording | the owner | medium |
| 142 | The verse button stayed behind as you scrolled | the owner | medium |
| 143 | The chapter was named twice, over the text | the owner | low |
| 144 | Chips left out verse to verse, and where you began | the owner | medium |
| 145 | Scrolling changed the chip you'd left | the owner | medium |
| 146 | A kept trail couldn't be opened again | the owner | medium |
| 147 | Tabs in one chapter all had the same name | the owner | low |
| 148 | The play button was an oval, and the row didn't line up | the owner | low |
| 149 | The links' preview had no margins, and showed empty | the owner | low |
| 150 | A long list of links stopped, and said to zoom in | the owner | medium |
| 151 | The recording wasn't offered beside other versions | the owner | medium |
| 152 | Between 720 and 1000 px the reader pushed the window's buttons out of sight | walks | high |
| 153 | A message crashed the app where there's no message bus | walks | high |
| 154 | Clicking a verse, or any menu, sent someone who never picked a Bible back to verse 1 | users 5 | high |
| 155 | Drawing the chapter again (a Bible added, larger text) lost your place | users 5 | high |
| 156 | The commentary opened partway down a new chapter | users 5 | high |
| 157 | "No part of its own on verse 16" was cut off, so it seemed not to follow | users 5 | high |
| 158 | Return on a cross-reference in the side panel did nothing | users 5 | high |
| 159 | A search result opened by keyboard left the focus behind | users 5 | medium |
| 160 | A search for words another of your Bibles has didn't say so | users 5 | medium |
| 161 | "light" in quotes was said to be in no verse | users 5 | high |
| 162 | A chip in the trail could be cut to its last letter | users 5 | low |
| 163 | The verse map said 0 cross-references when its threads were off | users 5 | low |
| 164 | A hole under a note's words on a busy computer | users 5 | low |
| 165 | The verse menu opened without a word to a screen reader, its colours by name only | users 5 | medium |
| 166 | A word's page said "Used 0 times" without the Greek download | review | high |
| 167 | A verb's helpers were counted as other translations (146 for 142) | review | medium |
| 168 | The fathers panel offered a volume you'd already downloaded | hunt 5 | high |
| 169 | Moving a verse during a download let you start it twice | hunt 5 | medium |
| 170 | A place spelt another way ("Zeboim") came last in its verse | hunt 5 | medium |
| 171 | Words in quotes were never found in Chinese | hunt 5 | low |
| 172 | "Show All" of a word's verses stopped at 200 | hunt 5 | low |
| 173 | The tip's Dismiss button was an oval | CI | low |
| 174 | The header didn't fit half a screen with five panel buttons | walks | medium |
| 175 | The verse menu's bookmark was a star with no word | review | low |
| 176 | A volume's button stayed at "Downloading" when the Downloads page's try had failed | hunt 6 | medium |
| 177 | A volume begun on one page could be asked for again on the other, and failed | hunt 6 | low |
| 178 | Places under another name (Lydda for Lod, the south for the Negeb) came last in their verse | hunt 6 | medium |
| 179 | Continue reading opened the chapter at its top | users | medium |
| 180 | Continue reading named the verse above the one you were on | review | medium |
| 181 | At the foot of a chapter, the verse you clicked wasn't the one the commentary took | users | high |
| 182 | After a jump the keyboard stayed behind, and nothing was read out | users | high |
| 183 | 27 King James verses showed "\nd" | users | medium |
| 184 | A lexicon entry read "Abbott-Smith does not include the article here." | users | low |
| 185 | "Clear" on a journey couldn't be undone, and its stops weren't kept | users | medium |
| 186 | A sermon on the verse was missed when the library names its passage in a tag of its own | owner's volumes | high |
| 187 | Anything laid out past the window's edge stayed there, where no click reaches it | review | high |
| 188 | Getting an article on a church father, nothing showed it was working | owner | medium |
| 189 | Pictures Wikipedia held back were each waited for, 20 seconds at a time | review | medium |
| 190 | Places in Order: ticking the stops in order left Next greyed out | owner | medium |
| 191 | The map's zoom buttons had square dark corners behind them | owner's picture | low |
| 192 | On white days the app was gold | owner | medium |
| 195 | A cross-references drawing under way was stopped and begun again at every repaint, for ever | GitHub's machine | high |
| 199 | Going Back in the setup and on again quickly did nothing | setup's own test | medium |
| 239 | The family tree said nothing to the keyboard or a screen reader | can't see | high |
| 238 | Characters: a name searched while only the angels showed wasn't found | noob | medium |
| 237 | Family tree: the switches lay under the drawing | noob, pastor | high |
| 236 | The verse's pop-up showed one name of three | noob, pastor | high |
| 235 | Family tree: names got smaller on zooming in | pastor | low |
| 234 | Ten towns with a founder were listed as people; Deborah's husband as a woman; Eve as Adam's sister | own check | high |
| 233 | "perhaps" before the first child seemed to be about them all; Boaz's mother was missing | pastor | medium |
| 232 | Readings said as fact: Nahash as Jesse's wife, Mary's tribe, whose sons Jesus' brethren are | pastor | high |
| 231 | The timeline's eras and years scrolled away with the rest | owner | low |
| 230 | Places showed descriptions adapted from an AI's output, as if from STEPBible | owner | high |
| 229 | A verse with a note still offered "Add note" | can't see | low |
| 228 | Alt+1 didn't say it had gone to Today | can't see | low |
| 227 | Escape did nothing in the note's buttons and the side panel | can't see | low |
| 226 | The commentary was read out from verse 1, whatever verse you were on | can't see | medium |
| 225 | A devotional picked with no internet was offered as if never picked | can't see | medium |
| 224 | Nothing told a keyboard user that F6 and the Menu key are there | can't see | medium |
| 223 | Setup didn't say which step you were on, or that the look could be skipped | can't see | low |
| 222 | An opening screen's preview was gone in under two seconds | loves it | low |
| 221 | The colour code's message said "six letters or digits": #12GGGG is that | hates it | low |
| 220 | F10, Escape, then a space opened the main menu again | hates it | medium |
| 219 | Today's "What's happening" read "A · Psalm · of · David", a word a line | middle | medium |
| 218 | The × on a study's only tab did nothing | middle | low |
| 217 | The colour wheel opened under the verse's menu | middle | medium |
| 216 | + for your own colour closed the menu of a picked phrase | middle | high |
| 215 | Preferences: − and + for the text size did nothing | middle | high |
| 214 | Footnotes were read out as "star", and only a mouse could open one | can't see | medium |
| 212 | A study's colours left out the ones you'd made for highlights | pastor | low |
| 211 | A right click was the only way to hide a card on Today | can't see | medium |
| 210 | Setup: the devotional picked was forgotten after Back | can't see | medium |
| 209 | After a dialog opened from the main menu, every key was dead | can't see | high |
| 208 | An opening screen's preview came up in the corner | noob | low |
| 207 | After highlighting, the keyboard was on the date line, not the verse | can't see, noob | medium |
| 206 | Enter after a colour code opened the Timeline (it was taken at its last letter) | noob, pastor | high |
| 205 | A tooltip stayed over the menu its button opened | owner's list, pastor | low |
| 204 | The book list opened at Genesis | owner's list | low |
| 203 | F6 didn't reach the side panel | can't see | medium |
| 202 | Setup offered locked Bibles that can't be read | bug hunt | medium |
| 201 | Setup's last page said "still downloading" after a failure | bug hunt | medium |
| 200 | Setup: a failed Bible went unsaid once the devotional arrived; Try Again retried only one | bug hunt | medium |
| 213 | Devotional previews ran two sentences together | bug hunt | low |
| 198 | Picking a devotional in the welcome closed it | owner | medium |
| 197 | Bringing a study over: opening the help cut the notice above it | owner's picture | medium |
| 196 | About, closed on Details, opened there again, 200 px high | owner | low |
| 194 | The player covered the end of the row of tabs | owner's picture | medium |
| 193 | On GTK 4.16 and later the accent reached only half the app | owner's picture | medium |
| 240 | The arrows moved the sidebar's highlight off the page that's open, and a screen reader said "selected" on every row | users 6 | medium |
| 241 | Each look in the first setup took two Tabs | users 6 | low |
| 242 | The box that opens with Ctrl+L had no name for a screen reader (that it read out every book was the test's own stand-in, not Orca) | own check | medium |
| 243 | The side panel said "MHCC", and the notes' settings "Markdown" | users 3 and 5 | low |
| 244 | David's line stood in the united monarchy; 634 people had a time the text doesn't give (402) or a wrong one (232) | pastor | high |
| 245 | Nahash and Jesse were each the other's wife, and Nahash David's parent | pastor | high |
| 246 | Ruth stood far from Boaz on the tree | pastor | medium |
| 247 | Alt+Page Down left the keyboard on the last verse, and Alt+Page Up said nothing | can't see | high |
| 248 | "Exodus 99" opened as a page, and said another Bible had no Exodus | hates it | high |
| 249 | "Pick up where you left off" gave the chapter's last verse | middle, noob | high |
| 250 | A plan's count stayed at 0 as days were ticked | noob | high |
| 251 | Guide Me ended by itself at step 3, partway down a chapter; Done left Downloads lit | noob | medium |
| 252 | "Remove Study" was white on white | loves it | high |
| 253 | Look Up on Wikipedia did nothing offline | middle, noob, hates it | medium |
| 254 | A theme's download offline showed a raw error and couldn't be tried again | loves it | medium |
| 255 | A right click opened Cross-references by itself | middle, hates it, loves it | medium |
| 256 | The person icon was the church fathers | pastor, noob, hates it, loves it | medium |
| 257 | Mary Magdalene "not named in the text" | noob | medium |
| 258 | A word's meaning was buried in Greek; the page picked another word | middle | medium |
| 259 | The last search's verses stayed under a new one | hates it | low |
| 260 | Jesus' page said "Parents: Joseph, Mary" and no more; now "as was supposed" (Luke 3:23) | pastor | high |
| 261 | The people's pages couldn't be found from Search or the text | noob, loves it, hates it, can't see | high |
| 262 | A character's page didn't say who they were | noob, middle | high |
| 263 | Back went to the start of the chapter, not the verse read to | can't see | high |
| 264 | Tabs pressed quickly came back at the chapter's end | hates it | high |
| 265 | A search that found nothing took ten seconds; one wrong word found nothing | hates it, noob | high |
| 266 | "Mary" found "summary" first | noob | medium |
| 267 | The next-chapter arrow, pressed from the page's end, thought you were on the last verse | middle | high |
| 268 | A plan left you alone at the end of a chapter; done for today asked for tomorrow's | middle | medium |
| 269 | Escape didn't close the commentary's list | pastor | medium |
| 270 | Clearing the tree's search with its × left the keyboard elsewhere | pastor | medium |
| 271 | A name typed in Go to a passage did nothing, silently | can't see, hates it | medium |
| 272 | Down from Find Someone went backwards along the filters | can't see | medium |
| 273 | "Jews" in a verse offered Judah | own check | medium |
| 274 | 500 results drawn at once froze the window | own check | medium |
| 275 | A colour called "Promises" said something about the verse you hadn't | pastor, noob, middle, can't see | medium |
| 276 | A menu opened just after going to a verse closed by itself | own check | medium |
| 277 | Typing on the Characters page went nowhere | own check | medium |
| 278 | Stopping the reading aloud could leave a program running at full speed for good, where the desktop's speech service didn't answer | own check | high |
| 279 | On a busy computer the book list still opened at Genesis | own check | low |
| 280 | Lot's daughters were given as his wives; Goliath as a son of the giant; Er and Onan and a porter of David's in the wrong age | bug hunt | high |
| 281 | Easton's entries ran two people of one name together, or said what the text contradicts | bug hunt | high |
| 282 | Luke, Titus and others "named" in the note under a letter | bug hunt | medium |
| 283 | Adding a bookmark ran the last search again, in another Bible, or reopened a passage typed in Search | bug hunt | high |
| 284 | Back from a person found in Search went to the Bible | bug hunt | medium |
| 285 | Back lost the verse you'd read to with Follow my reading off | bug hunt | medium |
| 286 | The side panel left open on Notes came back closed without a commentary | bug hunt | low |
| 287 | "Jude 5" was read as a chapter | bug hunt | medium |
| 288 | Classic typography: picking a chapter's first word left out its initial | bug hunt | low |
| 289 | The King James names (Noe, Esaias, Elisabeth) found no one | bug hunt | high |
| 290 | A typed apostrophe, "Judea" or two spaces found nothing | bug hunt | high |
| 291 | Searching "forest" by its sense matched every "for" | bug hunt | medium |
| 292 | A plan with a skipped day, and today read, said "on track" | bug hunt | low |
| 293 | Any section of the side panel opened from the verse’s menu brought the commentary with it | new users | high |
| 294 | Offline, the setup’s list of Bibles said “Nothing by that name” | new users | medium |
| 295 | Listen began at verse 1, wherever you were; a voice that didn’t answer said nothing lasting | new users | high |
| 296 | Tab on a verse did nothing, for ever, by keyboard | new users | high |
| 297 | F6 to the sidebar and back lost the verse the arrows had reached | new users | medium |
| 298 | “Follow the church year” looked switched off on a white day, in light | new users | low |
| 299 | “Read” in Today’s church history did nothing offline | new users | medium |
| 300 | A slip of the spelling (“divorse”) found nothing and offered nothing | new users | medium |
| 301 | A passage typed in Search opened in a Bible without it, the last search still under it | new users | medium |
| 302 | Orthodox days called strict were marked as ordinary fasts; no word on fish after 17 December | new users | high |
| 303 | Pressing a name painted on the tree from afar opened no one; half-siblings were called full | new users | medium |
| 304 | The verse in the middle of the page looked highlighted though nobody picked it | new users | low |
| 305 | Play was greyed out when a recording couldn’t download, with a voice there to read | new users | high |
| 306 | F6 while a chapter was still opening: the page took the keyboard back | GitHub’s tests | medium |
| 307 | The psalms’ titles (“Song of degrees”) weren’t searched | bug hunt | medium |
| 308 | In the Flatpak, notes, highlights and studies were gone after closing: Documents wasn’t shared with it | owner | critical |
| 309 | A crash as a menu with the keyboard in it closed: GTK read what it had let go of (the crash seen once, too) | owner | critical |
| 310 | Characters stood in the sidebar, though the Reading room was agreed | owner | medium |
| 311 | “Look Up on Wikipedia” opened a page of search results, and some were about someone else | owner | high |
| 312 | The commentary said nothing on a book it doesn’t cover | owner | medium |
| 313 | ‹ and › left the verse button saying “Verse” | owner | low |
| 314 | An open study couldn’t be saved over where you were; Ctrl+S did nothing | owner | high |
| 315 | “You’re not connected to the internet” on the first press in the Flatpak, online | owner | high |
| 316 | Undated people and families stood before Adam, or in Eden | owner | high |
| 317 | Switch study: uneven cards, one passage four times, cut-off quotes | owner | medium |
| 318 | Two tabs folded into “1 more” with room for both | review | low |
| 319 | The window asked for up to 1297 px where 960 were free, while the side panel slid away | owner’s log | medium |
| 320 | God was named in one verse, and joined to no one but Jesus and Legion | owner | high |
| 321 | Two Marys on the tree, told apart only by a verse | owner | medium |
| 322 | Reading aloud said speech wasn’t installed, in the Flatpak: spd-say wasn’t, and the desktop’s speech wasn’t shared | owner | high |
| 323 | In the verse menu the verse you’re at was white on white, by day | review | medium |
| 324 | Most of an old Britannica article could be left out: the part in small type | own check | high |
| 325 | A picture saved from Wikipedia was always named "Picture": its caption has a link in it, which the name's reader refused | owner | medium |
| 326 | Installed counted 37 church fathers' volumes with none downloaded, and listed no articles or icons | owner | medium |
| 327 | A slow download could seem stuck: only the logo turned | owner | medium |
| 328 | After Download All, Browse still offered what was just downloaded | own check, before release | medium |
| 329 | On a busy computer, a tab or verse could open at the top of its chapter. Seen once in 20 runs, not made to happen since; the likely cause is fixed | the suite, once | medium |
| 330 | Point at a word tagged with several and one of them was picked, or the dictionary's form shown as the text's | QA, 0.25 | medium |
| 331 | A module's update stopped halfway left half of the new one in the old one's place | QA, 0.25 | high |
| 332 | An article fetched again without its pictures replaced the one that had them | QA, 0.25 | medium |
| 333 | Try Again while offline, or while its list was at it, lost what had failed | QA, 0.25 | medium |
| 334 | Find's count could be the last Bible's; ’ and æ weren't found; a verse could be listed twice, out of the Bible's order | QA, 0.25 | medium |
| 335 | Find stayed open over a book's introduction, and Esc left the keyboard nowhere | QA, 0.25 | low |
| 336 | The little friend stood still all session if the app opened with a splash | QA, 0.25 | high |
| 337 | Stop, while a story's recording was still downloading, started the computer's voice instead | QA, 0.25 | high |
| 338 | Story covers stayed blank if the list was seen before the pictures came, and nothing offered the rest | QA, 0.25 | medium |
| 339 | A switch in Preferences, or a download ending, took the children's Bible back to verse 1 or stopped its reading | QA, 0.25 | medium |
| 340 | A paused reading's Play in the bar could sound over another | QA, 0.25 | low |
| 341 | In a small window the page behind pushed the bar at the bottom off its edge | own check, 0.25 | medium |
| 342 | Preferences' tabs went to the bottom and were cut off | owner, 0.25 | medium |
| 343 | Today, Cross-references and the verse map were wider than a small window | owner, 0.25 | medium |
| 344 | The easy Bible had no way to another book or chapter at the top | owner, 0.25 | medium |
| 345 | Pressing the little friend's verse opened the other Bible | owner, 0.25 | medium |
| 346 | Story covers were blank while they downloaded, and pictures couldn't be saved | owner, 0.25 | medium |
| 347 | Downloads said "50 of 1" beside the stories, and one recording couldn't be chosen | owner, 0.25 | medium |
| 348 | Browse had fewer kinds than Installed: articles, fathers, stories and audio weren't in it | owner, 0.25 | high |
| 349 | Britannica "has nothing" on Jesus, Paul and others it has under another name | owner, 0.25 | medium |
| 350 | Britannica's pictures were passed over | owner, 0.25 | medium |
| 351 | Cross-references on the ASV: a blank page and "0 links", with its own 11 in place of the built-in ones | owner, 0.25 | high |
| 352 | Pointing at "were" in Genesis 8:7 (ASV) told the Hebrew for "water" | owner, 0.25 | medium |
| 353 | The welcome showed four opening screens of ten, and four animations of eight | owner, 0.25 | low |
| 354 | Nothing warned, before the first Bible, that some countries forbid one | owner, 0.25 | medium |
| 355 | A story's page wasn't as drawn: no Back and Next under it, and its passage only on the last page | owner, 0.25 | low |
| 356 | Changing between a recording and the computer's voice took finding, and lost your place | owner, 0.25 | medium |
| 357 | Browse left out Bibles, commentaries and the rest until the catalogue was loaded; names differed between the tabs | owner | medium |
| 358 | Browse still said “Downloaded” of what had just been removed | QA | medium |
| 359 | Installed kept a removed church-fathers volume | QA | medium |
| 360 | The cross-references count followed you into the Bible's bottom bar | QA | medium |
| 361 | Picking Recording while it was downloading hid the progress | QA | medium |
| 362 | Back to the computer's voice, it read from the old place and not the verse you'd picked | QA | medium |
| 363 | A downloaded chapter's Play used the computer's voice | QA | medium |
| 364 | A downloaded article said “Download” again after a search in its list; peoples were offered as people; the story search was lost on Back | QA | medium |
| 365 | Joseph, Mary's husband, was said to have no Wikipedia article | owner | medium |
| 366 | Jesus had no lines back to Moses, Abraham and David on the tree | owner | medium |
| 367 | The Journey page was too tall for a small window with larger letters | CI | medium |
| 368 | A note written while the chapter was read aloud was saved on the verse being read | QA, 0.25 | high |
| 369 | What Orca said lost the rest of a verse, and Stop silenced Orca | QA, 0.25 | high |
| 370 | A story page, and the next chapter, were said by Orca while the voice read them | QA, 0.25 | high |
| 371 | The media keys started the Bible over a children's story, or with no player to be seen | QA, 0.25 | high |
| 372 | Pause in the bottom bar took its own Play away | QA, 0.25 | medium |
| 373 | The speed did nothing until stopped and started | QA, 0.25 | medium |
| 374 | A reading begun right after a stop lost its first verse | QA, 0.25 | medium |
| 375 | A recording that came while the voice stood in was passed over | QA, 0.25 | medium |
| 376 | Words the text has in brackets weren't read | QA, 0.25 | medium |
| 377 | The player's button was called Play while it read | QA, 0.25 | medium |
| 378 | The voice went on after the window closed; a picked voice read every language | QA, 0.25 | low |
| 379 | The computer's voices were listed a hundred times over | owner, 0.25 | medium |
| 380 | The words of Christ kept the day's dark red once the desktop went dark | golden pictures | high |
| 381 | Books' names cut off beside the circle and the matrix; the search box over the drawing | golden pictures | medium |
| 382 | Stories for children: 51 in the list, 52 on the page | golden pictures | low |
| 383 | In Spanish, Remove in Downloads didn't ask first | reading the code | high |
| 384 | In Spanish, Today was wider than its window | golden pictures | high |
| 385 | On a busy computer a chapter could be left at its top, not at its verse | the suite, now and then | medium |
| 386 | A second computer's first sync wiped the first one's tags | QA, 0.26 | critical |
| 387 | A computer that joined with an older plan took away the days read | QA, 0.26 | critical |
| 388 | Settings copied to a second computer: bookmarks never travelled | QA, 0.26 | high |
| 389 | With the other clock ahead, a tag typed here went at once | QA, 0.26 | high |
| 390 | Settings from a backup took newer bookmarks away everywhere | QA, 0.26 | high |
| 391 | "Keep Both" doubled tags and could drop a short note | QA, 0.26 | high |
| 392 | `--state=FILE` opened your own profile | QA, 0.26 | high |
| 393 | "Only highlights differ" when the text above the verses did | QA, 0.26 | medium |
| 394 | A saved state could write in your notes folder | QA, 0.26 | medium |
| 395 | With no room to write, an older tag won over a newer | QA, 0.26 | medium |
| 396 | A dictionary saved to a file left out its pictures | QA, 0.26 | medium |
| 397 | Of several files, the one that failed wasn't mentioned | QA, 0.26 | medium |
| 398 | A licence that names only CrossWire passed as free to pass on | QA, 0.26 | medium |
| 399 | In Spanish, Wikipedia was asked with the Spanish book name | QA, 0.26 | low |
| 400 | A place months old was offered as newer | QA, 0.26 | low |
| 401 | In the Catholic fasting calendar, a solemnity on a Friday was a day of abstinence | catechist, 0.26 | high |
| 402 | Concise commentary “may go on to” a verse its own heading leaves out | pastor, 0.26 | medium |
| 403 | Word study gave “me” as a way of putting “believe” | pastor, 0.26 | medium |
| 404 | “Mt 5” wasn't understood in Search, nor “Juan 3, 16” in Spanish | catechist, 0.26 | high |
| 405 | “Salmos 23” for one psalm, and English left on Today, Downloads and the reader in Spanish | catechist, 0.26 | medium |
| 406 | Home and End went to the heading and the button under the chapter, unsaid | can't see, 0.26 | high |
| 407 | Listen from the keyboard stayed on its button, the player open and unsaid | can't see, 0.26 | high |
| 408 | Tab in a verse with footnotes said the whole verse again | can't see, 0.26 | medium |
| 409 | A highlight's name was said twice | can't see, 0.26 | low |
| 410 | Today quoted the chapter's first note, not the one where you left | pastor, 0.26 | low |
| 411 | Psalms and Proverbs in a month said five psalms every day; some days have four | first-timer, 0.26 | low |
| 412 | 35 places of unknown location were drawn in the Congo | following Paul on the new map | high |
| 413 | Asia, Philistia, Cappadocia, Greece, Persia, Idumea and Punon were drawn in another land | pastor and history teacher, on the new map | high |
| 414 | 20 or so desert camps no one can find were drawn on a neighbour's spot, so Moses walked through Canaan | history teacher, newcomer | high |
| 415 | “64 stops joined, of 69 places” counted two different things | pastor, history teacher | low |
| 416 | The map changed without a word for a screen reader: the next event, Play, a stop | can't see | high |
| 417 | A stop's row and its tick couldn't be reached with Tab | can't see | high |
| 418 | Going to another tab and back lost how far you'd read | student | high |
| 419 | Versions stacked for a narrow window stayed so in a wide one, and the verse was lost | student | medium |
| 420 | A definition beginning in Hebrew was set from the right | student | medium |
| 421 | Versions ticked in the menu came only seconds after it closed | student, pastor | medium |
| 422 | Side by side didn't say which version was which to a screen reader | can't see | medium |
| 423 | “Meanwhile” on the timeline, tribes, camps and Today's places in English, in Spanish | history teacher | medium |
| 424 | Today quoted verse 1 beside the verse you left at | pastor | low |
| 425 | Alt+Left did nothing on word study | student | low |
| 426 | Moses was “also called Manasseh” | newcomer | low |
| 427 | Verses in commentaries weren't links: “ver. 16”, “1 Kin. 3:4”, those after another link | the owner's wife | high |
| 428 | Verses and names couldn't be pressed on a person's page, in Easton's and other dictionaries | the owner's wife | high |
| 429 | A verse pressed took you to the whole chapter, and away from what you were reading | the owner's wife | high |
| 430 | Tab didn't get past the verses of a chapter | can't see | high |
| 431 | After the welcome, the keyboard was nowhere | can't see | medium |
| 432 | The little friend stood on the button you wanted | newcomer | medium |
| 433 | A passage picker's book was read out as three pieces | can't see | low |
| 434 | The children's voice said a page was open after you'd left it | test user | low |
| 435 | Search offered “G26” as an example, with no word of what it is | newcomer | medium |
| 436 | The years on Today and those on the timeline looked like two dates for the Patriarchs | history teacher | low |
| 437 | A person's page began with labels, not with who they were | newcomer, pastor | medium |
| 438 | An article opened with its first paragraph selected | the pictures of every screen | low |
| 439 | Verses named in your own notes couldn't be pressed on the Notes page | the pictures of every screen | high |
| 440 | Your note beside the cross-reference drawings showed its * and # marks | found beside 439 | low |
| 441 | Zoom out and Zoom in on the verse map didn't say what they were | the tooltip test | low |
| 442 | A note of your own was headed “Questions for Sunday.md” | the pictures of every screen | low |
| 443 | Nothing took you back to your chapter from another page | the owner's wife | high |
| 444 | The bin took a bookmark and its tags at once, with no way back | review of every screen | high |
| 445 | Browse opened empty, with a button to press before anything showed | review of every screen | medium |
| 446 | A devotional with nothing for the day said “No entry for this key.” | review of every screen | medium |
| 447 | A footnote opened from the verse's menu left the whole verse selected in blue | the pictures of every screen | low |
| 448 | About a father: two blue buttons said the same, and not whose article each was | owner | low |
| 449 | In Spanish the verse map took over a minute, and looked empty | the pictures of every screen | high |
| 450 | Map began at Abraham whatever you were reading | owner | medium |
| 451 | Judah was “here” on Today wherever Jews or Judaea are named | found while building “Who’s here” | medium |
| 452 | The same help on every drawing, telling people to drag, zoom or pick verses where nothing does | owner | high |
| 453 | No way from a drawing back to the page of all of them but the dropdown | owner | medium |
| 454 | Zoom did nothing on Rivers, and its buttons were there | found beside 452 | low |
| 455 | “1 step” written over a verse’s name on Ripples | the pictures of every screen | low |
| 456 | Verse map, in columns: “Acts” and “Letters” ran together, and short books’ names stuck out at the top | owner | low |
| 457 | Empty space before God on the family tree | owner | low |
| 458 | A word searched before the cross-references had loaded showed no lines | the pictures of every screen | medium |
| 459 | Just Reading hid most of the sidebar: nothing is hidden from people; the welcome offers a tour instead | owner | high |
| 460 | A step of Guide Me low on the page ran off the window's edge | the pictures of every screen | medium |
| 461 | With a verse picked, another drawing's panel opened on the pick, not on what the drawing is | found while building the new drawings | low |
| 462 | Judah still counted on verses that say “Jews” or “David” | found while building “Who’s with Whom” | medium |

## Open

| Bug | Found by | Where it stands |
|---|---|---|
| After a while the window's X and minimise do nothing, while the rest works (0.20.0) | owner | not repeated here; bug 187 would look like this, and every walk now ends by pressing X. His log will tell |
| "Next" in Guide Me needed two clicks | users, once | the test's own mouse, not the app |
| Four or five versions side by side are slow to open on an old computer | student | measured, not yet made faster |
| Church history on Today is in English in Spanish | history teacher | its texts aren't translated |
| The shortcuts list is read out with its hints twice | can't see | GTK's own window; libadwaita 1.8 has one of its own |
