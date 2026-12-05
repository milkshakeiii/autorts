# Auto-RTS: design

Only Henry's decisions go here, in his words where possible, with the date. Claude's questions sit under *Open questions* until Henry answers them; nothing Claude suggests is a decision.

## Decided

**2026-12-04**
- Working title: "auto-RTS".
- "It's like an autobattler, but instead of just building a single combat force, you build an RTS faction like the ones in Warcraft and Starcraft."
- Art needs designing. Leaning towards Brood War style pixel art.
- Music and theme: inspired by Henry's *Many Worlds* compilation album.
- Not an automated design task: Henry and Claude design it together.
- It lives in this repository, not in naibihpma-arcade: Brood War graphics differ from that repo's DOS rules.
- Some of Henry's other projects have had less human attention, so things are taken from them only with careful human scrutiny.
- "I want the main thinking and time to be spent in a Unreal blueprints-type modular drag and drop screen where you build a whole RTS faction: units, buildings, and abilities." (His answer to whether you choose a faction's roster, its plan for the match, or both.)
- The faction plays its matches itself: "I'm hoping to use algorithms like the top BW automatic players to have the team play itself intelligently."
- "That's the part that I'll use AI assistance for — not the game design, but for the general RTS player, which is a more well defined success condition. (Beat a reference bot, then a better reference bot, and so on, and make it work with multiple input teams)"
- To experiment with, to make the battles themselves more fun: the players decide the build order during the battle by doing just that part of the RTS controls. "They place buildings and queue units, but the units are controlled by the AI."
- "I believe units, buildings, and abilities are the right things to be the rectangles on the blueprint screen. In fact abilities may not need to be their own top level rectangles. They can go inside units and buildings, probably."
- Wires between rectangles mean all of these: this building trains that unit; this worker builds that building; that building is required before this one; this unit turns into that one. "Also, from like a 'raise dead' ability to the skeletons it summons, for example."
- "There will be a points budget. Both variety and raw power need to factor in to the ultimate point value of a team."
- "I think it should be something like a unit's max points are based on how difficult it is to build that unit (which itself breaks down into multiple factors). But adding multiple units doesn't just count the value against the team value."
- How to calculate team value was brainstormed ([`team-value-brainstorm.md`](team-value-brainstorm.md)). Henry's first idea: "we could run a series of invisible test games to automatically valuate a team."
- Chosen: a formula caps each unit while you edit (a unit's cap comes from how hard it is to build), and coverage fights against reference threats set the team's points. "That seems to make sense because there's still strategy to it. If you leave holes in units that defeat you, you get to spend more points to make other units stronger, which might give you an advantage in a real game."
- "We'd want to show people a scorecard for the reference battle and let them check it at any time."
- Exact rules: Claude's draft 1 is in [`team-value-rules.md`](team-value-rules.md), waiting for Henry's review.
- Of the draft rules, the difficulty formula, strength, the cap and the reference library "make sense".
- "The difficulty of building the counter should play into the score for the fight": the reference fights match sides by difficulty.

## Open questions

Asked one at a time.

- By "the price of answers", do you mean the cost of each answering unit (already in the fights, since sides are matched by difficulty), or the cost of unlocking the answer at all: the prerequisite buildings and the time before you can build the first one, which the fights don't see?

Still to ask later:
- Weight the reference threats by kind, with fixed weights, so the number of threats doesn't set how much each one counts? (See the review notes in [`team-value-rules.md`](team-value-rules.md).)
- Inside a unit rectangle, what do you set? Do you type numbers freely (health, damage, range, speed), pick from a menu of parts (a weapon, an armor type, a way of moving), or a mix?
