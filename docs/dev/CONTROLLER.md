# Controller support

## The button sheet

**These play the game:**

| Button | What it does |
|---|---|
| **Left stick** | Moves the hand |
| **A** | Presses what the hand is on. With a tower in hand: places it |
| **B** | Back. Puts the tower down again, lets go of the selected tower, closes the menu |
| **RB / LB** | Next / previous tower from the shop, straight into your hand. The first press gives the last one you bought |
| **D-pad** | Goes through the shop, up, down, left and right. A takes the tower it's on |
| **D-pad, tower selected** | Up / right / down buy its top / middle / bottom upgrade. B lets go of the tower, and the D-pad is back in the shop |
| **X** | Starts the round, then fast forward on and off |
| **Menu** | Pause |

**These six are quicker ways** to what the hand and A can do too. Pick them up when you like:

| Button | What it does |
|---|---|
| **Right stick** | Jumps to the next tower that way and selects it. Over a list: scrolls it |
| **RT** | Puts the hand on your abilities. RT again or D-pad right for the next one, D-pad left for the one before, A uses it |
| **Y, held** | Sells the selected tower |
| **D-pad left** | Changes the selected tower's targeting |
| **LT, held** | Slows the hand, for tight spots. With a tower in hand each press of the D-pad is a tiny step |
| **View** | Powers (in sandbox: the bloon menu) |

**In any menu:** push the left stick or the D-pad and the hand glides to the next button that way. A presses, B goes back, LB and RB
turn the page, the right stick scrolls. LT held lets the hand go anywhere.

That's all of it. No holding two buttons together, no button that does something else when tapped, and nothing new on the
screen: what a player sees is the hand, the shop, the tower panel and the ability bar the game already has. On a PlayStation
pad A B X Y are Cross, Circle, Square, Triangle, LB RB LT RT are L1 R1 L2 R2, View and Menu are Create and Options. On any
pad A is the bottom button and B the right one.

A first game, with only the sheet: RB (a Dart Monkey is in the hand), left stick to the track, A. The tower is placed and
selected, so D-pad up buys its top path. X starts the round. B, D-pad down to another tower in the shop, A, stick, A. Right stick
back to the first one, D-pad to upgrade it. RT, A when an ability is ready.

Status (2026-12-23): built, in the PRs of section 8. This replaces the first design (#131), which needed a tower wheel, an on-screen keyboard, a hint bar
and a settings screen of its own. The test for this one: **a player reads the sheet once and can then play the whole game on the
screens it already has.** Nobody has held a real controller to it yet. Times below are worked out on paper.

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
| Defense Grid, [review](https://www.siliconera.com/?p=47439) | Stick cursor, A builds and upgrades, fast forward on one button, which the reviewer understood without being told | one plain button for the round |
| Kingdom Rush, [one](https://www.thexboxhub.com/kingdom-rush-origins-review/), [two](https://forum.playday.one/t/review-kingdom-rush/15149) | Getting the cursor onto a tower is "a task": too sensitive and no way to change it. Going from building to building one after the other is sometimes frustrating | cursor speed setting, slower over towers; jump by direction, not in a fixed order |
| Frostpunk, [developers](https://gamedeveloper.com/design/the-simple-most-difficult-challenge-of-bringing-frostpunk-to-consoles) | Five schemes made by feel all failed. What worked started from what players do most (five things are 80% of the game). One button always closes, one always confirms | the buttons go to the frequent actions; A and B never change |
| Terraria, [developer](https://medium.com/@watsonwelch/terraria-on-console-10-years-later-part-2-the-controls-bb84cac14700) | A cursor for exact building, a direction for quick picking: one alone didn't do both | hand on the left stick, jump on the right |
| Stardew Valley, [players](https://steamcommunity.com/app/413150/discussions/0/405692758726881987) | Confusion comes from a cursor that is hidden and not where they think | the hand is always visible, and goes back where it was |
| The King Is Watching, [review](https://www.siliconera.com/review-the-king-is-watching-feels-fiddly-on-switch) | "Begs for the mouse": the things done constantly are steps through screens | what's done constantly is one press |

**What players expect**

- A presses, B goes back, bumpers change section, D-pad and stick move the selection, the menu button pauses:
  [Apple](https://developer.apple.com/design/human-interface-guidelines/game-controls.md),
  [Android](https://developer.android.com/games/sdk/game-controller/recommended-practices) and nearly every console game. Going against a
  habit [costs more than it seems](https://gamedeveloper.com/business/how-control-schemes-standardized-gameplay).
- Android also asks for pick up, move, press again instead of dragging with a button held.

**How many meanings a button can have**

- The same press doing different things is where [mode slips](https://nngroup.com/articles/modes/) come from, when the screen doesn't
  show clearly which it is. We can't add anything to the screen, so the answer has to be few meanings, and only where the
  screen already shows the difference (a menu is open, a tower is selected).
- "[Any command the player needs instantly](https://gamedeveloper.com/design/5-tips-for-designing-control-schemes) should get its own
  button", and a button's place should say what it does. Top, middle and bottom path on up, right and down do that.
- Players [mock](https://tildes.net/~games/1awz/modern_controls_are_needlessly_convoluted) tap this, hold that, and two buttons plus a
  third. One player took [40 hours](https://red.127.pp.ua/r/gamedesign/comments/1iz99rp/why_have_hold_to_pauseinteractskip_become_so)
  to find a tap that differed from a hold. The same thread's good use of a hold: in place of "are you sure?".
- What's read once [fades](https://ixdf.org/literature/article/long-term-memory-what-players-recall-vs-what-they-do-automatically); what's
  pressed often stays. So a line on the sheet has to be something done every game, or else be left to the hand.
- One page with every control on it is [what players ask for](https://www.pcgamer.com/every-pc-game-should-have-a-controls-cheat-sheet)
  and what console games have always had.

## 3. Four layouts, played on paper

| | A. One job each (chosen) | B. Only the hand | C. Combinations | D. Areas |
|---|---|---|---|---|
| Idea | each frequent action has a button of its own | a mouse on a stick: everything through what's on the screen | what players build in Steam: a direct button for everything | bumpers move between map, shop, panel and abilities, the D-pad moves inside |
| Towers | bumpers step through, D-pad and A for one further off | hand to the shop | right stick, 10 directions, 10 more with RT | go to the shop, D-pad, A |
| Upgrades | D-pad | hand to the panel | LT + X / A / B | go to the panel, D-pad, A |
| Abilities | RT goes there, A uses | hand to the icon | D-pad, RT + D-pad | go there, D-pad, A |
| Lines on the sheet | 13, and one for menus | 6 | 13, plus a table of 20 towers | 8 |
| To learn by heart: not a habit, not visible, not given by its place | 6 (RB/LB, RT, X, Y, View, D-pad left) | 0 | 30 or more | 2 |
| Most meanings of one button in a match | 1, right stick 2, D-pad 3 | 1 | 3 | 4 |
| Two buttons at once | never | never | for upgrades and half the abilities and towers | never |

Presses and stick moves counted together, and time, once a player knows the layout. The time is a
[keystroke model](https://en.wikipedia.org/wiki/Keystroke-level_model): 0.2 s a press, 0.1 s for each further step while a button is
held down, 0.3 s to push a stick one way, and log2(distance / size + 1) / 2 s to move the hand
([thumbsticks point at about 2 bits a second](https://www.yorku.ca/mack/gi2009.html)).

| Task | A. One job each | B. Only the hand | C. Combinations | D. Areas |
|---|---|---|---|---|
| First tower: buy a Dart Monkey, place it, upgrade to 2-0-3 | 9, 2.7 s | 11, 6.5 s | 9, 2.8 s | 12, 3.4 s |
| Four more of the same tower | 12, 4.8 s | 16, 13.7 s | 12, 5.2 s | 16, 5.6 s |
| A tower far down the shop, place it | 10, 2.5 s | 5, 5.4 s | 4, 1.8 s | 16, 3.1 s |
| Place in a tight gap | 4, 2.3 s | 5, 4.1 s | 4, 2.4 s | 4, 2.4 s |
| Select the neighbour in a crowd | 1, 0.3 s | 3, 1.0 s | 3, 1.0 s | 2, 0.4 s |
| Between rounds: 5 towers, 2 upgrades each | 15, 3.5 s | 25, 15.0 s | 25, 9.5 s | 40, 7.5 s |
| Targeting, three steps on | 3, 0.6 s | 4, 2.2 s | 3, 0.6 s | 7, 1.1 s |
| Late round: three abilities at once | 4, 0.8 s | 6, 3.2 s | 3, 0.6 s | 7, 1.4 s |
| Late round: only the eighth ability | 3, 0.6 s | 2, 2.0 s | 2, 0.3 s | 11, 1.5 s |
| An ability aimed at a spot | 4, 1.9 s | 4, 3.4 s | 3, 1.7 s | 5, 2.1 s |
| Start the round, then fast forward | 2, 0.4 s | 3, 1.9 s | 2, 0.4 s | 3, 0.6 s |
| Sell the selected tower | 1, 0.6 s | 2, 1.5 s | 1, 0.2 s | 5, 0.7 s |
| Powers: use the third one | 7, 2.2 s | 6, 4.9 s | 6, 4.9 s | 10, 2.8 s |
| Main menu to a map on page 3, Hard, Standard | 13, 2.3 s | 18, 2.9 s | 11, 6.1 s | 13, 2.3 s |
| **All** | **88, 25.6 s** | **110, 67.7 s** | **88, 37.5 s** | **151, 35.0 s** |

- **B** is the easiest to learn and too slow for a late round: 15 s to upgrade five towers. But it always works, so it stays
  underneath A: everything can also be done with the hand, and a player who forgets a line of the sheet is never stuck.
- **C** is fast at abilities, and fails the test. Nobody remembers from a sheet which direction with which trigger is the Alchemist, and
  a slip buys or sells. Its upgrades are no quicker than A's.
- **D** is tidy but needs the most presses, and the player has to know which area they're in, which only a new highlight could show.
- **A** is the fastest overall and stays close to B in what there is to learn. Where it loses: a tower eleven tiles away (0.7 s
  behind C).

**The first design against the same test.** Kept, because each is one line on a sheet: hand on the left stick, jumping with the
right one, paths on the D-pad and tiny steps with a tower in hand, slow on LT, held sell. Dropped: the wheel, the ability layer on RT (twelve buttons to remember, and
letters on the screen to help), special on a tap of Y, LB walking outward, a tower that slides by
itself when let go.

## 4. Does a new player remember it?

| Line | Why it sticks |
|---|---|
| Left stick, A, B, Menu, everything in menus | the same in nearly every game |
| D-pad | in the shop it goes where it points. With a tower selected the panel shows the three paths from top to bottom |
| RB / LB | next and previous, as with weapons and tabs. The shop marks the tower in hand and shows its name, so one press explains it |
| Right stick | the other stick moves too, in bigger steps; one push explains it |
| LT | nothing happens when it's pressed alone, so trying it is free |
| RT, X, Y, View, D-pad left | **these have to be learned**. RT and X come up every round. Y, View and D-pad left don't, and each has a button on the screen that the hand can press instead |

What a wrong guess does:

| Someone presses | expecting | and gets |
|---|---|---|
| RT | "fire", to place the tower | the hand jumps to the abilities, the tower stays in hand; B or the stick goes back |
| Y | something other than selling | nothing: it has to be held for half a second, and the hand goes to the panel's Sell button as it starts |
| D-pad with no tower selected | an upgrade | the hand goes to the shop. It takes nothing without A; B or the stick goes back |
| X | "reload", "use" | the round starts. As with Space on a keyboard; can't be undone |
| B, again and again | getting out | nothing once everything is closed. It never pauses, leaves or quits |
| LB, for the tower before | the one before | that one |
| a stick click | anything | nothing. They happen by accident, so they do nothing |

This is reasoning, not a test. The first thing to do with a real controller is to hand someone the sheet and watch.

## 5. How each part works

- **The hand** is the game's own cursor. Its speed goes by time, not by frames, and Cursor Speed in Settings > Advanced > Controller sets it. It's a
  little slower over a tower, and holds still for a moment as A goes down, since the thumb pushes the stick then. Full speed crosses the
  window in 1.1 s. Tried with a made-up thumb (three reaction times, four distances): 0.9 and 1.1 windows a second get there soonest,
  0.7 and 1.3 later, and a hand that speeds up while the stick is held overshoots and is no quicker, so it doesn't.
- **In a menu** outside a match the left stick and the D-pad go to everything that takes a click: buttons, switches, dropdowns and their
  lists, text fields, slider handles (the owner's idea).
  - A flick is one button. Held, it goes on about six a second. Up, down, left or right counts, whichever is strongest; with nothing that
    way, the stick's other direction. A stick that springs back past its middle doesn't count.
  - The hand glides, most of the way in a tenth of a second, starting and stopping softly, and several flicks run into one movement.
    It rests a little under the middle, so the finger points at the button and covers neither picture nor text.
  - A presses the button the hand is on or on its way to, at any moment. A frame sooner or later never makes a difference.
  - In a list that goes on out of sight, down goes to the next row and the list scrolls along until all of it shows. After the last
    row comes what's under the list. (Before, the hand left the list at the last row in sight.)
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
- **Placing**: A places where the ring shows it fits. Up to 4 units beside a spot that fits, it uses that spot; further off the tower
  stays in hand and the game says that it can't go there, as it does to a mouse. In Lock & Drop one A does both clicks.
- **Tight spots**: with something in hand the D-pad moves it one map unit a press, so a gap between two towers doesn't depend on a
  steady thumb. The upgrades it buys otherwise have no use then. (BTD6 on a controller moves in steps too coarse or too fast for some:
  the last complaint under Steam layouts in section 2.)
- **A jump can be followed.** The right stick, RT and the hand coming back move the pointer at once, so the next A is right at any moment.
  The hand that's drawn follows in about a tenth of a second, so the eye doesn't lose it (Stardew's players, section 2).
- **The hand comes back.** A tower taken from the shop, a Power, a Geraldo item or a target button leaves the hand at the side of the
  screen; it goes back to where it was on the map, where the next A is wanted.
- **Right stick**: near before far, ahead before to the side, once per push, five a second while held, and again when it's turned
  another way. It starts at the selected tower, or at the hand once that has left it. The weights come from 60 made-up bases of 8 to 40
  towers and a thumb that's 15 degrees off: one of the three nearest towers is hit in 82 of 100 pushes, the next three in 43 (the first
  weights: 80 and 29), and it takes 2.4 pushes from any tower to any other (2.7). While an ability or a Power is aimed only the hand jumps,
  and A aims. With a tower in hand it does nothing. In co-op it stays with your own towers. If the panel of the selected tower lies over the
  next one, that panel closes first, so the jump can't press Sell.
- **RT**: the hand goes to the first ability that's ready, then to the next ready one. A uses it, and the hand goes to the next that's
  ready, so RT A A A uses three. On the bar D-pad left and right go along it as in a menu, and round its ends, so the last of eight is
  two presses away. When there's none left, or on B, the hand goes back where it was. One that needs a target goes
  back at once, and the next A aims it. Pushing the left stick goes on from where the hand was, too, not from the bottom of the screen.
- **Y** goes to the panel's own Sell button, which shows the price, and sells after half a second. Let go before that, nothing is sold
  and the hand goes back, also when the game stutters just then.
- **An open menu or popup in a match** (Powers, Geraldo's shop, temple, names, sandbox numbers): the menu line of the sheet holds
  until it closes.
- **Everything else** (tower specials, collecting a bank, target points, camo priority, co-op cash, emotes, obstacles, map machines, mod
  buttons) is a button on the screen already: hand and A.
- **One mouse action needs Shift**: a click on a tower in the challenge editor that sets its path limits. Y held counts as Shift in the
  menus, so Y and A do it. It isn't on the sheet: nothing else needs it.
- **The screen stays on** while a controller is used. Systems only count the mouse and the keyboard, and would turn it off in a long match.
- **Unplugged** in the middle of something: what was held is let go without a click, the tower stays in hand, nothing is placed or
  sold. A single-player match pauses, unless the mouse or keyboard was used last.
- **Changing buttons**: in Settings > Advanced > Controller (the owner's choice, not in Hotkeys), made of that screen's own rows: Cursor
  Speed, Swap Sticks, a dead zone for each stick, Button Layout (Default puts the sheet back) and a row for each line of the sheet. Click a
  row, then press the button. A button that's taken swaps, the same button again takes it off. Hero has a row too and starts without a
  button. A and B stay press and back, and menus stay as they are, so nobody can lock themselves out.
- **Victory and defeat** come while a thumb may be on A. What was held is let go, and A chooses nothing there for half a second.
- **Flight sticks, throttles, pedals and wheels** are left alone: they count as controllers to the system, and one that rests off its
  centre would drag the hand along. Gamepads are those in SDL's list, and those the system itself says are one.
- **Mouse and controller** both work at any moment, with nothing to switch, because there's nothing on the screen to change.

**Checks:** every action is reached (section 1's table, by a button or the hand). Nothing urgent is more than two presses away except a
single ability in the middle of a long bar. Selling needs a hold, leaving a match goes through the pause menu, and the main menu's Escape,
which quits at once, is never sent. One stick, A and B are enough for the whole game, with either hand once the buttons can be
changed (build plan, 4).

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

## 8. Build plan

| | What | Then you can |
|---|---|---|
| 1 (#132) | Hand, A, B, LT, scrolling, Menu, Cursor Speed, plugging in and out | play everything, slowly |
| 2 (#133) | In a match: RB / LB, right stick, D-pad, RT, X, Y, View | play the sheet |
| 3 (#135) | Menus: D-pad from button to button, pages, popups, Steam's keyboard when a text field opens | use every menu without aiming, type on a Deck |
| 4 (#136) | Settings > Advanced > Controller: buttons, speed, sticks, dead zones; damaged settings | make it yours |
| 5 (#137) | The D-pad reaches switches, dropdowns and text fields too; the screen stays on | never need the stick in a menu |
| 6 (#138) | The right stick picks better and aims too, the hand comes back to the map, one click at a time | trust the jumps |
| 7 (#139) | Tiny steps on the D-pad, nothing chosen by accident as a match ends, flight sticks left alone | fill the tightest gap |
| 8 (#141) | In menus the left stick glides from button to button, and long lists scroll along | use the menus without aiming |
| 9 (#141) | In a match: jumps the eye can follow, D-pad left and right along the ability bar | see where the hand went, reach the last ability |
| 10 | The D-pad goes through the shop, row by row | pick a far tower without stepping past all the others |

## 9. Open questions, for a real controller

1. Is the default speed right, and LT's slowest?
2. Does the right stick go where people mean, in a crowded base?
3. Skipping what can't be bought: quick, or confusing because the order changes?
4. Is half a second right for selling, with only the hand to show it?
5. Which lines do people forget?
