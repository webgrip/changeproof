# What makes a change film clear

**Verdict:** a reviewer understands a change film when it opens on the problem, keeps the acceptance
criteria in view the whole time, shows the old code only at the moment it fails, shows the new code one
step at a time with the cursor and a caption, and ends each part on the value that proves it. Waiting is
cut or sped up and labelled; reading never is. About 30 seconds is enough for two criteria.

## Why we looked

The owner watched changeproof's film of [unfold#826](https://github.com/unfold-hq/unfold/pull/826) (78
seconds, two criteria) and found it far too long, unclear about what happens on screen, unclear about why
the result is good, and silent about the acceptance criteria, the ticket and its context. The film then
played every test in full on both sides, loading screens and a four-second timeout included, inside a
frame with a bar, followed by cards for the screens, the code and the result.

## What was read

Twelve published agent skills for demo and pull request videos were read in full, plus the video skill
that Playwright ships with `playwright-core` (`lib/tools/skills/playwright-cli/references/video-recording.md`
and `pr-attachments.md`, version 1.66.1):

| Skill | Strongest idea for us |
| --- | --- |
| [windmill demo-video](https://github.com/windmill-labs/windmill/pull/12630) | cut the pre-roll; shrink idle stretches measured from pixel change and say "N s later"; a ring on the target before the click; captions in their own band, one sentence, at least 1.5 s or words ÷ 2.7 |
| [agent-of-empires record-pr-demo](https://github.com/agent-of-empires/agent-of-empires/pull/6027) | the pointer glides to its target before acting; caption the value observed; contact sheets checked against the captions |
| [SuperAgent pr-demo-video](https://github.com/SkillfulAgents/SuperAgent/pull/965) | name what the reviewer should notice; under 60 s; hold the final state |
| [renuo record-demo](https://github.com/renuo/record-demo-agent-skill) | padding and a 2× speed-up, which also speeds the text up: what not to do |
| [amahpour demo-video-skills](https://github.com/amahpour/demo-video-skills) | 20–45 s; speed up the waiting, not the reading, and label it; captions of six words or fewer; crop to the smallest 16:9 box around the action |
| [EveryInc product-launch-video](https://github.com/EveryInc/product-launch-video) | lead with the viewer's problem; the before lands first and briefly; critics on a sheet of stills |
| [Afnanksalal product-demo-video](https://github.com/Afnanksalal/product-demo-video-skill) | current state, action, visible result, evidence; caption timed to the result; reject a first frame that loads |
| [aaitor skill-video-studio](https://github.com/aaitor/skill-video-studio) | one chapter per claim with an outcome title; a fake cursor with a click ripple |
| [eust-w video-production-skills](https://github.com/eust-w/video-production-skills) | the acceptance criteria tick in; a persistent rail shows where the viewer is; a callout names what the screen proves; disclose speed changes |
| [Otitodev product-demo-video](https://github.com/Otitodev/product-demo-video-skill) | a wide view first, then push in; keep the camera still while the viewer reads |
| [PavanPatel007 product-demo-video](https://github.com/PavanPatel007/product-demo-video-skill) | hook in two seconds; no hold over one second without a reason; never carry meaning by colour alone; a frame audit |
| [realruian product-demo-video](https://github.com/realruian/product-demo-video) | zoom the frame, never the image |

Playwright 1.59 added annotations to its recordings (`video.show.actions` in the test config, and
`page.screencast.showActions`): a cursor that travels to each action (from 1.63), a mark at the click
point and a box around the target. Because changeproof wraps the project's config, every project's tests
get them without a change.

## What we take

1. **Open on the problem in one sentence**, from the ticket or the merge request, within two seconds.
2. **A rail with the ticket and its criteria** stays on screen. Each criterion is open, shown or failed,
   in words and a mark, never by colour alone.
3. **One chapter per criterion.** The old code appears only where it fails, and only when that failure
   was not shown already: the step before it, the failing step, then the failure in words. The new code
   plays its steps with a caption each and ends on the step that proves it, in green.
4. **Time follows the reader.** A step stays as long as its caption needs (at least 1.5 seconds, or its
   words at 2.7 a second) and never much longer: waiting is sped up and labelled, a timeout becomes
   "waited 4 s", loading before the first step is cut.
5. **The cursor, the click point and a zoom** on the part of the screen that changes.
6. **The verdict in words**: what was expected and what the old screen had, from Playwright's own error.
7. **Gates and a sheet of stills**: the film says its length, every beat is a still on one sheet, and a
   film over a minute is reported.

What we leave: music, voice, motion design, marketing pacing. The film is evidence and stays
deterministic: it never invents a frame, and every sped-up stretch says so.
