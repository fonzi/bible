# Reading aloud, and Orca

What we looked at for 0.26, what we found, and what was decided. The owner,
30 December 2026: "the audio read/orca can get really messy".

**The question.** When the app reads a chapter (your computer's voice, or a
recording) and a screen reader is running too, who speaks, and can you always
tell what's happening and stop it?

**How.** The module read through against that question, a bug hunt on it alone,
and simulated users who can't see, driving the app by keyboard and listening
to what the screen reader is given. No real person who uses Orca has tried it.
Two or three would teach more than all of this: ask on the Orca list before
calling it done.

## What people come for

| | wants | what gets in the way |
|---|---|---|
| Reads with Orca all day | the chapter without pressing Down on each verse, in her own voice and speed | two voices at once; the app repeating what Orca said |
| Dyslexic, or tired | to follow the text with the voice | the page not keeping up; a voice picked for the wrong language |
| Cooking, driving | a recording, on to the next chapter by itself | not knowing which reader Play will use |

## Found, worst first

| | what | now |
|---|---|---|
| Critical | Orca saying a button's name ended the verse being read, which never came back | the verse begins again after it |
| Critical | A note typed while it read was saved on the verse being read | saved on the verse it was begun on |
| High | Stop stopped every program's speech, Orca's too | only the Bible's own |
| High | Listen from the keyboard opened the player and said nothing | the keyboard goes to Play |
| High | The verse on the page was announced as well as read | not while it reads |
| High | Voices listed many times over, one per engine | once each, your languages first |
| Moderate | A recording and the voice could play together | one thing at a time, and the media keys are for it |
| Moderate | Home and End landed on a heading, silently | the first verse and the last |
| Moderate | "Follow my reading" did nothing people could describe | removed |
| Low | On opening, "Go to a passage" reads out every book | open |
| Low | Each key's hint is said each time it's in the list of shortcuts | open |

## Rules that came out of it

1. **Orca wins.** When both want to speak, the app waits, then says its verse
   again from the start.
2. **Never say what's being read.** What's on the page is heard already.
3. **A key is finished when it's heard.** Each new key gets a test of where the
   keyboard lands, and what's there has a name.
4. **One player.** Whatever sounds, the bar at the bottom shows it, with the
   same Pause.
5. **Say which voice, and say when it fails**, in the bar, not in a message
   that's gone in a moment.

## Next

- Try it with people who use Orca. Tasks: hear John 3 from verse 16; stop it;
  make a note on what you heard; hear the next chapter in a recording.
- Let the app take Orca's own rate and voice, if Orca will say what they are.
