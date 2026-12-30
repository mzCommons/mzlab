# Writing public text without the marks of AI prose

One list for every text a user reads: `docs/manual`, `docs/users`, README, public pages, forms, release notes, PR bodies and the strings of the program. Sources, read on 23 Dec 2026: Wikipedia "Signs of AI writing", the `humanizer` skill (github.com/blader/humanizer), and two papers on defensive writing (arXiv 2610.11355 and 2610.36717). Read the Wikipedia page again before a large text, because the signs change with the models.

## The rules
1. **No defensive caveats.** Delete a sentence that only protects the author. See the next section.
2. **Say it once.** A limit goes where the reader acts on it, and in `docs/manual/about/limits.md`. Other pages link to it.
3. **No "not X, but Y"** when nobody said X. Also "rather than", "not just" and "is X, never Y". Write Y.
4. **No list of three for the sound.** List as many items as there are.
5. **No comment tail**: ", highlighting…", ", ensuring…", ", reflecting…". Give the fact or stop.
6. **No praise and no weight**: professional, robust, seamless, powerful, crucial, pivotal, comprehensive, intricate, meticulous, vibrant, valuable. Give the number or the function. The same for the verbs delve, showcase, foster, bolster, garner, underscore, highlight, enhance, align with, and for the nouns landscape, tapestry, testament, interplay.
7. **Is and has**, not "serves as", "offers", "features", "represents".
8. **One name for one thing.** Do not change the word for variety.
9. **Spell out an abbreviation** the first time on a page: "quality assurance and quality control (QA/QC)".
10. **Plain form**: sentence case in headings, bold only for the name of a control, no em dash for effect, no emoji.
11. **No chatbot leftovers**: "I hope this helps", "Let's dive in", "It is important to note", "In summary", "Despite these challenges", empty placeholders, links you did not open.
12. **Name the source.** "Experts argue" and "several studies" need a reference, or they go.
13. **On screens, plots and results speak.** Neutral noun titles (no question, no story); no sentence saying what the plot shows, no instruction the control already gives, no verdict adjective. Keep a warning that changes how a number is read, in its shortest form.

## Defensive caveats
The usual names are hedging and defensive writing. The writer adds a doubt nobody raised, so that nobody can blame the text. The reader learns nothing to do.

Ask one question: does this sentence change what the reader does?
- **No**: delete it.
- **Yes**: keep it and make it concrete. Say when it happens, what goes wrong and what to do.

| Defensive | Write |
|---|---|
| Unit resolution gives proposals only. | At unit resolution, different compounds can have the same m/z. Confirm the name with a standard. |
| A match is a candidate, not an identification. | Delete it, or: An isomer can have the same score. Compare the retention time with a standard. |
| The decision is yours. / It leaves the verdict to you. | Delete it. |
| Its results are still being validated: check them. | Link to what was tested (`docs/users/validation.md`). |
| Reading a file is not proof that every number is right. | Name the files that nobody compared, and what to compare. |
| Best-effort support, no guaranteed response time. | A reply can take a few weeks. (Once, on the support page.) |

Never delete these: a limit of the method, a case where a number is wrong, a loss of data, privacy and safety warnings, license and legal terms. A shorter text must keep every true fact that the reader needs.

## Check before a push
`python3 tools/controlla.py` does not read style. Search the changed files for these words, then read three paragraphs aloud.

```
grep -nEi "not an? (identification|verdict|proof)|is yours|up to you|only a (clue|hint)|still being validated|best.effort|not just|rather than|important to note|serves as|robust|seamless|crucial|—" FILES
```
One hit proves nothing. Many hits on one page mean that the page needs work.
