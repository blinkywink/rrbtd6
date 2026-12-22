# Controller support: research and design

Status: design (2026-12-22). Build progress is in "Build plan" at the end. Nobody has held a real controller to any
of this yet: the timings below are worked out on paper, not measured.

The scheme in one paragraph: the **left stick moves the cursor**, everywhere. The **right stick hops** from tower to
tower. The **D-pad acts on what's selected**: up, right and down buy the top, middle and bottom path. **RB** opens a
tower wheel, **RT** turns the other buttons into abilities 1 to 12, and the cursor stays free the whole time. In menus the
D-pad jumps the cursor from button to button. It's our own scheme, listed in [DEVIATIONS.md](../DEVIATIONS.md).

Button names here are Xbox ones. A is the bottom face button on every pad, B the right one, X the left one, Y the top one.

## 1. What a player does

Often: how many times in a normal match. Urgent: whether a second matters while bloons are on the track. Precise:
how exactly it has to be aimed (a map is about 300 units wide, a small tower about 12).

| Action | Mouse and keyboard today | Often | Urgent | Precise |
|---|---|---|---|---|
| Move the cursor (also collects bananas, and steers Dartlings and Aces that follow it) | mouse | always | high | medium |
| Take a tower from the shop | click or drag a tile, or its hotkey | 10 to 40 | medium | low |
| Place it in the open | click | 10 to 40 | medium | medium |
| Place it in a tight gap | click, nudge | 2 to 10 | low | very high |
| Take the hero | tile or U | 1 | low | low |
| Select a tower | click within its radius + 4 units | 30 to 100 | medium | high in a crowd |
| Buy an upgrade | click, or `,` `.` `/` | 40 to 120 | medium | none |
| Change targeting | click the arrows, or Tab | 5 to 20 | medium | none |
| Fire an ability (1 to 12) | click its icon, or 1 to 0, - and = | 0 to 200 | **very high** | none |
| Aim an ability at a tower or a spot | then click the map | 0 to 30 | **very high** | medium |
| Set a target point, patrol points, move a beast, merge beasts, link a farm | button, then click the map | 0 to 10 | medium | medium |
| Tower extras: camo priority, reverse, submerge, hand, stance, collect or deposit a bank, light upgrade | small buttons in the tower panel | 0 to 20 | low | none |
| Sell | click or Backspace | 0 to 10 | medium | none |
| Start the round, fast forward | Go button or Space | 1 to 80 | medium | none |
| Use a Power, or a Geraldo item | open the menu, pick, click the map | 0 to 10 | medium | medium |
| Remove an obstacle, use a map machine, tap a map prop | click it, then its button | 0 to 5 | low | medium |
| Pause | Escape or the gear | few | medium | none |
| See the upgrade tree, name a monkey, temple and Paragon popups | clicks (typing for names) | few | low | low |
| Co-op: send or ask for cash, emotes, remove a player | small HUD buttons | 0 to 20 | medium | low |
| Sandbox: send bloons, set cash and lives, clear | bloon menu, typing | sandbox only | low | low |
| Mod buttons, mod map picks | clicks | depends | depends | medium |
| Menus: press, go back, scroll, turn a page, drag a slider, type | clicks, wheel, arrows, Escape | always | none | low |

**Screens.** Title; main menu; map select; difficulty; modes; heroes; monkeys and upgrades; settings, hotkeys,
accessibility (Advanced), extras, language; profile, knowledge, powers, store, trophy store, jukebox, mailbox; social, co-op
lobby, join; challenge / custom rules editor, map picker, presets; Mod Manager, mod browser, Mod Editor; the match with its
HUD, tower panel, Powers, Geraldo's shop, sandbox menu, removable and machine popups, name popup, temple popup, co-op
panel, mod panels; pause, upgrades, victory, defeat, Paragon, level up, co-op victory and defeat; and the popups over all of
them (saves, links, rejoin, welcome, mod warnings).

**Every map command** is one of `rrbtd6_coop::Action` (coop/src/match_flow.rs). The game already makes them from two
sources only: a click at a point, and a named hotkey (`Keybinds::pressed`). So a controller that makes clicks and hotkeys
can reach everything and can't make a command that a mouse and keyboard couldn't.

## 2. How it's really played, and what that asks of a controller

- **Early game** is placing quickly on little cash: take, move, place, upgrade, again. Going back to the shop each time is
  the slow part, not the placing.
- **Tight spots** decide runs on hard maps. The mouse player nudges by a few pixels. A stick can't do that reliably, so it
  needs steps and a pull toward the nearest spot that works.
- **Crowds.** Late bases pack 20 or more towers around a few Villages and Alchemists. `tower_at` takes the first tower whose
  circle holds the click, so overlapping circles need a way to walk through them.
- **Between rounds** a player goes round the base buying upgrades: select, buy, buy, next. That's the longest stretch of
  repeated work in the game.
- **Late rounds** are abilities: three to eight within a few seconds, while watching the track and often while holding the
  cursor somewhere (a Dartling or an Ace following it).
- **Mistakes that hurt:** selling the wrong tower, leaving the match, buying the wrong path. None of them has an undo.

## 3. How others solved it

**BTD6 on consoles** ([Blooncyclopedia](https://www.bloonswiki.com/Bloons_TD_6_(console))). The left stick is a free cursor,
the right stick scrolls the side panel, L2 slows the cursor and L3 selects the last tower placed. Selecting a tower hides
the cursor and shows a ring: left, up and right buy the paths, down opens the rest. There are ten ability hotkeys, two on
face buttons and eight on trigger + face button. Three costs are written down there:

- hotkeys can't be fired while the free cursor is out;
- the shop panel lies over the map, so nothing under it can be selected until it's hidden;
- the cursor's speed is tied to the frame rate, so it "will lag if the game itself is lagging". That's late rounds.

On the Switch there is no right stick scrolling either. What works: a slow trigger, a jump to the last tower, and paths on
the D-pad. On Steam, players have been asking for controller support since at least 2022
([1](https://steamcommunity.com/app/960090/discussions/0/3371531430942304903/),
[2](https://steamcommunity.com/app/960090/discussions/0/6163789298342900623/),
[3](https://steamcommunity.com/app/960090/discussions/0/4299320559090687684)); the PC version is rated Playable on the Deck
with one input complaint, that text fields don't open a keyboard by themselves
([sdverified](https://sdverified.com/game/bloons-td-6/)). I looked for longer player reviews of the console controls and
found none worth citing, so the complaints above are the wiki's, not a survey.

**Other games**

| Game | What it does | What we take |
|---|---|---|
| [Factorio](https://factorio.com/blog/post/fff-370) | 146 actions on 16 buttons: a radial opened by holding a bumper, and a stick that walks the ordinary mouse layouts by the widgets' boxes. "Make sure the most common tasks are fast" | hold a bumper for a wheel; walk the existing screens instead of redrawing them |
| Factorio on a [Deck](https://www.gamingonlinux.com/2023/06/factorio-adds-controller-support-in-experimental-update/comment_id=245374) | picking one of several neighbouring buildings is awkward; players switch to a pointer for it | hopping needs a second way through a crowd |
| [RimWorld console](https://www.dualshockers.com/bringing-rimworld-from-pc-to-console-interview/) | no dragging a cursor; nothing is more than three presses away | three presses as the limit for anything used in a round |
| [Destiny](https://gamedeveloper.com/design/what-to-steal-from-destiny-s-ui) | a free cursor that slows over buttons and picks the nearest one | slow down over targets |
| [Study of those cursors](https://uxdesign.cc/game-ux-the-cursor-that-wasnt-supposed-to-be-there-f9369dafc451) | copies without the slowing and pull land beside the target; pressing A nudges the stick and causes about 30% of wrong picks; tiring with tremors or drift | hold the cursor still while A goes down; D-pad as a full alternative |
| [Crusader Kings III](https://wccftech.com/crusader-kings-iii-console-ps5-xbox-series-x-impressions/) | radials on held triggers, praised; reading tooltips with a stick, not | wheels for choosing, not for reading |
| [Kingdom Rush Frontiers](https://playday.one/2023/03/29/review-kingdom-rush-frontiers/) | the stick jumps between towers, the D-pad fires abilities; the reviewer wants to swap them | remapping, and hopping on its own stick |
| [Halo Wars](https://www.halopedia.org/HW:Control_schemes) | a trigger changes cursor speed, the D-pad jumps to places | same |
| [Two Point Hospital](https://www.windowscentral.com/two-point-hospital-xbox-one-review) | large on-screen cues until it's second nature | button hints on by default |

**Measurements**

- A thumbstick points at 1.5 to 2.4 bits per second, a mouse at 3.8 to 4.7
  ([MacKenzie](https://www.yorku.ca/mack/gi2009.html), [CHI 2017](https://www.csit.carleton.ca/~rteather/pdfs/CHI2017_fitts_game_controllers.pdf)).
  Every trip of the cursor we save is worth about two of the mouse's.
- Pie menus beat lists on time and errors, since every choice is close and large
  ([Callahan and others](https://sites.umiacs.umd.edu/node/16962)).
- Dead zones: scaled and radial, about 0.1 to 0.25 depending on wear
  ([Doing Thumbstick Dead Zones Right](https://www.gamedeveloper.com/disciplines/doing-thumbstick-dead-zones-right)).

**Guidance**

- Steam Deck ([compatibility](https://partner.steamgames.com/doc/steamhardware/compat),
  [recommendations](https://partner.steamgames.com/doc/steamhardware/recommendations?language=english)): all content on the
  default layout, no setting to turn on, controller labels only, letters at least 9 px high at 1280x800 (12 better), own text
  entry or the system keyboard, mouse and pad at once, and back to mouse labels only on a mouse click.
- Xbox Accessibility Guideline 107 ([input](https://learn.microsoft.com/en-us/gaming/accessibility/xbox-accessibility-guidelines/107)):
  remap everything inside the game by action, labels follow the remap, menus work with single presses and with digital input
  alone, holds and two-button presses have an alternative, no need for two sticks, each stick's sensitivity adjustable by at
  least 50% either way.

## 4. Options and choices

**Placing towers**

| Option | For | Against |
|---|---|---|
| Free cursor | any spot, works on every map | slow to aim; tight gaps take 3 s or more |
| Grid | quick, digital | maps have no grid; good spots fall between cells |
| Steps only | exact | far too slow for distance |
| **Free cursor, fine stick, steps, and a pull to the nearest valid spot** | fast far away, exact close by | more to explain |

Chosen: the mix. Left stick for distance, right stick a quarter as fast while a tower is in hand, D-pad in steps of half a
unit. When the left stick is let go on a spot that doesn't fit, the cursor glides to the nearest one that does (within 12
units, can be turned off). It never places by itself, and it moves only the cursor, so the command is an ordinary placement.

**Selecting towers**

| Option | For | Against |
|---|---|---|
| Cursor only | reaches everything | 1.1 s a hop, misses in crowds |
| Hop to the nearest in a direction | 0.3 s | can skip one that's hidden behind another |
| Cycle through all | reaches everything | 20 presses in a late base |
| **Hop on the right stick, the cursor, and LB to walk outward from the cursor** | quick, and nothing is out of reach | two more things on the pad |

**Buying towers and using abilities**

| Option | For | Against |
|---|---|---|
| Cursor to the shop | nothing new | 1.2 s each way, and it leaves the map |
| One button per tower | fastest | there are 26 |
| **Wheel by category (hold RB)** | every tower always at the same angle; about 0.7 s | learned, not read |
| Focus bar on the shoulder buttons | digital | 7 steps on average for a random tower |
| Radial for abilities | room for 12 | one at a time, and it covers the map |
| **RT as a second layer for abilities** | three in 0.7 s with the cursor free | needs labels on the icons |

A tap on RB takes the last tower bought again. RS aims in the wheel, the D-pad turns to a category (up Primary, right
Military, down Magic, left Support), LB takes the hero.

**Menus:** focus only (console-like, but every screen needs a map of its buttons, and several draw their own), cursor only
(works at once, slow, tiring), or **both**: the D-pad moves *the cursor* to the next thing that can be pressed. There is
one position, so hover pictures, sounds and presses keep working as they do for the mouse, and a screen nobody thought about
still works with the stick.

**Fine control:** LT slows the cursor, the further the slower. The cursor also slows over towers and buttons, and holds
still for a moment when A goes down.

**Extras**

| Extra | Worth it? |
|---|---|
| Analog triggers | LT yes. RT is on or off with an adjustable point |
| Stick clicks | only 11 and 12 of the ability layer. Hard for some hands, so nothing depends on them |
| Touchpads | through Steam Input, which already turns them into a mouse. Mixed use is supported |
| Gyro | same. The library has no gyro and nothing here needs it |
| Rumble | small use: a refused action and a finished hold. Off by default, last to be built |

**Input library**

| | gilrs 0.11.2 | SDL3 (`sdl3` 0.23) | Our own code per system | Steam Input |
|---|---|---|---|---|
| Systems | Windows, macOS, Linux | all | all, once written | only inside Steam |
| Pads | SDL's mapping list: Xbox, PlayStation, Switch Pro, many more | best: own drivers for PS5, Switch and Deck, touchpad, gyro | what we write | all |
| Plugging in and out | yes | yes | to write | yes |
| Upkeep | small, release in May 2026 | large C library; the Rust side calls itself unfinished | ours for good | needs a Steam app id, which this isn't |
| Build | plain Rust; libudev on Linux | CMake and a C compiler on every machine | plain Rust | closed SDK |
| Licence ([deny.toml](../../deny.toml)) | MIT / Apache-2.0, mappings Zlib: allowed | Zlib: allowed | ours | not allowed |

`gamepads` is a layer over an older gilrs; `stick` has far fewer mappings. **Chosen: gilrs**, on a thread of its own, so a
frame only empties a queue. Known gaps: on macOS a Switch Pro pad may send nothing
([open issue](https://gitlab.com/gilrs-project/gilrs/-/issues/150)), and there is no rumble there.

- *libudev.* gilrs links to it on Linux: another package for everyone who builds, and a game that won't start where it's
  missing. A small stand-in for the `libudev-sys` crate opens it while running instead. Missing: no controllers, all else works.
- *Steam Deck and Steam Input.* Steam shows a virtual Xbox pad next to the real one, and on Linux both reach us, so one
  press can count twice ([example](https://steamcommunity.com/app/1675200/discussions/1/4038102936183913896)). SDL games skip
  the pads Steam names in `SDL_GAMECONTROLLER_IGNORE_DEVICES`; we read the same list
  ([format](https://manpages.debian.org/trixie/libsdl3-doc/SDL_HINT_GAMECONTROLLER_IGNORE_DEVICES_EXCEPT.3.en.html)), and
  all pads are merged into one, so a doubled press is still one press.

**Where it connects**

| Place | Change |
|---|---|
| `vendor/macroquad/src/input.rs` | `inject`: a pointer move, button, wheel, key or letter goes through the same handler as the system's own events |
| `keybinds.rs` `pressed` | also true for an action the controller asked for this frame |
| `uitree.rs` `clicked` and `draw_node` | while a controller is in use, note the box of what can be pressed |
| `main.rs` | one call at the top of the loop, one that says what the match is doing, one that draws hints under the cursor |
| `frontend.rs` | the Cursor Speed slider's row shown |
| `renderer/src/controller/` | everything else |

With no controller, the top-of-loop call checks one flag and returns.

## 5. Three layouts on paper

**A. Hop and hold** (chosen): section 6. **B. Regions**: no free cursor except with something in hand; LB and RB move between
map, tower panel, shop, abilities and Powers, the D-pad moves inside one, A presses. **BTD6 console**: as the wiki describes
it, for reference.

Times are a keystroke model ([KLM](https://en.wikipedia.org/wiki/Keystroke-level_model)) with stick numbers: 0.2 s a press,
0.1 s for a button that's held, 0.1 s for each further D-pad step while it repeats, 0.3 s for a flick to one of eight
directions, and pointing at log2(distance / size + 1) / 2 bits per second. The pull to a valid spot counts as a larger target
(14 units instead of 2). Thinking and looking are left out, being the same for all three. "7 + 2" is 7 presses and 2 stick
moves.

| Task | A. Hop and hold | B. Regions | BTD6 console |
|---|---|---|---|
| Place a Dart Monkey in open ground, upgrade it to 2-0-3 | 7 + 2, 2.8 s | 11 + 1, 3.4 s | 7 + 3, 3.9 s |
| Place 4 more of the same tower, 40 units apart | 8 + 4, 4.4 s | 12 + 4, 5.6 s | 12 + 8, 14.5 s |
| Buy a tower far down the shop (Engineer) and place it | 3 + 2, 2.0 s | 15 + 1, 3.1 s | 2 + 3, 4.2 s |
| Tight placement: 2-unit gap between two towers | 2 + 2, 2.0 s | 3 + 1, 3.4 s | 3 + 3, 4.5 s |
| Nudge a tower in hand by 3 small steps, then place | 4 + 0, 0.8 s | 4 + 0, 0.8 s | 2 + 1, 1.3 s |
| Fire three abilities in one second | 4 + 0, 0.7 s | 7 + 0, 1.4 s | 4 + 0, 0.7 s |
| Fire three abilities while still moving the cursor | 4 + 0, 0.7 s | 9 + 0, 1.8 s | 5 + 0, 0.9 s |
| Aimed ability (own spot 100 units away) | 3 + 1, 1.8 s | 8 + 1, 2.6 s | 3 + 1, 1.8 s |
| Select one tower in a tight group (neighbour of the selected one) | 0 + 1, 0.3 s | 2 + 0, 0.4 s | 2 + 1, 1.1 s |
| Change targeting First to Strong (3 steps) | 3 + 0, 0.6 s | 7 + 0, 1.1 s | 3 + 0, 0.6 s |
| Between rounds: 5 towers, 2 upgrades each | 10 + 5, 3.5 s | 40 + 0, 7.5 s | 20 + 5, 10.0 s |
| Start the round, then fast forward | 2 + 0, 0.4 s | 3 + 0, 0.6 s | 2 + 0, 0.4 s |
| Sell the selected tower (held or confirmed) | 1 + 0, 0.6 s | 6 + 0, 0.9 s | 1 + 0, 0.6 s |
| Open Powers and use the third one on the map | 7 + 1, 2.4 s | 9 + 1, 2.8 s | 3 + 3, 4.9 s |
| Main menu to a map on page 3, Hard, Standard | 13 + 0, 2.3 s | 18 + 0, 2.9 s | 6 + 4, 4.6 s |
| **All of them** | **71 + 18, 25.3 s** | **154 + 9, 38.3 s** | **75 + 32, 54.0 s** |

**A wins**: fastest alone in 9 of the 15, level with one of the others in 6, never slower. In total it takes about half
the console game's time and half of B's presses. B's strength is that
it needs almost no aiming, which matters for players who can't aim with a stick, so A keeps that way in: the D-pad hops over
towers and HUD buttons too (section 6, "HUD focus"). The numbers lean on the wheel being learned. A first-time player reads it,
which adds a second or so to each new tower in A and about the same in B.

## 6. The layout

### In a match

| Button | Nothing selected | Tower selected | Tower (or an aimed ability, Power, item) in hand |
|---|---|---|---|
| Left stick | cursor | cursor | cursor |
| Right stick | hop to the nearest tower that way and select it | same | fine cursor, a quarter as fast |
| A | press: select, buttons | same | place / use here; where a tower doesn't fit it moves to the nearest spot where it does, and a second A places it |
| B | close what's open; otherwise nothing | deselect | put it back |
| X | start the round / fast forward | same | same |
| Y | Powers (sandbox: bloon menu) | tap: tower special (stance, bank). **Hold half a second: sell** | nothing |
| D-pad up / right / down | hop the cursor to what's that way, without selecting | buy top / middle / bottom path | step |
| D-pad left | same | next targeting (LT held: previous) | step |
| LB | select the nearest tower, again for the next nearest | same | same as B |
| RB hold | tower wheel | same | swap for another tower |
| RB tap | last tower again | same | same |
| LT | slow cursor | same | same |
| RT hold | abilities (below) | same | same |
| View | HUD focus | same | nothing |
| Menu | pause | same | same |

**RT held:** A B X Y are abilities 1 to 4, D-pad up right down left 5 to 8, LB RB 9 and 10, stick clicks 11 and 12, in the
order of the ability bar. The left stick still moves the cursor. An ability that needs a target then waits for A on the map.

**Tower wheel:** right stick aims, D-pad turns to a category, LB takes the hero, letting go of RB (or A) takes the tower, B
closes. A category with more than eight (mods) gets a second page. A tower that can't be bought is grey and can't be taken.

**HUD focus:** View puts the cursor on the nearest HUD button and the D-pad then walks between them (tower panel, shop,
abilities, co-op, mod panels), also with a tower selected. The left stick, B or View goes back to where the cursor was.

### Everywhere else

| Button | Menus, popups, end screens | Editors and mod screens | Sliders | Typing |
|---|---|---|---|---|
| Left stick | cursor | cursor | with A held, drags | moves on the keyboard |
| D-pad | cursor to the next button that way; scrolls when there's none | same | with A held, small steps | moves on the keyboard |
| Right stick | scroll | scroll | - | - |
| A | press | press | grab | type the letter |
| B | back / close | back / close | let go | close the keyboard |
| X | - | - | - | Backspace |
| Y | open the keyboard | same | - | space |
| LB / RB | previous / next page (as the arrow keys) | same | - | - / shift |
| LT | slow cursor | same | same | - |
| Menu | confirm (as Enter); on the pause screen, resume | same | - | done (Enter) |
| View | controller settings | same | - | - |

| Screen | Special |
|---|---|
| Main menu | B does nothing. Escape there quits the game at once, so the controller never sends it |
| Map select | LB / RB turn pages, D-pad past the edge too |
| Pause | Menu or B resumes. Leaving is its own button, reached on purpose |
| Victory, defeat, level up | nothing is pressed for you: A only where the cursor is |
| Temple, Paragon, removable, machine popups | D-pad between the two buttons, B cancels |
| Name, room code, search, sandbox cash | the keyboard opens when a field takes text |
| Mod match with its own keys or a locked pointer | clicks and the cursor reach the mod; its keyboard keys don't have a controller button |

### Checked against itself

| Question | Answer |
|---|---|
| Can every action be reached? | Yes for the game: each is a click on something visible or a hotkey, and the cursor can click anything. No for mods that read raw keys or the right button (open question 4) |
| Anything urgent buried? | Abilities 1 to 12, play, upgrades, targeting and B are one press, or one with RT. Powers are four. First draft had abilities in a wheel: failed, now a layer |
| Sell by accident? | Half a second's hold with a ring that fills. A short press does something else, and one between 0.25 and 0.5 s does nothing |
| Quit by accident? | First draft sent Escape for B everywhere, which quits from the main menu and opens pause in a match. Fixed: B sends it only when there's something to close |
| Buy by accident? | First draft let the D-pad select towers and then buy, so two quick presses could buy. Fixed: with nothing selected the D-pad only moves the cursor |
| Hop onto something under the tower panel? | First draft clicked straight away, which could have hit Sell. Fixed: the panel closes first, and the click waits until the tower is clear |
| Left-handed? | Sticks can be swapped, every button remapped |
| One-handed? | One stick and A reach everything on screen. Presets for the left and the right hand put the rest within reach, and RT, RB, LT and the sell hold can each be a press instead of a hold |
| Drifting stick? | Dead zone per stick, up to 0.5 |
| Unplugged in the middle of something? | What was held is let go without a click, a tower in hand stays in hand, nothing is placed. A single-player match pauses |
| Two buttons at once? | Only RT, RB and LT, each can latch |

### Conflicts

- The D-pad means four things (step, buy, hop, abilities). The state on screen decides, and the hint bar says which.
- RB swaps the right stick from hopping to aiming the wheel, and lets go of it only after the stick is centred again, so the
  pick doesn't also hop.
- A follow-the-cursor tower follows hops too. With a mouse it would as well.
- Lock & Drop needs a click on the map and one on the tick. One A does both, if the tower fits there.
- A claimed key (`mod_input`) doesn't block the controller: it isn't that key.

## 7. Co-op, replays and rules

The controller has no way to the simulation: it can't name `Game` or `Action`. It makes pointer events, key events and
hotkey names, which then take the path that a mouse or key takes. In a match it asks what's on the map through
`renderer/src/controller_field.rs`, which holds the game to look at only. Tests hold that: a match played on a made-up pad in
the determinism tests' fixture, and the same clicks and hotkeys with no controller there, give the same commands and the same
state every frame; asking questions changes nothing; and the module's source never mentions the simulation.

## 8. Build plan

Input layer and cursor are one PR, not two: an input layer alone gives a player nothing.

| PR | What | Then you can |
|---|---|---|
| 1 (#131) | this document | - |
| 2 (#132) | input layer (gilrs, dead zones, curves, repeat, several pads, unplugging), cursor, click, back, scroll, pause, Cursor Speed slider | play everything, slowly |
| 3 | match controls: hop, wheel, ability layer, steps, pull, sell hold | play well |
| 4 | menus: D-pad, scrolling past the edge, keyboard | use every menu without aiming |
| 5 | switching between mouse and controller, hints | see what each button does |
| 6 | remapping, presets, holds as presses, saved settings | make it yours |

## 9. Open questions

1. Default cursor speed: one map width in 1.1 s is a guess that needs hands.
2. Is the pull (12 units) helpful or pushy in a real crowd?
3. Should an unplugged controller pause the match? Planned as yes in single player, with a setting.
4. Mods that read raw keys: a `pad` event in the mod API, or leave them?
5. Rumble: worth building at all?
