# Cognitive accessibility review

A review of the app against the eight objectives of the W3C's
[Making Content Usable for People with Cognitive and Learning Disabilities](https://www.w3.org/TR/coga-usable/)
(COGA), with ADHD particularly in mind: attention, distraction, working
memory and recovering from slips.

Done in December 2026 (0.19 work) by reading the code and looking at the
running app at 1280 px. It has not been tested with people; where a finding
is a judgement, it says so. Findings are numbered for the fixes that follow.

## Already in place

- **Where you are and how you got there:** the reading trail lists the
  passages opened this session and goes back to any of them (Objectives 2, 6).
- **Nothing to remember:** passage suggestions as you type, books then words
  from the Bible itself; no sign-in anywhere (Objective 6).
- **Saving without asking:** notes save as you type and say so ("Editing…",
  "Saved"), so nothing is lost to a forgotten button (Objective 4).
- **One notice at a time, dismissed for good:** the "demanding drawing"
  notice and feature tips are dismissed once and stay gone (Objective 5).
- **Opt in, not out:** the startup hymn is off unless chosen (Objective 5).
- **Not by colour alone:** distance colours read by lightness; highlight and
  theme colours stay apart for every kind of colour blindness; a searched
  word in a verse is bold and underlined (Objectives 3, 8).
- **Help where it's needed:** the cross-reference page's help panel explains
  each view and order; a keyboard shortcuts window (Objective 7).
- **Text size** in Preferences; the side panel stays on the verse you pick
  (Objective 8).

## Findings

### Objective 1: help users understand what things are and how to use them

1. **Icon-only switches need a hover to explain themselves.** The reader's
   panel switches and the cross-reference zoom buttons are icons with
   tooltips. Icons only was a deliberate choice (GNOME's own apps do the
   same), but a tooltip needs a pointer to rest on it, which is hard to
   discover and to hold while distracted. *Judgement.* Proposal: keep the
   icons, and add a Preferences switch, "Show labels beside icons", off by
   default.

### Objective 2: help users find what they need

2. **The cross-reference header is crowded.** View, order, three zoom
   buttons, Themes and Help sit in one row (seven controls), with the
   version menu on the left. Proposal: fold the three zoom buttons into one
   zoom menu, or move them onto the drawing's corner, where they act.

### Objective 3: use clear and understandable content

3. **A symbol stands in for words.** The legend reads "Colour = distance
   between the two passages". Proposal: "Colour shows how far apart the two
   passages are".
4. **A status line packs three facts with a middle dot and brackets:**
   "343,609 cross-references from OpenBible.info, built in (KJV has none of
   its own) · click a chapter to see its links". Proposal: two short
   sentences, the instruction first: "Click a chapter to see its links.
   343,609 cross-references, from OpenBible.info."
5. **Long help paragraphs.** Some view descriptions in the help panel run
   to three or four clauses (Ripples especially). Proposal: one sentence
   for what it shows, one for what to do.

### Objective 4: help users avoid mistakes and know how to correct them

6. **Removing a bookmark can't be undone.** The bin button removes it at
   once, with its tags. Proposal: a toast, "Bookmark removed", with Undo.
7. **Clearing the trail can't be undone.** One click loses the whole
   session's path. Proposal: the same toast with Undo.
8. **Removing a highlight can't be undone.** Proposal: the same.

### Objective 5: help users focus

9. **Animations ignore the system's "Reduce animation".** The loading cross
   and the splash animate on every frame whatever the setting
   (`gtk-enable-animations`). Moving things in the corner of the eye pull
   attention away. Proposal: when animations are off, the loader shows a
   still cross and the splash a still picture.

### Objective 6: ensure processes do not rely on memory

No findings: no sign-in, references are suggested, the trail remembers.

### Objective 7: provide help and support

10. **Help lives on one page.** The cross-reference page has a help panel;
    the reader, the verse map and word study have none, beyond tooltips.
    Proposal: a short "How to use it" section in each page's ⋮ menu, in
    the same words as the cross-reference help. *Judgement:* keep it short,
    or it becomes the long text Objective 3 warns against.

### Objective 8: support adaptation and personalisation

11. **No way to calm the page down.** Everything shows at once by default.
    Proposal, *judgement:* a "Focus" switch in the reader's ⋮ menu that
    hides the trail, the panel and the header's extras until switched off,
    leaving the text alone.
12. **Line spacing can't be changed**, only text size. Proposal: a line
    spacing setting next to Text size (Normal, Relaxed, Loose).

## Order of fixes

The ones that stop a slip costing work first (6, 7, 8), then the moving
things (9), then the words (3, 4, 5), then the rest, which need a decision
first (1, 2, 10, 11, 12).
