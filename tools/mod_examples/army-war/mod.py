# Army War: whole squads instead of single towers, twenty bloons for each one, on a map four times larger.
#
# Build (from the repository's folder):
#   python -I tools/modsdk.py build tools/mod_examples/army-war/mod.py --out tools/mod_examples/army-war/mod.json
# mod.json beside this file is that build, ready to copy into the game's Mods folder.
#
# No number of the game's is in here: a squad's price comes from the player's own game data (what its
# members would cost one by one, divided by the size of a crowd).
mod = Mod("army-war", "Army War", api_version=2,
          description="Normal rounds as a zoomed out war. You buy squads, not towers: six mixed armies, each placed, "
                      "aimed, upgraded and sold as one. Every bloon is a crowd of twenty and every map is four times "
                      "larger. Your hero comes along at a soldier's price. Mouse wheel zooms, middle mouse button drags. On while this mod is enabled.")

# On the Mods screen, for finding the balance by playing: each bloon comes as CROWD that pay together what
# the one paid, a squad costs its members' prices divided by the same number, and the map is SCALE times larger.
CROWD = mod.setting("crowd", "Bloons for each one", default=20, min=1, max=40,
                    description="A squad's price goes with it: at 10 there are half as many bloons and squads cost twice as much.")
SCALE = mod.setting("map_size", "Map size", default=4, min=1, max=5, description="How many times larger the map is than the monkeys on it.")
# (At 100 a squad costs exactly what its members would. A crowd is worth more to it than that: every shot has
# another bloon behind the first, and the bloons spend longer beside it. The balance run in
# renderer/src/game/army_war_tests.rs, on made-up towers and rounds, came out level with single towers at about 200.)
PRICE = mod.setting("squad_price", "Squad prices (%)", default=200, min=25, max=400, step=25,
                    description="100: what its monkeys would cost one by one, shared out over the crowd. Higher is harder.")
army = dict(share=CROWD, price=PRICE)

# Paths: 0 Bigger (how many), 1 Stronger (everyone's tiers; past tier 3 only a few officers and one leader),
# 2 Special (one big thing a squad). Tier states are the game's: "302" is path 1 at 3 and path 3 at 2.
BIGGER, STRONGER, SPECIAL = 0, 1, 2
member = Mod.member
def crowd_of(tower, count, tiers, **more): return member(tower, count, tiers, count_by=BIGGER, tiers_by=STRONGER, **more)
def officers(tower, count, tiers):
    """`count` at Stronger 4 and the same at 5."""
    return member(tower, [0, 0, 0, 0, count], tiers, count_by=STRONGER, tiers_by=STRONGER)
def leader(tower, tiers): return member(tower, [0, 0, 0, 0, 0, 1], tiers, count_by=STRONGER, tiers_by=STRONGER)
def special(tower, count, tiers, **more): return member(tower, count, tiers, count_by=SPECIAL, tiers_by=SPECIAL, **more)

def bigger(names, counts, icons):
    return [(n, f"The squad grows to {c}.", i) for n, c, i in zip(names, counts, icons)]

infantry = mod.squad("infantry", "DartMonkey", title="Infantry", radius=30, **army, category="primary",
    description="Twenty dart and boomerang monkeys. Cheap, quick to place, good at everything small.",
    roster=[
        special("DartMonkey", [0, 0, 0, 0, 1], ["000", "000", "000", "000", "040", "050"]),
        special("SuperMonkey", [0, 1, 3], ["000", "000", "000", "002"]),
        leader("DartMonkey", "205"), leader("BoomerangMonkey", "502"),
        officers("BoomerangMonkey", 2, "402"), officers("DartMonkey", 4, "204"),
        crowd_of("BoomerangMonkey", [8, 9, 11, 14, 17, 20], ["000", "002", "202", "302"]),
        crowd_of("DartMonkey", [12, 16, 24, 40, 60, 80], ["000", "002", "022", "023"]),
    ],
    upgrades=(
        bigger(["Reinforcements", "Company", "Battalion", "Brigade", "The whole jungle"], [25, 35, 54, 77, 100],
               ["Sharp Shots", "Razor Sharp Shots", "Spike-o-pult", "Juggernaut", "Ultra-Juggernaut"]),
        [("Keen eyes", "Everyone sees further and hits camo bloons.", "Enhanced Eyesight"),
         ("Drilled", "Darts fly in threes and boomerangs cut deeper.", "Triple Shot"),
         ("Crossbows and glaives", "The whole crowd at tier 3.", "Crossbow"),
         ("Officers", "Four sharp shooters and two glaive throwers join.", "Sharp Shooter"),
         ("War heroes", "A Crossbow Master and a Glaive Lord lead them.", "Crossbow Master")],
        [("Super recruit", "A Super Monkey joins the squad.", "Laser Blasts"),
         ("Super trio", "Three Super Monkeys.", "Plasma Blasts"),
         ("Night vision trio", "Their range grows and they see camo bloons.", "Ultravision"),
         ("Fan club", "Ability: ten darts near the club's leader turn super for a while.", "Super Monkey Fan Club"),
         ("Plasma fan club", "Ability: twenty of them, with plasma.", "Plasma Monkey Fan Club")],
    ))

artillery = mod.squad("artillery", "BombShooter", title="Artillery", radius=30, **army, category="primary",
    description="Bomb shooters and mortars. Slow, but every shell lands in a crowd. Mortars find their own targets.",
    roster=[
        special("MortarMonkey", [0, 0, 0, 0, 1], ["000", "000", "000", "000", "042", "052"]),
        special("BombShooter", [0, 1, 3, 6], ["000", "030", "030", "032"]),
        leader("BombShooter", "205"), leader("MortarMonkey", "502"),
        officers("MortarMonkey", 2, "402"), officers("BombShooter", 3, "204"),
        crowd_of("BombShooter", [8, 10, 14, 22, 32, 42], ["000", "002", "202", "203"]),
        crowd_of("MortarMonkey", [4, 5, 7, 11, 16, 21], ["000", "002", "202", "302"]),
    ],
    upgrades=(
        bigger(["Second battery", "Gun line", "Grand battery", "Siege", "Every gun we have"], [15, 21, 33, 48, 63],
               ["Bigger Bombs", "Heavy Bombs", "Really Big Bombs", "Bloon Impact", "Bloon Crush"]),
        [("Frag and fire", "Shells throw fragments and set bloons alight.", "Frag Bombs"),
         ("Heavy shells", "Bigger, stronger blasts.", "Heavy Bombs"),
         ("Clusters", "Cluster bombs and shell shock: the whole crowd at tier 3.", "Cluster Bombs"),
         ("Officers", "Three recursive clusters and two big ones join.", "Recursive Cluster"),
         ("The big ones", "A Bomb Blitz and The Biggest One lead them.", "Bomb Blitz")],
        [("MOAB gun", "One gun made for blimps.", "MOAB Mauler"),
         ("MOAB battery", "Three of them.", "MOAB Assassin"),
         ("MOAB line", "Six, with fragments.", "MOAB Eliminator"),
         ("Barrage", "Ability: a mortar battery fires without a pause.", "Artillery Battery"),
         ("Pop and awe", "Ability: the whole map shakes.", "Pop and Awe")],
    ))

air_force = mod.squad("air-force", "MonkeyAce", title="Air Force", **army, category="military", radius=32,
    description="Aces and helicopters. They fly over everything, so where the airfield is hardly matters.",
    roster=[
        special("MonkeyAce", [0, 0, 0, 0, 1], ["000", "000", "000", "000", "042", "052"]),
        special("MonkeyAce", [0, 1, 3, 6], ["000", "030", "030", "032"]),
        leader("MonkeyAce", "205"), leader("HeliPilot", "520"),
        officers("HeliPilot", 1, "420"), officers("MonkeyAce", 2, "204"),
        crowd_of("MonkeyAce", [4, 5, 7, 11, 16, 21], ["000", "002", "202", "203"]),
        crowd_of("HeliPilot", [3, 4, 5, 8, 11, 14], ["000", "020", "220", "320"]),
    ],
    upgrades=(
        bigger(["Wingmen", "Squadron", "Wing", "Air fleet", "Black sky"], [9, 12, 19, 27, 35],
               ["Rapid Fire", "Lots More Darts", "Fighter Plane", "Operation: Dart Storm", "Sky Shredder"]),
        [("Flight school", "Tighter flying, faster engines, camo bloons seen from the helicopters.", "Sharper Darts"),
         ("More darts", "Every plane fires faster and more.", "Lots More Darts"),
         ("Never miss", "Seeking darts and razor rotors: the whole crowd at tier 3.", "Neva-Miss Targeting"),
         ("Officers", "Two Spectres and an Apache Dartship join.", "Spectre"),
         ("Sky fortress", "A Flying Fortress and an Apache Prime lead them.", "Flying Fortress")],
        [("Bomber", "A bomber ace joins.", "Bomber Ace"),
         ("Bomber flight", "Three of them.", "Exploding Pineapple"),
         ("Bomber wing", "Six, with better aim.", "Bomber Ace"),
         ("Ground zero", "Ability: one very large bomb.", "Ground Zero"),
         ("Tsar bomba", "Ability: a much larger one.", "Tsar Bomba")],
    ))

navy = mod.squad("navy", "MonkeySub", title="Navy", **army, category="military", radius=30,
    description="Subs and buccaneers. Strong for the money, but only on water.",
    roster=[
        special("MonkeySub", [0, 0, 0, 0, 1], ["000", "000", "000", "000", "042", "052"]),
        special("MonkeySub", [0, 1, 3, 6], ["000", "030", "030", "032"]),
        leader("MonkeySub", "205"), leader("MonkeyBuccaneer", "502"),
        officers("MonkeyBuccaneer", 1, "402"), officers("MonkeySub", 3, "204"),
        crowd_of("MonkeyBuccaneer", [4, 5, 7, 10, 14, 18], ["000", "002", "202", "302"]),
        crowd_of("MonkeySub", [8, 10, 14, 24, 34, 44], ["000", "002", "202", "203"]),
    ],
    upgrades=(
        bigger(["Patrol", "Flotilla", "Fleet", "Grand fleet", "Armada"], [15, 21, 34, 48, 62],
               ["Faster Shooting", "Double Shot", "Destroyer", "Aircraft Carrier", "Carrier Flagship"]),
        [("Lookouts", "Longer range, and the boats see camo bloons.", "Crow's Nest"),
         ("Twin guns", "Two shots where there was one.", "Twin Guns"),
         ("Triple guns", "Triple guns and destroyers: the whole crowd at tier 3.", "Triple Guns"),
         ("Officers", "Three armor piercing subs and an aircraft carrier join.", "Armor Piercing Darts"),
         ("Flagships", "A Sub Commander and a Carrier Flagship lead them.", "Sub Commander")],
        [("Missile sub", "A ballistic missile sub joins.", "Ballistic Missile"),
         ("Missile trio", "Three of them.", "Heat-tipped Darts"),
         ("Missile pack", "Six, with airburst darts.", "Ballistic Missile"),
         ("First strike", "Ability: one missile that breaks the strongest blimp.", "First Strike Capability"),
         ("Pre-emptive strike", "Every blimp is met by a missile as it comes in.", "Pre-Emptive Strike")],
    ))

mages = mod.squad("mages", "WizardMonkey", title="Mages", radius=30, **army, category="magic",
    description="Wizards, druids and a few ice monkeys. Dear, but they pop what darts can't.",
    roster=[
        special("IceMonkey", [0, 0, 0, 0, 1], ["000", "000", "000", "000", "042", "052"]),
        special("WizardMonkey", [0, 1, 3, 6], ["000", "030", "030", "032"]),
        leader("WizardMonkey", "502"), leader("Druid", "205"),
        officers("Druid", 2, "204"), officers("WizardMonkey", 3, "402"),
        crowd_of("IceMonkey", [2, 2, 3, 4, 5, 6], ["000", "002", "202", "302"]),
        crowd_of("Druid", [6, 8, 11, 17, 24, 32], ["000", "200", "202", "203"]),
        crowd_of("WizardMonkey", [8, 10, 14, 23, 33, 43], ["000", "002", "202", "302"]),
    ],
    upgrades=(
        bigger(["Apprentices", "Coven", "Academy", "Conclave", "Every mage there is"], [20, 28, 44, 62, 81],
               ["Guided Magic", "Arcane Blast", "Arcane Mastery", "Arcane Spike", "Archmage"]),
        [("Second sight", "The wizards see camo bloons and the druids crack lead ones.", "Monkey Sense"),
         ("Deeper magic", "Stronger bolts and thorns.", "Arcane Blast"),
         ("Mastery", "Arcane mastery, wrath and ice shards: the whole crowd at tier 3.", "Arcane Mastery"),
         ("Elders", "Three Arcane Spikes and two Poplust druids join.", "Arcane Spike"),
         ("Archmage", "An Archmage and an Avatar of Wrath lead them.", "Archmage")],
        [("Dragon", "A wizard with Dragon's Breath joins.", "Dragon's Breath"),
         ("Dragon trio", "Three of them.", "Wall of Fire"),
         ("Dragon pack", "Six, that see camo bloons.", "Dragon's Breath"),
         ("Snowstorm", "Ability: everything on the screen freezes.", "Snowstorm"),
         ("Absolute zero", "Ability: longer, and it speeds up every ice monkey.", "Absolute Zero")],
    ))

base_camp = mod.squad("base-camp", "MonkeyVillage", title="Base Camp", radius=30, **army, category="support",
    description="A village, alchemists and banana farms: money, and help for the squads around it.",
    roster=[
        # (Its reach is doubled: squads stand further apart than single towers.)
        special("MonkeyVillage", 1, ["000", "020", "220", "230", "240", "250"], reach=2.0),
        leader("BananaFarm", "205"), leader("Alchemist", "520"),
        officers("Alchemist", 1, "420"), officers("BananaFarm", 2, "204"),
        crowd_of("Alchemist", [3, 4, 5, 7, 9, 12], ["000", "200", "220", "320"]),
        crowd_of("BananaFarm", [6, 8, 11, 17, 24, 32], ["000", "002", "202", "203"]),
    ],
    upgrades=(
        bigger(["More huts", "Farmland", "Plantation", "Market town", "Banana republic"], [13, 17, 25, 34, 45],
               ["Increased Production", "Greater Production", "Banana Plantation", "Banana Research Facility", "Banana Central"]),
        [("Salvage", "Bananas nobody picks up pay more, and alchemists throw further.", "Banana Salvage"),
         ("Good harvest", "Bigger harvests, stronger acid.", "Greater Production"),
         ("Markets", "Farms pay by themselves, and alchemists brew for the squads near them.", "Marketplace"),
         ("Traders", "Two central markets and a Stronger Stimulant join.", "Central Market"),
         ("Wall Street", "Monkey Wall Street and a Permanent Brew lead them.", "Monkey Wall Street")],
        [("Radar", "Every squad in reach sees camo bloons.", "Radar Scanner"),
         ("War drums", "Every squad in reach attacks faster.", "Jungle Drums"),
         ("Intelligence", "Every squad in reach pops every bloon type.", "Monkey Intelligence Bureau"),
         ("Call to arms", "Ability: every squad in reach attacks much faster.", "Call to Arms"),
         ("Homeland", "Ability: every squad on the map does.", "Homeland Defense")],
    ))

# The hero comes too, alone, so it and its levels cost what a squad's member would: small change for one
# body that pops like one, with abilities and buffs that help the squads around it.
mod.shop_only([infantry, artillery, air_force, navy, mages, base_camp], hero_share=CROWD, hero_price=PRICE)
mod.crowd(CROWD, gap=0.03, moab_gap=0.25)
mod.world(SCALE, lanes=5, gap=11)
# (A squad is no single tower to fuse, and the survivors map has its own crowd and size.)
mod.conflict_with("fusion")
mod.conflict_with("monkey-squad")
