# Controller support

## The button sheet

**The rule: the sticks and the D-pad move the hand, A does it, B goes back.** The D-pad never buys, picks or changes anything by itself.

| Button | What it does |
|---|---|
| **Left stick** | Moves the hand |
| **A** | Presses what the hand is on. With a tower in hand: places it |
| **B** | Back. Puts the tower down again, lets go of the selected tower, closes the menu |
| **RB / LB** | Next / previous tower from the shop, straight into your hand. The first press gives the last one you bought |
| **D-pad** | Goes through the shop. With a tower selected: up, right and down to its top, middle and bottom upgrade, left to its targeting |
| **X** | Starts the round, then fast forward on and off |
| **Menu** | Pause |

**These five are quicker ways** to what the hand and A can do too. Pick them up when you like:

| Button | What it does |
|---|---|
| **Right stick** | Jumps to the next tower that way and selects it. With a tower in hand: to the open spot beside it, and A places. Over a list: scrolls it |
| **RT** | Puts the hand on your abilities, and again on the next one. The D-pad goes along them |
| **Y, held** | Sells the selected tower |
| **LT, held** | Slows the hand, for tight spots. With a tower in hand each press of the D-pad is a tiny step |
| **View** | Powers (in sandbox: the bloon menu) |

**In any menu:** push the left stick or the D-pad and the hand glides to the next button that way. A presses, B goes back, LB and RB
turn the page, the right stick scrolls. LT held lets the hand go anywhere.

That's all of it. No holding two buttons together, no button that does something else when tapped, and nothing new on the
screen: what a player sees is the hand, the shop, the tower panel and the ability bar the game already has. On a PlayStation
pad A B X Y are Cross, Circle, Square, Triangle, LB RB LT RT are L1 R1 L2 R2, View and Menu are Create and Options. On any
pad A is the bottom button and B the right one; Nintendo Buttons in the settings turns that round.

A first game, with only the sheet: RB (a Dart Monkey is in the hand), left stick to the track, A. The tower is placed and
selected, so D-pad up, A buys its top path. X starts the round. B, D-pad down to another tower in the shop, A, stick, A. Right stick
back to the first one, D-pad and A to upgrade it. RT, A when an ability is ready.

Status (2026-12-24): built (PRs 132 to 152) and measured with a pretend player (section 8). This replaces the first design (#131), which needed a tower wheel, an on-screen keyboard, a hint bar
and a settings screen of its own. The test for this one: **a player reads the sheet once and can then play the whole game on the
screens it already has.** Nobody has held a real controller to it yet.

## 1. What a player has to be able to do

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

## 2. What we looked at

**What players built for this very game.** BTD6 on PC has no controller support, so players share Steam Input layouts for it:
[233 of them](https://www.steaminputdb.com/app/960090). We could read the authors' descriptions, not the files behind them.

- The one with the most votes (141 up, 29 down) is described as "[simple bindings to cover most necessary
  actions](https://www.steaminputdb.com/config/1897860647)". Those with modes, layers and radial menus have a handful of votes.
- Those that say what they do are a stick (or pad) as the mouse, plus buttons for hotkeys. [Holding LT for a slow
  mouse](https://www.steaminputdb.com/config/2499759142) "for precise placement" and
  [Y to sell, B to exit](https://www.steaminputdb.com/config/2840994588) are among them.
- Towers get one of three answers: [bumpers step through them](https://www.steaminputdb.com/config/2780521209), the right stick picks
  [10 by direction and 10 more with RT held](https://www.steaminputdb.com/config/1597290307), or a radial menu. Only the first can be
  used without a picture to look at.
- Complaints: [choppy scrolling, a cursor too fast for fine placement](https://www.steaminputdb.com/config/1801337729).

**Games that kept their own screens**

| Game | What it does | What we take |
|---|---|---|
| Plants vs. Zombies, [review](https://destructoid.com/?p=90863), [buttons](https://plantsvszombies.wiki.gg/wiki/Plants_vs._Zombies_PlayStation_3_and_Xbox_360) | A mouse game with a row of things to buy and a field to put them on. Stick moves, A plants, bumpers step through the seeds, digging up is a held button, and the chosen seed is always in hand. The reviewer calls it "a much faster but less hectic game" | the bumpers, and the tower going straight into the hand. The closest game to ours that works |
| BTD6 on consoles, [wiki](https://www.bloonswiki.com/Bloons_TD_6_(console)) | Free cursor, plus a second cursor for the side panel, a ring for upgrades, two-button combinations for abilities 3 to 10. On the Switch every tower action is a combination. Abilities can't be used with the cursor out, and the cursor slows down when the game does | what to avoid: a second cursor, combinations, speed tied to the frame rate. Slowing trigger and held sell are common to both |
| Kingdom Rush, [one](https://www.thexboxhub.com/kingdom-rush-origins-review/), [two](https://forum.playday.one/t/review-kingdom-rush/15149) | Getting the cursor onto a tower is "a task": too sensitive and no way to change it. Going from building to building one after the other is sometimes frustrating | cursor speed setting, slower over towers; jump by direction, not in a fixed order |
| Frostpunk, [developers](https://gamedeveloper.com/design/the-simple-most-difficult-challenge-of-bringing-frostpunk-to-consoles) | Five schemes made by feel all failed. What worked started from what players do most (five things are 80% of the game). One button always closes, one always confirms | the buttons go to the frequent actions; A and B never change |
| Terraria, [developer](https://medium.com/@watsonwelch/terraria-on-console-10-years-later-part-2-the-controls-bb84cac14700) | A cursor for exact building, a direction for quick picking: one alone didn't do both | hand on the left stick, jump on the right |
| Stardew Valley, [players](https://steamcommunity.com/app/413150/discussions/0/405692758726881987) | Confusion comes from a cursor that is hidden and not where they think | the hand is always visible, and goes back where it was |

**What players expect**

- A presses, B goes back, bumpers change section, D-pad and stick move the selection, the menu button pauses:
  [Apple](https://developer.apple.com/design/human-interface-guidelines/game-controls.md),
  [Android](https://developer.android.com/games/sdk/game-controller/recommended-practices) and nearly every console game. Going against a
  habit [costs more than it seems](https://gamedeveloper.com/business/how-control-schemes-standardized-gameplay).

**How many meanings a button can have**

- The same press doing different things is where [mode slips](https://nngroup.com/articles/modes/) come from, when the screen doesn't
  show clearly which it is. We can't add anything to the screen, so the answer has to be few meanings, and only where the
  screen already shows the difference (a menu is open, a tower is selected).
- "[Any command the player needs instantly](https://gamedeveloper.com/design/5-tips-for-designing-control-schemes) should get its own
  button", and a button's place should say what it does. Top, middle and bottom path on up, right and down do that.

## 3. Four layouts, compared on paper

Fourteen tasks, from a first tower to the third Power, in presses and in seconds by a
[keystroke model](https://en.wikipedia.org/wiki/Keystroke-level_model), before anything was built:

| | All tasks | To learn by heart | |
|---|---|---|---|
| **A. A button for each frequent action** (chosen) | 88 presses, 25.6 s | 6 | the fastest, and close to B in what there is to learn |
| **B. Only the hand** | 110, 67.7 s | 0 | the easiest, too slow for a late round. It stays underneath A, so a forgotten line never leaves anyone stuck |
| **C. Combinations**, as players build in Steam | 88, 37.5 s | 30 or more | nobody remembers which direction with which trigger is the Alchemist, and a slip buys or sells |
| **D. Areas**, bumpers between them, D-pad inside | 151, 35.0 s | 2 | needs a new highlight to show the area |

## 4. Does a new player remember it?

| Line | Why it sticks |
|---|---|
| Left stick, A, B, Menu, everything in menus | the same in nearly every game |
| D-pad | it only moves the hand, everywhere: in the shop, on a tower's panel, along the abilities, with a tower in hand, in menus. The panel shows the three paths from top to bottom |
| RB / LB | next and previous, as with weapons and tabs. The shop marks the tower in hand and shows its name, so one press explains it |
| Right stick | the other stick moves too, in bigger steps; one push explains it |
| LT | nothing happens when it's pressed alone, so trying it is free |
| RT, X, Y, View | **these have to be learned**. RT and X come up every round. Y and View don't, and each has a button on the screen that the hand can press instead |

What a wrong guess does:

| Someone presses | expecting | and gets |
|---|---|---|
| RT | "fire", to place the tower | the hand jumps to the abilities, the tower stays in hand; B or the stick goes back |
| Y | something other than selling | nothing: it has to be held for half a second, and the hand goes to the panel's Sell button as it starts |
| D-pad with a tower still selected | the shop | the hand goes to an upgrade. It buys nothing without A; B, and the D-pad is in the shop |
| D-pad with no tower selected | an upgrade | the hand goes to the shop. It takes nothing without A; B or the stick goes back |
| X | "reload", "use" | the round starts. As with Space on a keyboard; can't be undone |
| B, again and again | getting out | nothing once everything is closed. It never pauses, leaves or quits |
| LB, for the tower before | the one before | that one |
| a stick click | anything | nothing. They happen by accident, so they do nothing |

This is reasoning, not a test. The first thing to do with a real controller is to hand someone the sheet and watch.

## 5. How each part works

- **The hand** is the game's own cursor. Its speed goes by time, not by frames, and Cursor Speed in Settings > Advanced > Controller sets it. It's a
  little slower over a tower, and holds still for a moment as A goes down, since the thumb pushes the stick then. Full speed crosses a
  16:9 window in 1.1 s, and is the same for towers and buttons in any window: a wider one only shows more at the sides. Nine tenths of the way out
  counts as all the way, since worn sticks get no further.
  - Tried with the pretend player (`feel.rs`, 420 settings): straight, finer in the middle by 1.5, 2 (ours), 2.5 or 3, all get there within 2% of each
    other. Speed matters more: 0.7 windows a second takes 7% longer, 1.1 is 6% and 1.4 8% quicker. It stays at 0.9, as a thumb on a real stick may
    overshoot more than ours; Cursor Speed is there for it. A hand that speeds up while the stick is held overshoots and is no quicker, so it doesn't.
- **In a menu** the left stick and the D-pad go to everything that takes a click: buttons, switches, dropdowns and their
  lists, text fields, slider handles (the owner's idea).
  - A flick is one button. Held, it goes on about six a second. Up, down, left or right counts, whichever is strongest; with nothing that
    way, the stick's other direction. A stick that springs back past its middle doesn't count.
  - The hand glides, most of the way in a tenth of a second, starting and stopping softly, and several flicks run into one movement.
    It rests a little under the middle, so the finger points at the button and covers neither picture nor text.
  - A presses the button the hand is on or on its way to, at any moment. A frame sooner or later never makes a difference.
  - In a list that goes on out of sight, down goes to the next row and the list scrolls along until all of it shows. After the last
    row comes what's under the list. No row is skipped because its switch is further to the side, and left or right stays in the row or
    leaves the list.
  - One way and back again is the button it came from, unless another has come in between. A screen that's shown again (B out of a hero's page) has the
    hand where it was, unless the player moves it first.
  - Whatever takes a click is somewhere to go. A test reads every click in the source, so a new screen's buttons are found or the test fails, and
    another goes from every button to every other on 600 made-up pages.
  - An open dropdown and a popup have the hand to themselves: what lies under them takes no click, so the hand doesn't go there. (Each popup
    says so with `controller::curtain`; a test finds popups that don't.)
  - A new screen with nothing under the hand: it goes to the nearest button by itself, a third of a second after A at the soonest, so that a
    second tap can't press what has just opened. Not at victory and defeat, where nothing is chosen for the player.
  - With A held for a fifth of a second or more on something (a slider, a drag) the stick moves it freely, and with LT held it moves the hand freely, slower the
    further it's pulled. That's for the few places that aren't buttons.
  - Why: the free hand in a menu is what [players complain about most](https://uxdesign.cc/game-ux-the-cursor-that-wasnt-supposed-to-be-there-f9369dafc451)
    (slow, and near the button in place of on it), while a cursor that is drawn to buttons, as Destiny's, is the one they praise.
- **RB / LB**: the tower is taken as its hotkey takes it. Towers that can't be bought (grey in the shop) are skipped, and with none
  left the game says there isn't enough cash. Held, it runs on, about eight a second. The shop scrolls to the marked tile. The hero is one of the tiles. A on a tile takes that tower too, where a mouse has to drag it.
- **D-pad in the shop** (the owner's idea): with no tower selected and none in hand, the first press puts the hand on the tile that's
  marked, the last one bought or looked at. From there down is a row, not a step, so a tower twelve further on is about six presses, or
  a second of holding. The shop marks the tile, shows its name and scrolls along. Every tile counts, also the grey ones, so the rows
  stay where they are; A on one that's too dear says so and the hand stays, for when there's enough.
  - A puts the tower in hand and the hand back on the map. B, or a push of the left stick, goes back with nothing taken.
  - A selected tower comes first: the D-pad is its upgrades until B lets go of it. The shop is often behind its panel then anyway.
  - D-pad still held as its job changes does nothing until it's let go: a tower picked with down held doesn't slide down the map.
  - RB and LB stay for the tower after or before, and for the same one again.
- **D-pad on a tower** (the owner's choice, 2026-12-24): it only goes to an upgrade, from anywhere with one press, and A buys. The hand stays, so A A A
  is three tiers. Another path costs one press more than when the D-pad bought by itself, and a slip costs no cash.
  - Each A is one tier at most, also in a stutter. Without the cash the game says so; a closed path or one at its top does nothing.
  - B lets go of the tower and puts the hand back on the map in one press. The left stick, RT, RB and the right stick go on from the map too.
  - If the tower goes just then, or the temple or a Paragon asks first, A does nothing for 0.4 s: it was meant for the next tier.
  - Left does the same with targeting. A tower without any: the hand goes back to the map, so that A isn't for the upgrade it was on.
- **Placing**: A places where the ring shows it fits. Up to 4 units beside a spot that fits, it uses that spot; further off the tower
  stays in hand and the game says that it can't go there, as it does to a mouse. In Lock & Drop one A does both clicks.
- **Tight spots**: with something in hand the D-pad moves it one map unit a press, so a gap between two towers doesn't depend on a
  steady thumb. The upgrades it goes to otherwise have no use then. (BTD6 on a controller moves in steps too coarse or too fast for some:
  the last complaint under Steam layouts in section 2.)
- **A jump can be followed.** The right stick, RT and the hand coming back move the pointer at once, so the next A is right at any moment.
  The hand that's drawn follows in about a tenth of a second, so the eye doesn't lose it (Stardew's players, section 2).
- **The hand comes back.** A tower taken from the shop, a Power, a Geraldo item or a target button leaves the hand at the side of the
  screen; it goes back to where it was on the map, where the next A is wanted.
- **Right stick**: near before far, ahead before to the side, once per push, five a second while held, and again when it's turned
  another way. It starts at the selected tower, or at the hand once that has left it. The weights come from 60 made-up bases of 8 to 40
  towers and a thumb that's 15 degrees off: one of the three nearest towers is hit in 82 of 100 pushes, the next three in 43 (the first
  weights: 80 and 29), and it takes 2.4 pushes from any tower to any other (2.7). While an ability or a Power is aimed only the hand jumps,
  and A aims. In co-op it stays with your own towers. If the panel of the selected tower lies over the
  next one, that panel closes first, so the jump can't press Sell.
- **Right stick with a tower in hand** (the owner's choice, 2026-12-24): the hand hops the same way, to the nearest spot beside the next tower where this
  one fits, on the side it comes from. The left stick or the D-pad nudges it, A places; the right stick never does. Directions
  count from the hand. A tower with no room within 40 units is passed over for the one behind it; with none left the hand
  stays. In co-op it goes to teammates' towers too, as anyone may build beside them. In a full base it's no quicker than the left stick of the pretend
  player, who sees at once where there's room and stops right on it; what it saves is the aiming.
- **RT**: the hand goes to the first ability that's ready, then to the next ready one. A uses it, and the hand goes to the next that's
  ready, so RT A A A uses three. On the bar D-pad left and right go along it as in a menu, and round its ends, so the last of eight is
  two presses away. When there's none left, or on B, the hand goes back where it was. One that needs a target goes
  back at once, and the next A aims it. When the bar changes because a tower came or went, the hand goes with its ability. If that one
  is gone, A does nothing for 0.4 s, as it was meant for what's gone. Pushing the left stick goes on from where the hand was, too, not from the bottom of the screen.
- **Y** goes to the panel's own Sell button, which shows the price, and sells after half a second. Let go before that, nothing is sold
  and the hand goes back, also when the game stutters just then.
- **An open menu or popup in a match** (Powers, Geraldo's shop, the bloon menu, temple, names, sandbox numbers) is a menu like any other:
  the hand glides from button to button and long lists scroll along. Over the map the stick still moves it freely, and the D-pad brings it back.
- **Everything else** (tower specials, collecting a bank, target points, camo priority, co-op cash, emotes, obstacles, map machines, mod
  buttons) is a button on the screen already: hand and A.
- **One mouse action needs Shift**: a click on a tower in the challenge editor that sets its path limits. Y held counts as Shift in the
  menus, so Y and A do it. It isn't on the sheet: nothing else needs it.
- **The screen stays on** while a controller is used. Systems only count the mouse and the keyboard, and would turn it off in a long match.
- **A long frame loses nothing.** Presses that arrived together get a frame each, in the order they were made, so ten taps during a stutter are ten
  taps and a tower is placed before it's upgraded. A stick pushed and let go meanwhile was a push. The match reads its input as late in the frame as it can.
- **Unplugged** in the middle of something: what was held is let go without a click, the tower stays in hand, nothing is placed or
  sold. A single-player match pauses, unless the mouse or keyboard was used last.
- **Changing buttons**: in Settings > Advanced > Controller (the owner's choice, not in Hotkeys), made of that screen's own rows: Cursor
  Speed, Swap Sticks, a dead zone for each stick, Nintendo Buttons, No Holding, Button Layout and a row for each line of the sheet. Click a
  row, then press the button. A button that's taken swaps, the same button again takes it off. Hero has a row too and starts without a
  button. A and B stay press and back, and menus stay as they are, so nobody can lock themselves out.
  - **One hand.** Button Layout has the sheet (Default) and one for each hand. *Left Hand*: left stick, LB presses, LT goes back, View starts the
    round, L3 is the abilities, the D-pad as ever. *Right Hand*: the right stick moves the hand, A B X Y RB RT as on the sheet, R3 goes to targeting.
    What's left over is done with the hand on the game's own buttons. A and B press and go back in all three.
  - **No Holding**: Y sells at once, and A takes hold of a slider until it's pressed again.
  - **Nintendo Buttons**: A and B, X and Y change places, for pads that have them printed the other way round. Not by itself: systems don't agree on
    whether they report such a pad by letter or by place.
- **Victory and defeat** come while a thumb may be on A. What was held is let go, and A chooses nothing there for half a second.
- **Flight sticks, throttles, pedals and wheels** are left alone: they count as controllers to the system, and one that rests off its
  centre would drag the hand along. Gamepads are those in SDL's list, and those the system itself says are one.
- **Mouse and controller** both work at any moment, with nothing to switch, because there's nothing on the screen to change.

**Checks:** every action is reached (section 1's table, by a button or the hand). Nothing urgent is more than two presses away except a
single ability in the middle of a long bar. Selling needs a hold, leaving a match goes through the pause menu, and the main menu's Escape,
which quits at once, is never sent. One stick, A and B are enough for the whole game, with either hand once the buttons are
changed.

## 6. What can't be done without new UI

- **Typing.** Names, room codes, search, preset names and sandbox numbers need letters. On a Steam Deck or in Big Picture we can ask
  Steam for its keyboard when a field opens ([as SDL does](https://discourse.libsdl.org/t/sdl-added-sdl-hint-enable-steam-screen-keyboard/68554)),
  and Steam + X opens it any time. Anywhere else it takes a real keyboard. Nothing needed to play a match alone is typed.
- **Reminders.** No button hints on the screen, so it's the sheet or trying. [Guidelines](https://gameaccessibilityguidelines.com/?p=3355)
  advise showing them, and [Valve's Steam Deck checks](https://partner.steamgames.com/doc/steamhardware/compat) want controller names
  wherever a game shows a button: ours shows keyboard ones (the hotkeys on the shop's tiles, when that option is on).
- **Picking a tower or an ability by name.** They're stepped through. The far end of the shop is a second or two with the D-pad held.
- **A filling ring** for selling. The hand on the Sell button is the only sign.
- **Mods** that read keyboard keys directly, or the right mouse button, get no controller button.

## 7. Co-op, replays and rules

The controller has no way to the simulation. It moves the pointer and presses the mouse button, keys and named hotkeys, which then
take the path a mouse or key takes, so a match gets the same commands. Tests hold that: a match played on a made-up pad on the
determinism tests' fixture, and the same clicks and hotkeys without one, give the same commands and the same state every frame, and
the module's source never names the simulation. With no controller connected, each hook is one check.

## 8. Measured with a pretend player

`renderer/src/controller_player/` plays with a pad and knows only what's on the screen. Its thumb reacts in 0.19 to 0.28 s, pushes 12 degrees
off (one time in twenty 24 or more), overshoots, and rests a little off the middle; two sticks in seven are worn and never reach the edge.
Each job is done 480 times with other numbers from a fixed start: 30, 60, 144 and 240 frames a second, a third of them with stutters of 0.1 to
0.3 s, in windows of 1024x576, 1280x800 (Steam Deck), 1920x1080, 2560x1080 (21:9) and 3840x2160.
`cargo test controller_player -- --nocapture` prints the table (20 times each; `RRBTD6_CONTROLLER_REPORT=1` for all 480), and fails when a
job that works gets worse. **Before** is #142 with today's player. *Wrong*: presses that did something else. *Stuck*: the player gave up on that way and tried another.

| Before → now | Done | Presses | Time | 95 of 100 within | Wrong | Stuck |
|---|---|---|---|---|---|---|
| Main menu to a match: map, difficulty, mode | 100% | 14 | 4.3 s | 5.9 s | 0 | 0 |
| Any button of the main menu | 100% | 4 | 1.2 s | 2.1 s | 0 | 0 |
| Another map's star, a tab, search | 100% | 4 | 1.3 s | 2.3 s | 0 | 0 |
| A hero far down the list, then Select | 100% | 9 | 3.1 s | 3.6 s | 0 | 0 |
| Settings: an option in another section | 94.6% → **100%** | 15 | 5.7 s → **5.3 s** | 14.9 s → **9.8 s** | 0 | 25 → **0** |
| Hotkeys: a row in the middle | 100% | 4 | 2.4 s | 3.9 s | 0 | 0 |
| Mod browser: install one of forty | 100% | 6 | 3.6 s | 5.7 s | 0 | 0 |
| Co-op lobby: any button | 100% | 3 | 0.9 s | 1.3 s | 0 | 0 |
| Challenge editor: a step up or down | 100% | 4 | 1.6 s | 3.0 s | 0 | 0 |
| Pause: music louder, then continue | 92.5% → **98.3%** | 10 | 3.6 s | 4.0 s | 36 → **8** | 0 |
| Defeat: the button that's wanted | 100% | 3 | 1.0 s | 1.4 s | 0 | 0 |
| Back from a screen, and into it again | 100% | 6 | 1.9 s | 3.0 s | 0 | 0 |
| **In a match** | | | | | | |
| First game: two towers, upgrades, a round, back to the first | 100% | 16 | 6.1 s | 7.0 s | 0 | 0 |
| Take any tower from the shop, place it in the open | 100% | 9 | 2.9 s | 4.0 s | 0 | 0 |
| Place in a gap that just fits | 100% | 4 | 2.1 s | 2.7 s | 0 | 0 |
| Place right beside a tower, in a base of 10 | 100% | 4 | 1.6 s | 2.4 s | 0 | 5 |
| Place right beside a tower, in a base of 40 | 100% | 6 | 2.2 s | 3.3 s | 0 | 4 |
| Place on the water | 100% | 14 | 3.9 s | 4.3 s | 0 | 0 |
| Place at the map's edge | 100% | 9 | 3.1 s | 4.2 s | 0 | 0 |
| Select a tower in a base of 10 | 100% | 2 | 0.8 s | 1.5 s | 0 | 0 |
| Select a tower in a base of 40 | 100% | 3 | 1.4 s | 2.7 s | 0 | 0 |
| Select a tower in a base of 100 | 100% | 5 | 2.1 s | 4.1 s | 0 | 11 |
| Upgrade five towers, two each | 100% | 19 → **24** | 6.2 s → **6.9 s** | 8.2 s → **9.3 s** | 0 | 13 → **0** |
| Three abilities, as fast as it goes | 100% | 4 | 0.8 s | 0.9 s | 0 | 0 |
| One ability, while the bar changes under the hand | 45.8% → **100%** | 3 | 1.1 s | 1.6 s | 259 → **0** | 0 |
| An ability aimed at a tower | 100% | 6 | 2.0 s | 2.8 s | 0 | 0 |
| A small button in the tower panel, then a target point | 100% | 5 | 3.6 s | 4.5 s | 0 | 0 |
| A Power from its menu, onto the map | 100% | 7 | 2.9 s | 3.7 s | 0 | 0 |
| Sandbox: a bloon far down its menu | 0% → **100%** | 42 → **9** | 14.6 s → **3.2 s** | 16.6 s → **5.1 s** | 480 → **0** | 0 |
| An obstacle on the map, and its button | 100% | 4 | 2.0 s | 2.4 s | 0 | 0 |
| A Power with the stick, as the sheet says | 72.1% → **100%** | 13 → **5** | 5.0 s → **1.9 s** | 6.2 s → **2.7 s** | 183 → **0** | 0 |
| A question over the match (temple, Paragon): yes or no | 21.2% → **100%** | 9 → **2** | 3.8 s → **1.1 s** | 4.4 s → **1.5 s** | 378 → **0** | 0 |
| Select a hero that walks about | 100% | 2 | 0.8 s | 1.7 s | 2 | 2 |
| Ten quick presses, ten upgrades | 93.8% → **100%** | 12 | 1.9 s | 2.4 s | 37 → **0** | 0 |
| Both paths of one tower: two tiers, then two of another | 100% | 8 | 1.8 s | 2.5 s | 0 | 0 |
| To the shop, having forgotten that a tower is selected | 0% → **100%** | 8 | 2.5 s | 3.3 s | 960 → **0** | 1 |
| Sell a tower, and only that one | 100% | 2 | 1.6 s | 2.3 s | 0 | 0 |
| The same tower three times over | 100% | 11 | 5.6 s | 6.6 s | 0 | 0 |

**Measured on:** menus made up here with the shapes of the real ones, and matches on the determinism fixture, with the game's own placing rules, click
handling and 3D camera, and a made-up shop, panel, ability bar and menus. The real screens need the game's data, which isn't in the repository.
**Not covered:** the real screens, a real pad, a Steam Deck, two machines in co-op. Geraldo's shop, map machines, level up, continue and the co-op buttons in a
match are only covered by jobs of the same shape (Powers, an obstacle, a question over the match, a small button).

## 9. Open questions, for a real controller

1. Is the default speed right, and LT's slowest?
2. Does the right stick go where people mean, in a crowded base?
3. Skipping what can't be bought: quick, or confusing because the order changes?
4. Is half a second right for selling, with only the hand to show it?
5. Which lines do people forget?

## 10. Try this by hand (10 minutes)

1. Main menu, left stick only: open a map on page 3, Hard, Standard. *The hand goes to the button you meant, every time.*
2. RB, stick, A, D-pad up, A A, X. *A Dart Monkey is placed, upgraded twice, and the round runs.* Then D-pad down, right, up without A. *The hand moves
   along the panel, and the cash stays.*
3. Fill a corner with ten towers, some touching (LT and the D-pad). Right stick from one to the other. *It goes where you point.*
   RB, then right stick. *The new tower hops from one to the next, always where it fits, and A places it.*
4. A round with three abilities: RT A A A. *All three go off, none twice.*
5. View, a Power, A, onto the map, A. *It's used where the hand was.*
6. Hold Y on a tower, let go early, then hold it again. *Kept, then sold.*
7. Unplug the pad with a tower in hand and plug it in again. *The game pauses, nothing is placed.*
8. Settings > Advanced > Controller: drag Cursor Speed, change a button, Button Layout > Left Hand, press with LB, and back to Default. *All with the pad.*

## 11. For the owner to decide

- **Rumble.** Not built: the library we read controllers with (gilrs 0.11) does nothing on a Mac when told to rumble, and the brief asks for all three
  systems. Recommendation: leave it until the library can.
- **Typing without Steam.** Names, codes and search need a keyboard, unless the game draws one of its own. Recommendation: leave it. Nothing in a
  match alone is typed, and Steam's keyboard covers the Deck and Big Picture.
