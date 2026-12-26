Auto-RTS playtest build
=======================

To play: double-click autorts.exe.

Windows may say "Windows protected your PC", because the program isn't signed.
Click "More info", then "Run anyway".

The game opens fullscreen on the start screen. It has four modes:

  Campaign      one team, level by level
  Card draft    pick a deck, card by card, then play one battle with it
  Sockets       fill in a template, then play your team
  Free design   design a team of any shape, then play it

Under them is Test Match, which is for testing only: Terran and Zerg aren't
part of the game. You choose which to play, which to play against, and the
map. Which corner you start in is left to chance (but in the campaign).

In a match
----------

You place buildings, queue units and research, and choose what workers gather.
Units are drawn as the sprite their faction picked for them (fliers in their
flying forms), in their side's team color, and buildings as pictures. A
unit's circle, how much room it takes up, comes from its sprite.
The maps are drawn on a moon, a prehistoric earth, a cave or an arena, each map
with its own. (A test match can be on any of them, or on plain tiles.)
Matter patches are crystal outcrops. Energy nodes are still green blocks.
The bot runs your units: they defend, gather into an army, and attack when
they reckon they'd win. In a fight they back away between shots from
anything with less reach, shoot what their weapons hurt most, and step out
badly hurt if they mend fast; a few fast ones go for the enemy's workers
when the enemy's army is away from them. Any unit's Scout button sends it out to look at the
enemy and stay out watching, keeping clear of what could catch it.

Keys: the arrow keys, W A S D, or the screen's edges scroll; click the minimap
to jump. Every button has a letter key. Space pauses, - and + change speed, Tab
shows the enemy units you've seen, F11 switches between fullscreen and a window
(on a Mac, Control-Cmd-F).
Esc cancels; with nothing to cancel, Esc twice (or Leave twice) ends the match.

Selecting: Shift-click adds or removes. A double click (or Ctrl-click) selects
every building of that kind, or every unit of that kind on screen. A box with
none of your units in it selects your buildings, and with none of those
either, the enemy units in it. With one unit selected, yours or the enemy's,
the panel shows its numbers (speed, sight, defenses, attacks), with research
counted. With several things selected, the panel lists each kind: click one
to keep only those, Shift-click to drop them. Orders for several buildings go
to the least busy one.

Control groups: Ctrl+digit sets, Shift+digit adds, the digit selects, and the
digit twice moves the camera there.

A building's Automate button hands it to the bot, which then chooses what it
makes. "AUTO" marks it on the map; Stop Automating takes it back.

After each test match there's a short notes screen: how much fun it was, 1 to
5, and anything you want to say.

Sockets
-------

You fill in a team on a template. Its units and buildings are rectangles;
click one to see all its numbers in the panel on the right.

Until you've saved a team here, the
screen opens on a small empty base, a set of rectangles named only for their
shape ("Hall", "Worker", "Production 1", "Unit 2", "Research 1"). Each
rectangle is a socket: what it
is (unit, building or research), its wires, and how many start in play are
fixed, and each has a most it can be worth in points (shown as "8/25", with
a bar). An empty socket isn't in the team. Click one marked + (green), then
Fill in: a plain unit or building goes in, and you make it what you want:
stats, attacks, abilities, movement, sprite, cost, name. Start with what
starts in play, the hall and the worker; a socket whose wires need another
filled first says which. Empty it to take it out again. Dragging a number
stops at the socket's maximum; a lower cost leaves less room, a higher one
more. With nothing selected, the panel shows how full every socket is.
What starts in play (the hall, the workers) also counts its starting copies
in its socket: a tenth of each one's strength, however much it costs. And
nothing that starts in play may fight much: at most 15 combat points, about
a worker's.

Open... lists the bases, with how many sockets each has: two small ones to
start with (One gate, about 11 sockets, and Two techs, 10), then four full
teams' worth (Add-ons, One hall, Three gates, Tiered hall, 40 to 50). Then
each one's example, filled in from the real team whose shape it has: the
openings of Brood War's Terran (up to the Academy) and Zerg (up to the
Hydralisk Den), then Brood War's Terran, Zerg and Protoss, and Warcraft
III's Humans. An example's sockets each say what they were in the real game.

Colors: the squares at the top right of the canvas pick the team color, and
a unit's panel has its two skins beside a preview: its sprite, in those
colors. SPRITE (under SIGHT) picks which beetle it is, and its circle (how
much room it takes up) and attack timing come with it. In a match, your units are drawn so.

Free design (under development)
-------------------------------

The same screen, with nothing fixed: you add, remove and wire anything. Open...
has a new team (a main building and a worker), copies of the two test factions
to change, and the teams you've saved here.

- Drag a number left or right to change it, or click it to type one. Hold
  Shift while dragging for smaller steps.
- Drag from a rectangle's green dot to another rectangle to wire them. What
  a wire means comes from its ends: a building to a unit trains it, a unit to
  a building builds it, a building to a building is required first, a unit to
  a unit turns into it, and a research line to a unit improves it. Click a
  wire to select it; click a building-to-unit wire again to switch it between
  "trains" and "required first", and a building-to-building wire between
  "required first" and "upgrades into".
- Upgrades: "+ Upgrade" on a building adds one it can become (a copy with
  more health, to change as you like), wired in white. In a match, the
  building's Upgrade button turns it into that one where it stands. It keeps
  everything it could train and research, counts as what it was for whatever
  requires that, and makes nothing else while upgrading. The upgrade costs
  what the new building costs and takes its build time. Its size and
  placement are the building's it comes from.
- The panel lists what the selected rectangle is wired to, said from its
  side ("trains Worker", "built by Worker"). Click a name there to go to it,
  or its X to cut that wire. Fields that don't apply aren't shown, and what
  depends on a field follows it, so nothing you set there can be invalid.
  A melee attack's range is fixed: every melee attack reaches 0.5 tiles,
  and range research doesn't lengthen it.
- Delete (or Backspace) removes what's selected. Dragging empty space, the
  arrow keys or W A S D move the canvas; the mouse wheel scrolls the panel.
- Each rectangle shows its points, and the team cost is along the top. Costs
  never go below their minimums: drag one lower and it stops there, and when
  a change raises a minimum (more health, say), the cost rises with it. Red
  means a rule is broken that can't be fixed that way; you can still play.

In both Sockets and Free design:

- Play saves the team and starts a match with it against the bot, which plays
  one of the test factions ("Vs test Zerg" or "Vs test Terran" picks which).
  When the match ends, you're back on the screen.
- Teams are saved in the "factions" folder next to autorts.exe. Each mode's
  Open... lists only its own. Ctrl+Z undoes, Ctrl+Y redoes, and Ctrl+S saves.

Every match but the campaign's levels is saved in the "replays" folder next to
autorts.exe:
  match-001.replay       the replay
  match-001.notes.txt    your notes on it, after a test match
To watch a replay, drag the .replay file onto autorts.exe.

If the game ever crashes, what happened is written to replays\crash.txt.
