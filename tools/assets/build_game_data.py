"""Assemble the prototype's game.json from decoded game data.

Inputs (local, git-ignored): local_extracted/decoded/named/objects.jsonl,
local_extracted/decoded/values.json, local_extracted/data/round_sets.json,
local_extracted/data/bloon_mutator_data.json (optional),
local_extracted/maps/<key>/map.json, local_extracted/sprites/.

Usage: python -I tools/assets/build_game_data.py <local_extracted dir> <map key> <root GameModel index>
Writes <local_extracted>/game/game.json.
"""
import glob
import json
import re
import struct
import math
import os
import sys


# Towers whose attacks the prototype's rules cover (straight-travel projectiles, arc/parallel
# emissions, stationary rings, on-contact explosions and frags, instant shots, bounces, follow paths).
# Model types this file reads only through prefixes or fields, named here so tools/assets/official_mods.py
# (the BTD6 Mod Editor import, which scans this source for quoted type names) recognises them.
READ_THROUGH_TYPES = ("TargetFirstPrioCamoModel", "TargetLastPrioCamoModel", "TargetClosePrioCamoModel",
                      "TargetStrongPrioCamoModel", "WeaponModel", "SingleEmissionModel")

ROUND_SETS_EXPORTED = ("AlternateRoundSet", "MasteryModeRoundSet", "EnduranceRoundSet", "AcceleratedRoundSet",
                       "RogueRoundSet", "RogueBloonierSet", "RogueDenseSet", "RogueImmuneSet", "RogueLeadSet", "RoguePinkSet", "RoguePurpleSet")  # data "round_sets"
PLAYABLE = ["DartMonkey", "TackShooter", "BombShooter", "SniperMonkey", "BoomerangMonkey", "IceMonkey", "GlueGunner", "NinjaMonkey",
            "WizardMonkey", "SuperMonkey", "SpikeFactory", "BananaFarm", "MonkeyVillage", "Druid", "Alchemist", "Desperado",
            "MortarMonkey", "DartlingGunner", "EngineerMonkey", "HeliPilot", "MonkeyAce", "BeastHandler", "Skywarden", "MonkeySub", "MonkeyBuccaneer", "Mermonkey", "Bloonscrapper"]
# Heroes: TowerModels "<id>", "<id> 2" ... "<id> 20" with tiers [level, 0, 0]; levels come from XP.
HEROES = ["Quincy", "Gwendolin", "StrikerJones", "ObynGreenfoot", "CaptainChurchill", "Benjamin", "Ezili", "PatFusty",
          "Adora", "AdmiralBrickell", "Etienne", "Sauda", "Psi", "Geraldo", "Corvus", "Rosalia", "Silas", "DanDMonke"]
PLAYABLE += HEROES
# Base ids the official-mod importer adds (a TowerFamilyModel mod's copy "<rootId>_<source>": tools/assets/
# official_mods.py clone_family); exported like the playable towers.
EXTRA_TOWERS = [t for t in os.environ.get("RRBTD6_EXTRA_TOWERS", "").split(",") if t]
# The subset of those that copy a hero ("<rootId>_Quincy"): level towers "<id> 2".., a HeroModel, a `heroes` entry.
EXTRA_HEROES = [t for t in os.environ.get("RRBTD6_EXTRA_HEROES", "").split(",") if t]
HERO_IDS = HEROES + EXTRA_HEROES


# Map scenes' authoring components (Assets.Scripts.Unity.Towers.*) build_game_data's map_projectiles
# turns into models: Filters, ProjectileBehaviors, and ones on a projectile's GameObject that are neither.
SCENE_FILTERS = {"FilterMoab", "FilterAllExceptTarget", "FilterInvisible"}
SCENE_BEHAVIORS = {"ProjectileFilter", "Damage", "Age", "Slow", "SlowModifierForTag", "DamageModifierForBloonType",
                   "DamageModifierForRound", "TravelStrait", "TrackTarget", "ClearHitBloons", "RefreshPierce",
                   "CreateProjectileOnContact", "CreateEffectOnContact", "CreateSoundOnProjectileCollision"}
SCENE_NOT_BEHAVIORS = {"Effect", "SingleEmission"}
# BloonPropertyHelper.GetImmunitiesFromDamageType (.cctor @0x1804ddde0), as galvanize_chain's table.
DAMAGE_TYPE_IMMUNE = {"Sharp": 0x11, "Shatter": 1, "Explosion": 2, "Fire": 8, "Cold": 5, "Glacier": 4,
                      "Energy": 0x49, "Plasma": 0x48, "Frigid": 0xC, "Acid": 0x40, "Normal": 0}

# BloonOverlayClass's names in order (Il2Cpp.BloonOverlayClass; Invalid is -1).
OVERLAY_CLASSES = ['Red', 'Blue', 'Green', 'Yellow', 'Pink', 'White', 'RedRegrow', 'BlueRegrow', 'GreenRegrow', 'YellowRegrow', 'PinkRegrow', 'WhiteRegrow', 'Moab', 'Bfb', 'Zomg', 'Ddt', 'Bad', 'Bloonarius', 'Lych', 'MiniLych', 'Vortex', 'Dreadbloon', 'Blastapopoulos', 'Wild']

# TapTowerAbilityBehavior's static banned base ids (.cctor @0x180e5e170).
# Model types that have the field (a type's fields are all in the decode, zeros included; the packed
# decode leaves zero ones out, so a field's presence can't be tested: `"x" in f`).
OFFSET_ROTATION_TYPES = {"EmissionRotationOffDisplayModel", "EmissionRotationOffTowerDirectionModel",
                         "EmissionArcRotationOffTowerDirectionModel", "EmissionRotationOffDisplayOnEmitModel",
                         "EmissionArcRotationOffDisplayDirectionModel"}
CAN_AFFECT_TYPES = {"ActivateRangeSupportZoneModel", "ActivateDamageModifierSupportZoneModel"}
CAN_EFFECT_TYPES = {"ActivateAttackCollisionSupportZoneModel", "ActivateRicochetSupportZoneModel", "ActivateVisibilitySupportZoneModel",
                    "ActivateProjectileSpeedSupportZoneModel", "ActivateDamageBypassSupportZoneModel",
                    "ActivateTowerDamageSupportZoneModel", "ActivateRateSupportZoneModel", "ActivateIgnoreStunSupportZoneModel",
                    "ActivateTempTargetPrioSupportZoneModel", "ActivateSpreadSupportZoneModel", "ActivatePierceSupportZoneModel"}
SPELL_TYPES = {"CorvusSpellProjectileModel", "CorvusOnSpellEndEffectsModel", "SpearModel", "NourishmentModel", "RepelModel",
               "EchoModel", "HasteModel", "SoulBarrierModel", "TrampleModel", "FrostboundModel", "AggressionModel",
               "VisionModel", "EmberModel", "MalevolenceModel", "AncestralMightModel", "StormModel", "RecoveryModel",
               "OverloadModel"}
TAP_BANNED = {"EnergisingTotem", "Wizard-LordPhoenix", "Wizard-Phoenix", "TechBot", "TechBotPrime", "Pontoon",
              "PortableLake", "RareQuincyActionFigure", "GenieBottle", "SacrificialTotem", "TranceTotem", "CreepyIdol",
              "NaturesWardTotem", "AmbushBot", "Sentry", "SentryBoom", "HotSauceCreature", "UAV", "SentryCold",
              "SentryCrushing", "SentryEnergy", "SentryParagon", "SentryParagonBlue", "SentryParagonChild",
              "SentryParagonGreen", "SentryParagonRed", "Spirit-Tower", "BallOfLight-Tower", "BananaFarmer", "Drone",
              "DungeonStatue", "BuccaneerLesserPlane", "ParagonPowerTotem"}



def patrol_of(items, tobj):
    """PatrolPointsSettingModel in the tower's first attack holding one (the Bloonscrapper's "Patrol
    Points" target type, x-x-3+): `at`, its place among the attack's Target*Models (the target
    button's order), pointSwitchDistanceSquared and lockToInsideTowerRange
    (PatrolPointsSetting.GetTargetTypeCustomInputData 58.2 @0x181100370)."""
    for b in items(tobj["f"]["behaviors"]):
        if not b or b["type"] not in ("AttackModel", "AttackAirUnitModel"):
            continue
        at = 0
        for x in items(b["f"]["behaviors"]):
            if not x:
                continue
            if x["type"] == "PatrolPointsSettingModel":
                return {"at": at, "pointSwitchDistanceSquared": x["f"].get("pointSwitchDistanceSquared", 0.0),
                        "lockToInsideTowerRange": bool(x["f"].get("lockToInsideTowerRange"))}
            if any(x["type"].startswith("Target" + m) for m in ("First", "Last", "Close", "Strong")):
                at += 1
    return None

def main():
    root, map_key, root_idx = sys.argv[1], sys.argv[2], int(sys.argv[3])
    # Bloon mutators' IncreaseDamageFromTypeModel by mutator id (filled while exporting projectiles).
    type_bonus = {}
    objs = {}
    # RRBTD6_DECODED: another decoded set (apply_mk.py's Monkey Knowledge variant).
    decoded = os.environ.get("RRBTD6_DECODED") or os.path.join(root, "decoded")
    for line in open(os.path.join(decoded, "named", "objects.jsonl"), encoding="utf-8"):
        r = json.loads(line)
        objs[r["i"]] = r
    values = {int(k): v for k, v in json.load(open(os.path.join(decoded, "values.json"))).items()}
    # Display GUIDs whose prefab is an empty placeholder: the game draws nothing for them (the
    # renderer would otherwise draw its stand-in dart).
    try:
        catalog_prefabs = json.load(open(os.path.join(root, "catalog_prefabs.json"), encoding="utf-8"))
    except OSError:
        catalog_prefabs = {}
    try:
        catalog_sprites = json.load(open(os.path.join(root, "catalog_sprites.json"), encoding="utf-8"))
    except OSError:
        catalog_sprites = {}

    def sprite_ref(ref):
        """A SpriteReference (or its GUID) as the sprite's file name, without extension."""
        guid = ref.get("guidRef") if isinstance(ref, dict) else ref
        return os.path.splitext(catalog_sprites.get(guid, ""))[0] if isinstance(guid, str) else ""

    empty_displays = {g for g, n in catalog_prefabs.items() if n in ("Empty.prefab", "EmptyPrefab.prefab", "#EmptyAsset.prefab")}

    def pet_power(pf):
        """BeastHandlerPetModel's merge numbers (ContributionMutator.Mutate @0x181208b50)."""
        return {"tier": pf.get("tier", 0), "base": pf.get("basePower", 0), "max": pf.get("maxPower", 0),
                "enable": bool(pf.get("enableContribution")), "cd": pf.get("cooldownScaleRange", 0.0),
                "pierce": pf.get("pierceRange", 0), "damage": pf.get("damageRange", 0),
                "destroy": pf.get("destroyTimeScaleRangePiranha", 0.0),
                "knockback": pf.get("thrashKnockbackLifetimeRange", 0.0),
                "stun_div": pf.get("stunBonusDivideMicroraptor", 0.0),
                "grapple": pf.get("damageRangeGrappleGyrfalcon", 0),
                "speed": pf.get("speedRangeGyrfalcon", 0.0),
                # displayStepModels: the pet's look by power (Mutate: the valid display with the
                # highest percent <= (power - base) / (max - base); visual). Models under models/extra.
                "steps": [[prefab_name(st["f"].get("display")), st["f"].get("percent", 0.0), prefab_name(st["f"].get("projectileDisplay"))]
                          for st in items(pf.get("displayStepModels")) if st and st.get("f")]}

    def deref(v):
        if isinstance(v, dict) and "$ref" in v:
            i = v["$ref"]
            if i in objs:
                return objs[i]
            return values.get(i)
        return v

    def items(v):
        """Elements of a referenced array/list: objects or plain values."""
        c = deref(v)
        if c is None:
            return []
        if isinstance(c, list):
            return c
        if isinstance(c, dict) and "items" in c:
            return [objs.get(i) if i in objs else values.get(i) for i in c["items"] if i]
        return []

    def zone_of(zf):
        """SlowBloonsZoneModel / ActivateSlowZoneOnAbilityModel fields (the same FilterBloon)."""
        return {"radius": zf["zoneRadius"], "bind": zf.get("bindRadiusToTowerRange", False),
                "offset": zf.get("radiusOffset", 0.0), "scale": zf.get("speedScale", 1.0),
                "id": zf.get("mutationId") or "",
                "tag": zf.get("bloonTag") or "",
                "tags": [t for t in items(zf.get("bloonTags")) if isinstance(t, str)],
                "inclusive": zf.get("inclusive", False),
                "exclude_tags": [x["f"]["tag"] for x in items(zf.get("filters"))
                                 if x and x["type"] == "FilterOutTagModel"]
                + ["Moabs" for x in items(zf.get("filters")) if x and x["type"] == "FilterMoabModel" and x["f"].get("flip")]
                # (An inclusive FilterWithTagsModel leaves those out, as on attacks:
                # Silas's SlowAura skips White / Moabs / Zebra; recording silas_l10_r40
                # rt 98, a MOAB 29.2 from him at full speed.)
                + [t for x in items(zf.get("filters")) if x and x["type"] == "FilterWithTagsModel" and x["f"].get("inclusive")
                   for t in (deref(x["f"].get("tags")) or []) if isinstance(t, str)],
                "camo": not any(x and x["type"] == "FilterInvisibleModel" and x["f"].get("isActive", False)
                                for x in items(zf.get("filters")))}

    # AudioClip GUID -> clip name (catalog_audio.py); SoundModel.assetId and the bloon sound ids use it.
    audio_path = os.path.join(root, "catalog_audio.json")
    audio = json.load(open(audio_path)) if os.path.exists(audio_path) else {}

    def snd(v):
        o = deref(v)
        g = o["f"].get("assetId") if isinstance(o, dict) and o.get("type") == "SoundModel" else o
        n = audio.get(g) if isinstance(g, str) else None
        return os.path.splitext(n)[0] if n else None

    def sounds(b, keys):
        """Clip names in fields `keys` of behaviour `b` (SoundModel refs or GUID strings / lists)."""
        out = []
        for k in keys:
            v = b["f"].get(k)
            dv = deref(v)
            for x in (items(v) if isinstance(dv, list) or (isinstance(dv, dict) and "items" in dv) else [v]):
                s = snd(x)
                if s:
                    out.append(s)
        return out

    def behavior_sounds(behaviors, kind, keys):
        return [s for b in behaviors if b and b["type"] == kind for s in sounds(b, keys)]

    SOUND_KEYS = ["sound", "sound1", "sound2", "sound3", "sound4", "sound5"]

    # Display GUID -> prefab (catalog_audio.py ... prefab): MOAB-class bloons are 3D prefabs.
    prefab_path = os.path.join(root, "catalog_prefabs.json")
    prefabs = json.load(open(prefab_path)) if os.path.exists(prefab_path) else {}

    # Keyed GUIDs (catalog_guids.py) first: catalog_prefabs.json is one entry off for those
    # (INFERRED from tower displays); it is right for the keys catalog_guids.py misses.
    guid_path = os.path.join(root, "catalog_guids.json")
    keyed = json.load(open(guid_path)) if os.path.exists(guid_path) else {}

    # HYPOTHESIS P-CATSHIFT: where catalog_prefabs.json is shifted (the next GUID's keyed name
    # disagrees with its catalog name), a GUID's prefab is the next entry's catalog name.
    plist = list(prefabs.items())
    shifted = {}
    for (g, _), (g2, n2) in zip(plist, plist[1:]):
        if g not in keyed and g2 in keyed and keyed[g2] != n2:
            shifted[g] = n2

    def prefab_name(guid):
        n = keyed.get(guid or "") or shifted.get(guid or "") or prefabs.get(guid or "") or ""
        return n[:-len(".prefab")] if n.endswith(".prefab") else None

    def fx_list(behaviors, *kinds):
        """[effect prefab name, scale] of each behaviour of these types: its effectModel's
        assetId (EffectModel) as a particle effect under local_extracted/effects."""
        out = []
        for b in behaviors:
            if b and any(b["type"] == k or b["type"].endswith("_" + k) for k in kinds):
                em = deref(b["f"].get("effectModel"))
                name = prefab_name(em["f"].get("assetId")) if em else None
                if name:
                    out.append([name, em["f"].get("scale", 1.0) or 1.0])
                # The projectile CreateEffectOnExpireModel / CreateEffectOnExhaustedModel can hold
                # the effect as their own assetId with no effectModel (Monkey Sub 030+'s missiles'
                # ExplosionLarge, Spike Factory mines, Wall of Fire's exit: audit_dropped_displays.py).
                elif b["f"].get("assetId") and prefab_name(b["f"]["assetId"]):
                    out.append([prefab_name(b["f"]["assetId"]), 1.0])
        return out

    def blazing_one(ref):
        em = deref(ref)
        n = prefab_name(em["f"].get("assetId")) if em else None
        return [n, em["f"].get("scale", 1.0) or 1.0] if n else None

    def line_fx(f):
        def one(k):
            em = deref(f.get(k))
            n = prefab_name(em["f"].get("assetId")) if em else None
            return [n, em["f"].get("scale", 1.0) or 1.0] if n else None
        out = {"start": one("effectAtStartModel"), "end": one("effectAtEndModel"), "hit": one("effectAtCollision"),
               "max_hits": f.get("maxCollisionEffects", 0)}
        return out if out["start"] or out["end"] or out["hit"] else None

    def model3d(guid):
        n = prefab_name(guid) or ""
        return n if "3D" in n else None

    sprites = set(os.path.splitext(f)[0] for f in os.listdir(os.path.join(root, "sprites", "Bloons")))
    icons = set(os.path.splitext(f)[0] for f in os.listdir(os.path.join(root, "sprites", "UiBloonIcons")))

    # GameModel.bloons order: ProgressiveDifficultyManager.ChangeCeramicsAndChildren walks it.
    game_model = next(r for r in objs.values() if r["type"] == "GameModel")
    model_index = {b["f"]["id"]: k for k, b in enumerate(items(game_model["f"].get("bloons"))) if b}
    bloons = {}
    for r in objs.values():
        if r["type"] != "BloonModel":
            continue
        f = r["f"]
        children = []
        for b in items(f.get("behaviors")):
            if b and b.get("type") == "SpawnChildrenModel":
                children = items(b["f"].get("children"))
        sprite = f["id"] if f["id"] in sprites else None
        icon = f.get("icon") or ""
        icon_name = icon.split("[")[-1].rstrip("]") if "[" in icon else None
        bbs = items(f.get("behaviors"))
        pe = next((b["f"] for b in bbs if b and b["type"] == "PopEffectModel"), None)
        pop_sound = None
        if pe:
            names = [s for s in (snd(pe.get(f"soundEffect{k}Id")) for k in range(1, 5)) if s]
            if names:
                pop_sound = {"names": names, "group": pe.get("soundEffectGroupID") or "", "limit": pe.get("soundEffectGroupLimit", 1),
                             "frames": pe.get("soundEffectTimeDelay", 0), "frames_ff": pe.get("soundEffectTimeDelayFF", 0)}
        bloons[f["id"]] = {
            "model": model3d(f.get("display")),
            "damage_models": [{"model": model3d(x["f"].get("displayPath")), "health": x["f"]["healthPercent"]}
                              for x in items(f.get("damageDisplayStates")) if x and model3d(x["f"].get("displayPath"))],
            "pop_sound": pop_sound,
            "hit_sounds": [s for b in bbs if b and b["type"] == "CreateSoundOnDamageBloonModel"
                           for s in sounds(b, ["sounds"])],
            "speed": f["speed"], "maxHealth": f["maxHealth"], "radius": f["radius"],
            # BloonModel.danger: what Strong targeting ranks by (Path.FindBestBloon).
            "danger": f.get("danger", 0.0),
            "isMoab": f["isMoab"], "isBoss": bool(f.get("isBoss", False)), "isCamo": f["isCamo"], "leakDamage": f["leakDamage"], "baseId": f.get("baseId") or "",
            "bloonProperties": f.get("bloonProperties", 0), "tags": items(f.get("tags")),
            # DistributeCashModel.cash, what a layer pays (GetCashForLayers: cash + additionalCash);
            # only when not 1 (the Dreadbloon's rocks and the bosses have 0). A field left out of the
            # decoded record is its C# default (0): the packed decode drops zero floats, so a boss's
            # DistributeCashModel can come through as {} (game_data 33 lost the bosses' 0).
            **({"cash": dc.get("cash", 0.0)} if (dc := next((b["f"] for b in bbs if b and b["type"] == "DistributeCashModel"), None)) is not None and dc.get("cash", 0.0) != 1.0 else {}),
            "layerNumber": f["layerNumber"], "children": children,
            "index": model_index.get(f["id"], len(model_index)),
            "isFixedMaxHealth": bool(f.get("isFixedMaxHealth", False)),
            # BadImmunityModel (BAD): no PushBack, and BloonMutatorData's mutators are kept off.
            "badImmunity": any(b and b["type"] == "BadImmunityModel" for b in items(f.get("behaviors"))),
            # CollisionGroupModel.collisionGroup (MOAB-class): circles (offset x, offset y, radius)
            # in the bloon's own frame, offset y along its heading (Targetting.CanHitMoab).
            "circles": [[c["f"].get("?None@0", 0.0), c["f"].get("offset", 0.0), c["f"].get("radius", 0.0)]
                        for c in items((deref(f.get("collisionGroup")) or {}).get("f", {}).get("collisionGroup"))
                        if c and c.get("type") == "CollisionGroupData"],
            # BloonModel.rotateToFollowPath: Bloon.UpdatePositionAlongTrack turns it towards the
            # path's heading (Math.LerpAngle by TotalSpeedFrames x 0.5) as it moves.
            "rotateToFollowPath": bool(f.get("rotateToFollowPath", False)),
            # BloonModel.overlayClass (enum BloonOverlayClass: Invalid -1, Red 0 .. Wild 23): whose
            # overlay prefabs a mutator's overlayType shows on it ("<class><overlayType>", e.g.
            # WhiteRegrowGlueBasic; MiniLych's are LychMini...).
            "overlayClass": OVERLAY_CLASSES[f.get("overlayClass", 0)] if 0 <= f.get("overlayClass", 0) < len(OVERLAY_CLASSES) else "",
            # BloonModel.distributeDamageToChildren: damage past its layer may go on to its children.
            "distributeDamageToChildren": bool(f.get("distributeDamageToChildren", False)),
            # GrowModel (regrow bloons): becomes growToId every `rate` seconds, up to its ceiling.
            "grow": next(({"to": b["f"].get("growToId") or "", "rate": b["f"].get("rate", 3.0),
                           "child_color": b["f"].get("overrideChildWithColor") or None}
                          for b in bbs if b and b["type"] == "GrowModel"), None),
            "sprite": ("Bloons/" + sprite) if sprite else
                      (("UiBloonIcons/" + icon_name) if icon_name in icons else None),
        }

    # FreeplayBloonGroupModel (rounds past the round set, FreeplayRoundManager.GetRoundEmissions):
    # each group's bloons spread over its BloonGroupModel start..end (frames -> seconds here),
    # the rounds it may appear in, and its score (FreeplayBloonGroupModel.CalculateScore,
    # VERIFIED-DISASM @0x10d7110: a stored score if set, else the sum of each emission's
    # BloonModel.GetTotalLeakDamage x (1 + 0.1 per "Camo" / "Grow" tag), times 0.8 / 1 / 1.1 /
    # 1.4 / 1.8 by how tightly spaced it is).
    raw_bloons = {r["f"]["id"]: r["f"] for r in objs.values() if r["type"] == "BloonModel"}
    leak_cache = {}

    def total_leak(bid):
        # BloonModel.GetTotalLeakDamage (VERIFIED-DISASM @0x1154820): leakDamageSet if above 0,
        # else leakDamage + the children's totals; x leakDamageMultiplier, rounded half to even.
        if bid not in leak_cache:
            f = raw_bloons.get(bid) or {}
            t = f.get("leakDamageSet", 0.0)
            if not t > 0:
                t = f.get("leakDamage", 0.0) + sum(total_leak(c) for c in bloons.get(bid, {}).get("children", []))
            leak_cache[bid] = float(round(t * f.get("leakDamageMultiplier", 1.0)))
        return leak_cache[bid]

    def freeplay_groups():
        out = []
        # GameModel.freeplayGroups order: the seeded shuffle starts from it.
        gm = next(r for r in objs.values() if r["type"] == "GameModel")
        for r in items(gm["f"].get("freeplayGroups")):
            if not r or r["type"] != "FreeplayBloonGroupModel":
                continue
            f = r["f"]
            g = deref(f.get("group"))
            if not g:
                continue
            g = g["f"]
            n, start, end = int(g["count"]), g["start"], g["end"]
            bounds = [list(b) for b in (deref(f.get("bounds")) or []) if isinstance(b, list)]
            score = f.get("score", 0.0)
            if not score > 0:
                times = [start + (end - start) * 0.5] if n == 1 else [start + (end - start) / (n - 1) * i for i in range(n)]
                tags = items(raw_bloons.get(g["bloon"], {}).get("tags"))
                mult = 1.0 + 0.1 * sum(1 for t in tags if t in ("Grow", "Camo"))
                score = total_leak(g["bloon"]) * mult * n
                if n > 1:
                    d = max(times) / 60.0 / n
                    score *= 0.8 if d >= 1.0 else 1.0 if d >= 0.5 else 1.1 if d >= 0.1 else 1.4 if d >= 0.08 else 1.8
            out.append({"bloon": g["bloon"], "count": n, "start": start / 60.0, "duration": (end - start) / 60.0,
                        "bounds": bounds, "score": score, "name": f.get("_name", "")})
        return out

    def tag_mod(b):
        return {"tag": b["f"]["tag"], "mult": b["f"]["damageMultiplier"], "add": b["f"]["damageAddative"],
                "all": bool(b["f"].get("mustIncludeAllTags"))}

    def sauda_mods(ms):
        """SaudaAfflictionDamageModifierModels as tag modifiers. Their lv19 part (P-SAUDALV19):
        GetDamageAdditive (VERIFIED-DECOMP 58.2 @0x180ffe880) adds lv19NonMoabBonus / lv19MoabBonus (by
        BloonModel.isMoab) once the first lv19BloonTags tag HasAfflictionTag (@0x180ffeeb0: Moabs / Camo /
        Fortified / Grow the model's flags, else HasTag; the clone's bloon tags carry those). Their lv7 /
        lv11 mutator bonuses as `sauda` (P-SAUDALV7: lv7Tags, [lv7NonMoabBonus, lv7MoabBonus],
        lv11ExcludeTags, [lv11NonMoabBonus, lv11MoabBonus]; the tag lists split at ',' and trimmed)."""
        def split(t):
            return [x.strip() for x in (t or "").split(",") if x.strip()]
        out = []
        for m in ms:
            if not (m and m["type"] == "SaudaAfflictionDamageModifierModel"):
                continue
            f = m["f"]
            sa = {"lv7_tags": split(f.get("lv7Tags")), "lv7": [f.get("lv7NonMoabBonus", 0.0), f.get("lv7MoabBonus", 0.0)],
                  "lv11_exclude": split(f.get("lv11ExcludeTags")),
                  "lv11": [f.get("lv11NonMoabBonus", 0.0), f.get("lv11MoabBonus", 0.0)]}
            has7 = sa["lv7_tags"] and any(sa["lv7"])
            if not (f.get("lv19BloonTags") or has7 or any(sa["lv11"])):
                continue
            # (No lv19 tags: an empty tag matches every bloon, with nothing added.)
            out.append({"tag": f.get("lv19BloonTags") or "", "mult": 1.0, "add": f.get("lv19NonMoabBonus", 0.0),
                        "moab_add": f.get("lv19MoabBonus", 0.0), "all": False, "sauda": sa})
        return out

    def brew(pobj, extra_ignore):
        """AddAcidicMixtureToProjectileModel / AddBerserkerBrewToProjectileModel on a brew shot."""
        for x in items(pobj["f"]["behaviors"]):
            if not x or x["type"] not in ("AddAcidicMixtureToProjectileModel", "AddBerserkerBrewToProjectileModel"):
                continue
            bf = x["f"]
            acid = x["type"] == "AddAcidicMixtureToProjectileModel"
            ignore = [s.strip() for s in ((bf.get("ignoreList") or "") + "," + extra_ignore).split(",") if s.strip()]
            return {"kind": "acid" if acid else "berserk", "id": bf.get("mutationId") or x["type"],
                    "replaces": [s.strip() for s in (bf.get("mutatorsToRemove") or "").split(",") if s.strip()],
                    "shots": int(min(bf.get("cap", 1), 2**31)), "lifespan": 0.0 if acid else bf.get("lifespan", -1.0),
                    # AcidicMixtureCheckModel / BerserkerBrewCheckModel.maxCount: the shots a new brew
                    # gives (and what a re-brew adds, up to cap).
                    "max_count": next((int(m["f"].get("maxCount", 0)) for m in items(deref(bf.get("towerBehaviors"))) if m and m["type"] in ("AcidicMixtureCheckModel", "BerserkerBrewCheckModel")), 0),
                    "damage": 0.0 if acid else bf.get("damageUp", 0.0), "pierce": 0.0 if acid else bf.get("pierceUp", 0.0),
                    "rate": 0.0 if acid else bf.get("rateUp", 0.0), "range": 0.0 if acid else bf.get("rangeUp", 0.0),
                    "tag_mods": [tag_mod(m) for m in items(deref(bf.get("projBehaviors"))) if m and m["type"] == "DamageModifierForTagModel"]
                    if acid else [],
                    "ignore": ignore,
                    # .ctor (@0x1811b8720 / @0x1811bbd20): BuffIndicatorModel(buffLocsName,
                    # buffIconName), maxStackSize 0, on the brew's mutator.
                    "buff_icon": bf.get("buffIconName") or None, "buff_name": bf.get("buffLocsName") or ""}
        return None

    # LinkProjectileRadiusToTowerRange.OnRangeChanged (VERIFIED-DISASM @0xd34730): the linked
    # ProjectileModel's radius is the tower model's range + projectileRadiusOffset.
    radius_link = {}

    def footprint(f):
        """TowerModel.footprint (+0xb8) for Map.CanPlace / OverlapsOtherEntity: a
        RectangleFootprintModel's xWidth / yWidth (else a circle of the tower's radius), and
        FootprintModel.doesntBlockTowerPlacement / ignoresTowerOverlap."""
        fp = deref(f.get("footprint"))
        if not fp:
            return None
        ff = fp["f"]
        return {"rect": [ff.get("xWidth", 0.0), ff.get("yWidth", 0.0)] if fp.get("type") == "RectangleFootprintModel" else None,
                "no_block": bool(ff.get("doesntBlockTowerPlacement")), "ignore_overlap": bool(ff.get("ignoresTowerOverlap"))}

    def immunity_bypass(pb):
        flags = {"Lead": 1, "Black": 2, "White": 4, "Purple": 8, "Frozen": 16}
        m = 0
        for x in pb.get("DamageImmunityBypassModel") or []:
            for k, v in (x.get("f") or {}).items():
                if isinstance(v, str) and not k.startswith("_"):
                    for part in v.replace(",", " ").split():
                        m |= flags.get(part, 0)
        return m

    def projectile(pobj, depth=0):
        """Generic projectile description (recursive for sub-projectiles)."""
        f = pobj["f"]
        pb = {}
        for b in items(f["behaviors"]):
            if b:
                pb.setdefault(b["type"], []).append(b)
        # DamageInRingRadiusModel is a DamageModel (Mortar's Shockwave) whose Collide
        # (VERIFIED-DISASM @0xcb1950) only damages at a distance >= radius x innerRingRadius.
        ring = pb.get("DamageInRingRadiusModel")
        if ring and not pb.get("DamageModel"):
            pb["DamageModel"] = ring
        dmg = (pb.get("DamageModel") or [{"f": {}}])[0]["f"]
        # WallOfTreesModel (Obyn's Wall of Trees): WallOfTrees.Collide (VERIFIED-DECOMP @0x180cf7240)
        # adds the bloon's leak RBE and layers, then Bloon.Damage with a huge amount: the bloon is
        # eaten (recording obyn_l10_r40 rt 1995: a Blue at 0 health). STAND-IN: the cash payout at
        # rbeCapacity (EmitCash) and FilterCollision's MOAB rule past it aren't ported.
        if pb.get("WallOfTreesModel") and not pb.get("DamageModel"):
            # (Collide's Bloon.Damage passes distributeToChildren and overrideDistributeBlocker true,
            # VERIFIED-DECOMP @0x180cf7240 against the Damage signature: a MOAB walks in and is gone
            # with its children; recording map_middleoftheroad_obyn_l10_r40 rt 1269.)
            dmg = {"damage": 9999999.0, "immuneBloonProperties": 0, "distributeToChildren": True, "overrideDistributeBlocker": True}
        # WallOfTrees.FilterCollision (VERIFIED-DECOMP @0x180cf7890): past rbeCapacity a MOAB-class
        # bloon is refused (recording obyn_l11_r60 rt 401: a BFB walks through the wall).
        wall_cap = pb["WallOfTreesModel"][0]["f"].get("rbeCapacity") if pb.get("WallOfTreesModel") else None
        ts = (pb.get("TravelStraitModel") or [{"f": {}}])[0]["f"]
        age = (pb.get("AgeModel") or [{"f": {}}])[0]["f"]
        if not age and pb.get("AgeRandomModel"):
            # (Its lifespan is drawn per shot: "age_random"; the middle value is only the display's.)
            ar = pb["AgeRandomModel"][0]["f"]
            age = dict(ar, lifespan=(ar.get("minLifespan", 0.0) + ar.get("maxLifespan", 0.0)) / 2)
        disp = (pb.get("DisplayModel") or [{"f": {}}])[0]["f"]
        if not ts and pb.get("TravelCurvyModel"):
            # TravelCurvy.Process (VERIFIED-DISASM @0xcf5fc0): swings the rotation within
            # +-maxTurnAngle by turnRatePerFrame, which isn't serialized (0): straight travel
            # (Dartling's Rocket Storm rockets).
            ts = pb["TravelCurvyModel"][0]["f"]
        if not ts and pb.get("TravelStraitSlowdownModel"):
            # TravelStraitSlowdown.Process (VERIFIED-DISASM @0xcf65c0) replaces TravelStrait's: no
            # lifespan, it expires at maxDistance (`slowdown` below).
            sd = pb["TravelStraitSlowdownModel"][0]["f"]
            ts = {"speed": sd["speed"], "lifespan": 99999.0}
        sdm = (pb.get("TravelStraitSlowdownModel") or [{"f": None}])[0]["f"]
        slowdown = [sdm.get("slowdownSpeed", 0.0), sdm.get("minSpeed", 0.0), sdm.get("maxDistance", 0.0), sdm.get("lifespan", 0.0)] if sdm else None
        # Hero homing shots (AdoraTrackTargetModel, SilasTrackTargetModel) accelerate from
        # minimumSpeed to maximumSpeed while turning `rotation` degrees per frame. STAND-IN
        # P-HEROTRACK: constant maximumSpeed, seeking like TrackTargetModel.
        hero_track = next((pb[k][0]["f"] for k in ("AdoraTrackTargetModel", "SilasTrackTargetModel") if pb.get(k)), None)
        if not ts and hero_track:
            # (AdoraTrackTarget moves the shot itself (Game::adora_step): with no TravelStrait of
            # its own nothing else does; recording adora_l03_r20, Adora's bolt 6 a frame at 360.)
            # (SilasTrackTarget likewise: Game::silas_step.)
            ts = {"speed": 0.0,
                  "lifespan": hero_track.get("lifespan") or age.get("lifespan") or 3.0}
        random_range = None
        if not ts and pb.get("RandomRangeTravelStraitModel"):
            # RandomRangeTravelStrait.Initialise draws its lifespan (random_range); the midpoint here
            # is only the static value.
            rr = pb["RandomRangeTravelStraitModel"][0]["f"]
            ts = {"speed": rr["speed"], "lifespan": (rr["minRange"] + rr["maxRange"]) / 2 / rr["speed"]}
            random_range = [rr["minRange"], rr["maxRange"], rr["speed"]]
        filters, exclude_bloons, exclude_tags, require_tags = [], [], [], []
        skip_mutated, need_mutated = [], []
        glue_filter, skip_frozen, cant_hit = 0, False, 0
        cant_hit_immune = None
        cant_moab = False
        filter_chance = None
        cone_angle = None
        out_require_effects = None
        for fm in pb.get("ProjectileFilterModel", []):
            for x in items(fm["f"]["filters"]):
                if x:
                    # (An inactive FilterInvisible passes everything: FilterBloon @0xc1fb70.)
                    if not (x["type"] == "FilterInvisibleModel" and not x["f"].get("isActive", False)):
                        filters.append(x["type"])
                    # FilterBloonIfDamageTypeModel: passes through bloons with these properties
                    # that its damage can't hurt.
                    if x["type"] == "FilterBloonIfDamageTypeModel":
                        cant_hit |= x["f"].get("ifCantHitBloonProperties", 0)
                        # P-CANTHITDMG (VERIFIED-DECOMP FilterBloonIfDamageType.FilterBloon @0x180e16310,
                        # 58.2): the model's own damageModel (+0x38), when set, gives the immunities, not
                        # the projectile's (the Bloonscrapper's shredHit: Metal Muncher's 0 lets it take Leads).
                        fdm = deref(x["f"].get("damageModel"))
                        if fdm:
                            cant_hit_immune = (cant_hit_immune or 0) | (fdm.get("f") or {}).get("immuneBloonProperties", 0)
                    # FilterWithChance.FilterBloon (VERIFIED-DISASM @0x180c408a0): passes when
                    # filterChance > Simulation.syncedRandom.NextDouble(), one draw per bloon it's asked about.
                    if x["type"] == "FilterWithChanceModel":
                        filter_chance = x["f"].get("filterChance", 1.0)
                    # FilterConeAngleModel (58.0, the Bloonscrapper's suction): angle (degrees), inclusive.
                    if x["type"] == "FilterConeAngleModel":
                        cone_angle = [x["f"].get("angle", 0.0), bool(x["f"].get("inclusive", True))]
                    if x["type"] == "FilterOutBloonModel":
                        exclude_bloons.append(x["f"]["bloonId"])
                    if x["type"] == "FilterOutTagModel":
                        exclude_tags.append(x["f"]["tag"])
                    # FilterWithTag.FilterBloon (VERIFIED-DISASM @0xc5fbc0): the tag (moabTag:
                    # MOAB-class) must be there, or with inclusive must not (Mortar's MoabBurn).
                    if x["type"] == "FilterWithTagModel" and (x["f"].get("moabTag") or x["f"].get("tag")):
                        t = "Moabs" if x["f"].get("moabTag") else x["f"]["tag"]
                        (exclude_tags if x["f"].get("inclusive") else require_tags).append(t)
                    # FilterWithTagsModel: FilterWithTags.FilterBloon (VERIFIED-DECOMP @0x180c40e00):
                    # a bloon with any of the tags passes, with inclusive one with none of them (Psi
                    # 10's BaseProjectileSplash: Ceramic / Moabs / Golden / Boss / Frontier out, so its
                    # CollisionChecker grid margin is 0: recording psi_l10_r40 rt 1958).
                    if x["type"] == "FilterWithTagsModel":
                        tags = [t for t in (deref(x["f"].get("tags")) or []) if isinstance(t, str)]
                        # (Any of them: one "A|B" entry in require_tags, whose entries must all
                        # hold; Ezili's Heartstopper ["Grow", "Purple"], recording types_t17/ezili_l10_t17.)
                        if x["f"].get("inclusive"):
                            exclude_tags.extend(tags)
                        elif tags:
                            require_tags.append("|".join(tags))
                    # FilterMoabModel: MOAB-class only (flip: MOAB-class out); the Ninja Paragon's
                    # sticky bomb, aimed at a DDT that pops into a Ceramic, flies on through it to
                    # its lifespan (recording combo7_ninja_paragon_mk rt 847-875).
                    if x["type"] == "FilterMoabModel":
                        (exclude_tags if x["f"].get("flip") else require_tags).append("Moabs")
                    # Projectile.CalcCantTargetMoab (VERIFIED-DECOMP 58.1 @0x180fb3de0): any filter's
                    # CantTargetMoab sets cantHitMoab, and CollisionChecker.Process (@0x181276b00) then
                    # queries the BloonGrid with pad 0 instead of 40. FilterOutTag @0x180f4a9e0: tag
                    # "Moabs"; FilterWithTag @0x180f4bc20: moabTag ? inclusive : false; FilterWithTags
                    # 58.2 @0x180f326b0 (VERIFIED-DECOMP): a tag "Moabs" / "Purple" (named), any tag
                    # BloonType.IsMoab (.cctor @0x1814c06e0: Moab, Bfb, Zomg, Ddt, Bad) (typed); inclusive
                    # ? named : !named && !typed (58.1 @0x180f4bf30 had inclusive ? named || typed: the
                    # Ice Wall's inclusive ["Bad"] now queries with margin 40, recording
                    # _canary582/silas_l20_r80 rt 617, the ZOMG meets it 35 away); FilterMoab @0x180f49880: flip.
                    t = x["type"]
                    if t == "FilterOutTagModel" and x["f"].get("tag") == "Moabs":
                        cant_moab = True
                    if t == "FilterWithTagModel" and x["f"].get("moabTag") and x["f"].get("inclusive"):
                        cant_moab = True
                    if t == "FilterWithTagsModel":
                        tg = [g for g in (deref(x["f"].get("tags")) or []) if isinstance(g, str)]
                        named = any(g in ("Moabs", "Purple") for g in tg)
                        typed = any(g in ("Moab", "Bfb", "Zomg", "Ddt", "Bad") for g in tg)
                        cant_moab |= named if x["f"].get("inclusive") else not (named or typed)
                    if t == "FilterMoabModel" and x["f"].get("flip"):
                        cant_moab = True
                    if x["type"] == "FilterGlueLevelModel":
                        glue_filter = x["f"]["glueLevel"]
                    if x["type"] == "FilterFrozenBloonsModel":
                        skip_frozen = True
                    # FilterMutatedTargetModel (Icicles' IcicleIgnoreFrozen: "Ice", "AbsoluteZero"):
                    # FilterMutatedTarget.FilterBloon, Mutable.IsMutatedBy per id; inverse: must be.
                    if x["type"] == "FilterMutatedTargetModel":
                        ids = [m for m in items(x["f"].get("mutationIds")) if isinstance(m, str)] or                               [m.strip() for m in (x["f"].get("mutationId") or "").split(",") if m.strip()]
                        (need_mutated if x["f"].get("inverse") else skip_mutated).extend(ids)
                    # FilterOveridingMutatedTargetModel: [mutationOverideOrder, highest, default]
                    # (FilterOveridingMutatedTarget.FilterBloon).
                    if x["type"] == "FilterOveridingMutatedTargetModel":
                        out_require_effects = [[m for m in items(x["f"].get("mutationOverideOrder")) if isinstance(m, str)],
                                               x["f"].get("highestPriorityMutationId") or "", x["f"].get("defaultMutationId") or ""]
        # Bloon effects (slow, freeze, damage over time, brittle) and their per-tag modifiers.
        effects, effect_mods = [], []
        # SlowMinusAbilityDurationModel (Sabotage): a SlowModel whose lifespan
        # (GetLifespanFrames @0xcddc50) is lifespanFrames + the ability's activation time - now.
        for s in pb.get("SlowModel", []) + pb.get("SlowForBloonModel", []) + pb.get("SlowMinusAbilityDurationModel", []) + pb.get("SlowOnPopModel", []):
            sf = s["f"]
            tags = []
            bloon_id, bloon_ids = "", []
            if s["type"] == "SlowForBloonModel":
                # SlowForBloon.Collide (VERIFIED-DISASM @0xcfbf30): the bloon's id must contain
                # bloonId (one id) or be contained in one of bloonIds (several), and it must have
                # bloonTag; excluding turns each test round.
                neg = "!" if sf.get("excluding") else ""
                tags = [neg + t for t in ([sf["bloonTag"]] if sf.get("bloonTag") else [])]
                bloon_id = sf.get("bloonId") or ""
                bloon_ids = [t for t in items(sf.get("bloonIds")) if isinstance(t, str)]
            # Slow.Collide (VERIFIED-DISASM @0xcde360): matchLayersWithDamage adds the projectile's
            # (int) DamageModel.damage to the layers (recording ninja_003: a Flash Bomb's stun
            # outlasts the blast's 3 layers on a Lead, and goes with the Yellow's next pop).
            layers = sf.get("layers", 0) + (int(dmg.get("damage", 0.0)) if sf.get("matchLayersWithDamage") else 0)
            effects.append({"kind": "slow", "id": sf.get("mutationId") or "", "mult": sf.get("multiplier", 0.0),
                            "lifespan": sf.get("lifespan", 0.0), "layers": layers, "overlay": sf.get("overlayType") or "",
                            "glue": sf.get("glueLevel", 0), "refresh": not sf.get("dontRefreshDuration", False),
                            "tags": tags, "keep_on_degrade": bool(sf.get("dontRemoveOnBloonDegrade", False)),
                            "bloon_id": bloon_id, "bloon_ids": bloon_ids, "excluding": bool(sf.get("excluding")),
                            # Slow.Collide (VERIFIED-DISASM @0xcfce70): removeMutatorIfNotMatching
                            # takes off a same-id mutator another SlowModel put on.
                            "replace": bool(sf.get("removeMutatorIfNotMatching", False)),
                            # isUnique: the mutator is isExclusiveInMutationList (Mutable.AddMutator adds
                            # nothing over one with its id; AddMutatorForNumLayers still resets the layers).
                            "unique": bool(sf.get("isUnique", False)),
                            # cascadeMutators: passed to AddMutator as its refresh switch.
                            "cascade": bool(sf.get("cascadeMutators", False)),
                            "minus_age": s["type"] == "SlowMinusAbilityDurationModel",
                            # SlowForBloon.Collide (VERIFIED-DECOMP @0x180cdd420) adds its mutator for
                            # its own lifespan: none of Slow.Collide's tag lifespan overrides,
                            # removeMutatorIfNotMatching, chance or Permafrost test.
                            "for_bloon": s["type"] == "SlowForBloonModel",
                            # SlowOnPop.Collide (VERIFIED-DISASM @0x180cde190): only when Bloon.WillPopBloon.
                            "only_if_pop": s["type"] == "SlowOnPopModel"})
            # Slow.Collide (VERIFIED-DECOMP @0x180cde360): chance > 0 draws a synced NextDouble and
            # puts nothing on when chance < it (recording sky_050 rt 121: Thunder Charge's 35% stun,
            # draw 0.615, the MOAB moves on).
            if sf.get("chance", 0.0) > 0.0:
                effects[-1]["chance"] = sf["chance"]
        for s in pb.get("FreezeModel", []):
            sf = s["f"]
            effects.append({"kind": "freeze", "id": sf.get("mutationId") or "", "mult": sf.get("speed", 0.0),
                            "lifespan": sf.get("lifespan", 0.0), "layers": sf.get("layers", 0), "overlay": sf.get("overlayType") or "",
                            "moabs": sf.get("canFreezeMoabs", False), "boss_immunity": bool(sf.get("bossImmunity", False)),
                            "after_damage": bool(sf.get("applyAfterDamage", False)),
                            # Freeze.Collide (VERIFIED-DECOMP 58.2 @0x180fe4020) passes cascadeMutators
                            # to Bloon.AddMutatorForNumLayers -> Mutable.AddMutator as its refresh
                            # switch (P-FREEZEDUP; tools/rec/patch_freeze_refresh.py for built data).
                            "freeze_cascade": bool(sf.get("cascadeMutators", False)),
                            # Its damageModel's immuneBloonProperties: bloons it can't hold.
                            "immune": ((deref(sf.get("damageModel")) or {}).get("f") or {}).get("immuneBloonProperties", 0)})
        # PsiEffectModel (Psi): no effects here. PsiEffect.Collide (@0x180cd3850) removes every
        # mutator and adds only the PsiBloonMutator, which the projectile's "psi" (below) models: held
        # from the frame after the hit, invulnerable, popped when it ends (an immediate speed-0 slow
        # held it one frame early: recording psi_l10_r40 rt 1956, the splash's second bloon moves).
        # AddBehaviorToBloonModel -> HauntModel (Corvus's Haunt): the bloon and every layer below it
        # haunted (Haunt.GetModifiedDamage @0x180ff63b0: + bonusEnergyDamage to damage types with bit 8;
        # CorvusManager.OnBloonDegrade @0x180f9a050: the last one popped with no children emits
        # projectileOnDestroyModel through singleEmissionModel, Haunt.EmitProjectile @0x180ff6030).
        haunt_spec = None
        for s in pb.get("AddBehaviorToBloonModel", []):
            hm = next((d["f"] for d in items(s["f"].get("behaviors")) if d and d["type"] == "HauntModel"), None)
            if hm and depth < 3:
                haunt_spec = {"bonus": hm.get("bonusEnergyDamage", 0.0), "mana_per_rbe": hm.get("manaPerRbe", 0),
                                "explosion": projectile(deref(hm.get("projectileOnDestroyModel")), depth + 1),
                                "emission": emission(deref(hm.get("singleEmissionModel")))}
        for s in pb.get("AddBehaviorToBloonModel", []):
            sf = s["f"]
            flt = deref(sf.get("filter"))
            n0 = len(effects)
            for d in items(sf.get("behaviors")):
                # (DamageOverTimeForTagModel: the same ticks, only on bloons with its tag; Gwen's
                # Cocktail of Fire MoabDot, 5 a second on MOAB-class: recording gwen_l15_r60.)
                if d and d["type"] in ("DamageOverTimeModel", "DamageOverTimeForTagModel"):
                    df = d["f"]
                    effects.append({"kind": "dot", "id": sf.get("mutationId") or "", "lifespan": sf.get("lifespan", 0.0),
                                    "layers": sf.get("layers", 0), "damage": df["damage"], "interval": df["interval"],
                                    "overlay": sf.get("overlayType") or "",
                                    "immune": df.get("immuneBloonProperties", 0),
                                    "trigger_immediate": bool(df.get("triggerImmediate", False)),
                                    "tag_mods": [tag_mod(m) for m in items(df.get("damageModifierModels"))
                                                 if m and m["type"] == "DamageModifierForTagModel"]
                                                + sauda_mods(items(df.get("damageModifierModels"))),
                                    "initial_delay": df.get("initialDelay", 0.0),
                                    # Mutable.AddMutator: an isUnique mutator the bloon already has
                                    # is left as it is (no new timer, damage or tick).
                                    "refresh": not sf.get("isUnique", False),
                                    "distribute": bool(df.get("distributeToChildren", False)),
                                    "distribute_override": bool(df.get("overrideDistributionBlocker", False)),
                                    "only_if_damaged": sf.get("applyOnlyIfDamaged", False),
                                    "parent": ({"damage": pd["f"].get("damage", 0.0), "immune": pd["f"].get("immuneBloonProperties", 0)}
                                               if (pd := deref(sf.get("parentDamageModel"))) else None),
                                    "moabs_only": bool(flt and flt["type"] == "FilterMoabModel" and not flt["f"].get("flip")),
                                    # FilterWithTag.FilterBloon (VERIFIED-DISASM @0xc5fbc0): the
                                    # tag (moabTag: MOAB-class) passes, or with inclusive fails.
                                    "tags": ([("!" if flt["f"].get("inclusive") else "") + ("Moabs" if flt["f"].get("moabTag") else flt["f"].get("tag"))]
                                             if flt and flt["type"] == "FilterWithTagModel" and (flt["f"].get("moabTag") or flt["f"].get("tag"))
                                             else [df["tag"]] if d["type"] == "DamageOverTimeForTagModel" and df.get("tag") else []),
                                    # BehaviorMutator.dontRemoveOnBloonDegrade: kept when a MOAB-class
                                    # bloon pops (Bloon.RemoveAllMutators).
                                    "keep_on_degrade": bool(sf.get("dontRemoveOnBloonDegrade", False))})
                # DesperadoMarkModel (Desperado 0-4-0+): marked bloons take desperadoDamageMultiplier
                # damage from Desperados and pay popCashMultiplier per pop.
                if d and d["type"] == "DesperadoMarkModel":
                    df = d["f"]
                    effects.append({"kind": "mark", "id": sf.get("mutationId") or "DesperadoMark", "lifespan": sf.get("lifespan", 0.0), "overlay": sf.get("overlayType") or "",
                                    "layers": sf.get("layers", 0), "mult": df.get("desperadoDamageMultiplier", 1.0),
                                    "damage": df.get("popCashMultiplier", 1.0),
                                    "keep_on_degrade": bool(sf.get("dontRemoveOnBloonDegrade", False))})
                # CreateEffectOnPopModel (Glue Splatter's GlueDegradeSplatEffect): its effect where
                # the bloon pops (visual).
                if d and d["type"] == "CreateEffectOnPopModel":
                    em = deref(d["f"].get("effectModel"))
                    name = prefab_name(em["f"].get("assetId")) if em else None
                    if name:
                        effects.append({"kind": "pop_fx", "id": sf.get("mutationId") or "", "lifespan": sf.get("lifespan", 0.0),
                                        "layers": sf.get("layers", 0), "fx": [name, em["f"].get("scale", 1.0) or 1.0],
                                        "refresh": not sf.get("isUnique", False),
                                        "keep_on_degrade": bool(sf.get("dontRemoveOnBloonDegrade", False))})
                # EmitOnPopModel (Ice shards, glue splat): when the bloon pops, its projectile
                # is fired where it popped.
                if d and d["type"] == "EmitOnPopModel" and depth < 3 and deref(d["f"].get("projectile")):
                    df = d["f"]
                    effects.append({"kind": "pop_emit", "id": sf.get("mutationId") or "", "lifespan": sf.get("lifespan", 0.0),
                                    "layers": sf.get("layers", 0),
                                    "projectile": projectile(deref(df["projectile"]), depth + 1),
                                    "emission": emission(deref(df.get("emission"))),
                                    "ignore_same_frame": bool(df.get("ignoreSameFrameDegrade", False))})
                # UnstableConcoctionSplashModel (Unstable Concoction): on each degrade its projectile
                # (MoabExplode) where the bloon is, its DamageModifierUnstableConcoction set from the
                # bloon's baseId (baseIdToBloonDmg / baseIdToMoabDmg, else the defaults; a boss's
                # moab damage bossToMoabDmg).
                if d and d["type"] == "UnstableConcoctionSplashModel" and depth < 3 and deref(d["f"].get("projectile")):
                    df = d["f"]
                    def dmap(v):
                        m = deref(v)
                        return [[k, float(x)] for k, x in m] if isinstance(m, list) else []
                    effects.append({"kind": "unstable", "id": sf.get("mutationId") or "", "lifespan": sf.get("lifespan", 0.0),
                                    "layers": sf.get("layers", 0),
                                    "projectile": projectile(deref(df["projectile"]), depth + 1),
                                    "emission": emission(deref(df.get("emission"))),
                                    "ignore_same_frame": bool(df.get("ignoreSameFrameDegrade", False)),
                                    "unstable": {"bloon_map": dmap(df.get("baseIdToBloonDmg")), "bloon": df.get("defaultBloonDmg", 0.0),
                                                 "moab_map": dmap(df.get("baseIdToMoabDmg")), "boss_moab": df.get("bossToMoabDmg", 0.0),
                                                 "moab": df.get("defaultMoabDmg", 0.0)}})
                # EmitOnDestroyModel on a bloon (Glue Liquefier's linger): when the bloon is
                # destroyed its projectile comes out there. dontCopy: degrading, only the bloon
                # itself (the first child) keeps it.
                if d and d["type"] == "EmitOnDestroyModel" and depth < 3 and deref(d["f"].get("projectile")):
                    df = d["f"]
                    effects.append({"kind": "destroy_emit", "id": sf.get("mutationId") or "", "lifespan": sf.get("lifespan", 0.0),
                                    "layers": sf.get("layers", 0),
                                    "projectile": projectile(deref(df["projectile"]), depth + 1),
                                    "emission": emission(deref(df.get("emission"))),
                                    "dont_copy": bool(sf.get("dontCopy", False))})
                # CarryProjectileModel (Ice Icicles): the bloon carries its projectile, which
                # sits where the bloon is and goes with the mutator.
                if d and d["type"] == "CarryProjectileModel" and depth < 3 and deref(d["f"].get("projectile")):
                    df = d["f"]
                    effects.append({"kind": "carry", "id": sf.get("mutationId") or "", "lifespan": sf.get("lifespan", 0.0),
                                    "layers": sf.get("layers", 0),
                                    "projectile": projectile(deref(df["projectile"]), depth + 1),
                                    "emission": emission(deref(df.get("emission")))})
                if d and d["type"] == "ProjectileOverTimeModel" and depth < 3:
                    df = d["f"]
                    effects.append({"kind": "emit", "id": sf.get("mutationId") or "", "lifespan": sf.get("lifespan", 0.0),
                                    "layers": sf.get("layers", 0), "interval": df["interval"],
                                    "emit_on_destroy": bool(df.get("emitOnDestroy", False)),
                                    "projectile": projectile(deref(df["projectileModel"]), depth + 1)})
            # Projectile.CollideBloon runs the behaviours by collisionPass (the DamageModel's is
            # 0): a later pass goes on after the damage, on what the bloon is then and the
            # children it made (recording glue_005: a Super Glue hit that pops a Zebra leaves no
            # splat, the splat going on the Black and White after; INFERRED: the children get it
            # whatever cascadeMutators says, a Rainbow's second Zebra's White splats later).
            if sf.get("collisionPass", -1) >= 1:
                for e in effects[n0:]:
                    e["after_damage"] = True
                    # AddBehaviorToBloonModel.cascadeMutators: only then do the children the hit
                    # made get it too (recording map_candyfalls_dartling_204_r40 rt 1720: Laser
                    # Shock, no cascade, goes on the hit bloon only; its copy keeps the copied
                    # mutator's 42 frames).
                    e["kids"] = bool(sf.get("cascadeMutators", False))
            # AddBehaviorToBloon.Collide (VERIFIED-DECOMP @0x180c81390): its lifespanFrames, times
            # each AddBehaviorModifierForTagModel (`ab_mods`) whose tag the bloon has and whose
            # mutatorId equals the mutationId.
            for e in effects[n0:]:
                e["abtb"] = True
                # AddBehaviorToBloonModel.glueLevel: its mutator's (GetMutatorForTower @0x1811ba000),
                # in the bloon's highestGlueLevel (Mutable.ApplyMutation), FilterGlueLevel's test.
                if sf.get("glueLevel"):
                    e["glue"] = int(sf["glueLevel"])
            # AddBehaviorToBloonModel.chance (Icicles 0.25): a syncedRandom draw per hit.
            if sf.get("chance", 0.0) > 0.0:
                for e in effects[n0:]:
                    e["chance"] = sf["chance"]
            # GiveCashOnPopModel (Lead to Gold, Rubber to Gold): on the bloon; its PreDegrade pays
            # (float)nonRegrowLayers x income x cashMultiplier + flatCashAmount when a hit pops it
            # (GiveCashOnPop.PreDegrade @0x180ff00e0), with a "${0}" text effect (assetId,
            # lifespan). The AddBehaviorToBloonModel's `filters` (FilterWithTag Lead for Lead to
            # Gold) pick the bloons it goes on.
            golds = [x for x in items(sf.get("behaviors")) if x and x["type"] == "GiveCashOnPopModel"]
            if golds:
                flts = [x for x in items(sf.get("filters")) if x] + ([flt] if flt else [])
                tags = []
                # (Unfamiliar game data, e.g. after a game update: warn and leave this effect out
                # rather than stop the whole build; docs/dev/UPDATE_DAY.md "Known strict spots".)
                skip = None
                for x in flts:
                    if x["type"] == "FilterWithTagModel" and (x["f"].get("moabTag") or x["f"].get("tag")):
                        tags.append(("!" if x["f"].get("inclusive") else "") + ("Moabs" if x["f"].get("moabTag") else x["f"]["tag"]))
                    else:
                        skip = f"unhandled filter {x['type']}"
                if skip is None and len(tags) > 1:
                    skip = "several tag filters"
                if skip is not None:
                    print(f"WARNING: GiveCashOnPop: {skip} on {sf.get('mutationId')}; effect left out", file=sys.stderr)
                    golds = []
                for g in golds:
                    gf = g["f"]
                    effects.append({"kind": "gold", "id": sf.get("mutationId") or "", "lifespan": sf.get("lifespan", 0.0),
                                    "overlay": sf.get("overlayType") or "", "layers": sf.get("layers", 0),
                                    "mult": gf.get("flatCashAmount", 0.0), "damage": gf.get("cashMultiplier", 0.0),
                                    "fx": [prefab_name(gf.get("assetId")) or "", gf.get("lifespan", 0.0)],
                                    "tags": tags, "refresh": not sf.get("isUnique", False),
                                    "keep_on_degrade": bool(sf.get("dontRemoveOnBloonDegrade", False))})
            # A mutator with no behaviour this exports: still on the bloon for its lifespan,
            # which FilterMutatedTarget looks for.
            if len(effects) == n0 and sf.get("mutationId"):
                mark = {"kind": "mark", "id": sf["mutationId"], "lifespan": sf.get("lifespan", 0.0), "overlay": sf.get("overlayType") or "",
                        "layers": sf.get("layers", 0), "mult": 1.0, "damage": 1.0,
                        "keep_on_degrade": bool(sf.get("dontRemoveOnBloonDegrade", False))}
                # IgnoreDmgImmunityModel on the bloon (Ezili's HeartstopperBreakPurple): its PreCollision
                # (VERIFIED-DECOMP @0x180ff8120) puts on a lasting RemoveBloonProperty mutator at the
                # bloon's next collision (P-IGNMUTATOR; data: tools/rec/patch_ign_mutator.py).
                for d in items(sf.get("behaviors")):
                    if d and d["type"] == "IgnoreDmgImmunityModel":
                        if d["f"].get("chance", 0.0) >= 1.0:
                            mark["ign"] = d["f"].get("removeBloonProperties", 0)
                        else:
                            print(f"WARNING: IgnoreDmgImmunity chance < 1 on {sf['mutationId']}; left out", file=sys.stderr)
                effects.append(mark)
        # RemoveDamageTypeModifierModel (Embrittlement, Relentless Glue): the hit bloon (and
        # `layers` of its children) loses these bloonProperties (Lead 1, Frozen 16) for
        # `lifespan`: sharp shots can pop it.
        for s in pb.get("RemoveDamageTypeModifierModel", []) + pb.get("RemoveBloonTypeModifierModel", []):
            sf = s["f"]
            if sf.get("bloonPropertiesToRemove"):
                effects.append({"kind": "unarmor", "id": sf.get("mutationId") or "RemoveDamageType", "lifespan": sf.get("lifespan", 0.0),
                                "layers": sf.get("layers", 0), "immune": sf["bloonPropertiesToRemove"]})
        # StripChildrenModel (Bloon Trojan): the hit bloon releases no children when it pops.
        if pb.get("StripChildrenModel"):
            effects.append({"kind": "strip", "id": "StripChildren", "lifespan": 9999999.0, "layers": 1})
        # IncreaseBloonWorthWithTierModel (Bloon Trojan): pops pay cashPerTier x its layer.
        for s in pb.get("IncreaseBloonWorthWithTierModel", []):
            effects.append({"kind": "worth", "id": s["f"].get("mutatorId") or "Worth", "lifespan": 9999999.0, "layers": 1,
                            "damage": s["f"].get("cashPerTier", 0.0)})
        # AddBehaviorToSingleBloonModel with IncreaseDamageFromAllTypesModel (Sniper Paragon
        # "Insights"): the hit bloon takes `amount` more from every hit
        # (IncreaseDamageFromAllTypes.GetModifiedDamage @0x180ff8470: + amount unless armoured);
        # collisionPass 1, after the hit's damage (recording sniper_paragon_r40 rt 181 / 227: the
        # MOAB's shot marks the Ceramic it became, whose next 5-damage shrapnel hit deals 10).
        for s in pb.get("AddBehaviorToSingleBloonModel", []):
            sf = s["f"]
            for d in items(sf.get("behaviors")):
                if d and d["type"] == "IncreaseDamageFromAllTypesModel":
                    effects.append({"kind": "brittle", "id": sf.get("mutationId") or "", "lifespan": sf.get("lifespan", 0.0),
                                    "layers": sf.get("layers", 0), "damage": d["f"].get("amount", 0.0),
                                    "refresh": not sf.get("isUnique", False),
                                    "after_damage": sf.get("collisionPass", 0) >= 1,
                                    "single_first": bool(sf.get("firstHitOnly")), "single_chance": sf.get("chance", 0.0)})
        for s in pb.get("AddBonusDamagePerHitToBloonModel", []):
            sf = s["f"]
            effects.append({"kind": "brittle", "id": sf.get("mutationId") or "", "lifespan": sf.get("lifespan", 0.0),
                            "layers": sf.get("layers", 0), "damage": sf.get("perHitDamageAddition", 0.0)})
        # TranceBloonModel (Mermonkey x-x-3+): the bloon leaves the track and circles the tower.
        for s in pb.get("TranceBloonModel", []):
            sf = s["f"]
            fake = (deref(sf.get("fakeDamage")) or {}).get("f") or {}
            effects.append({"kind": "trance", "id": "Trance", "lifespan": sf.get("duration", 0.0), "layers": 1,
                            "mult": sf.get("speedMultiplier", 1.0), "moab_mult": sf.get("moabOrbitSpeed", 1.0),
                            "radius": sf.get("orbitRadius", 30.0), "cooldown": sf.get("cooldown", 0.0),
                            "immune": fake.get("immuneBloonProperties", 0), "refresh": False})
        for s in pb.get("SlowMaimMoabModel", []):
            sf = s["f"]
            by_class = {k.upper(): sf.get(k + "Duration", 0.0) for k in ("moab", "bfb", "zomg", "ddt", "bad")}
            effects.append({"kind": "slow", "id": "SlowMaimMoab", "mult": sf.get("multiplier", 0.0), "lifespan": 0.0,
                            "layers": 1, "moabs_only": True, "by_class": by_class,
                            "override_bad": bool(sf.get("overrideBadSlowImmunity"))})
            if sf.get("bloonPerHitDamageAddition"):
                effects.append({"kind": "brittle", "id": "SlowMaimMoabDamage", "lifespan": 0.0, "layers": 1,
                                "damage": sf["bloonPerHitDamageAddition"], "moabs_only": True, "by_class": by_class})
        for s in pb.get("SlowModifierForTagModel", []):
            sf = s["f"]
            effect_mods.append({"tags": [sf["tag"]], "id": sf.get("slowId") or "", "mult": sf.get("slowMultiplier", 0.0),
                                "reset": sf.get("resetToUnmodified", False), "prevent": sf.get("preventMutation", False),
                                "lifespan": sf.get("lifespanOverride", 0.0), "time_mult": 1.0,
                                "not_tag": bool(sf.get("makeNotTag", False))})
        for s in pb.get("FreezeModifierForTagsModel", []):
            sf = s["f"]
            effect_mods.append({"tags": [t for t in items(sf.get("tags")) if isinstance(t, str)], "id": sf.get("freezeId") or "",
                                "mult": 1.0, "reset": False, "prevent": sf.get("preventMutation", False), "lifespan": 0.0,
                                "time_mult": sf.get("freezeTimeMultiplier", 0.0), "freeze": True})
        path = None
        if pb.get("FollowPathModel"):
            fp = pb["FollowPathModel"][0]["f"]
            path = {"points": [[q[0], q[1]] for q in deref(fp["path"])], "speed": fp["speed"],
                    "destroy_at_end": fp.get("destroyAtEndOfPath", True),
                    # FollowPathModel.easePath: walked instead; its x over its largest x picks the
                    # fraction of the path (Kylie Boomerang: out and back).
                    "ease": [[q[0], q[1]] for q in deref(fp["easePath"])] if deref(fp.get("easePath")) else None}
            # With a TravelStraitModel too (the Sun Temple's glaives), each frame's path point
            # gets one TravelStrait step along the direction on top, and its lifespan holds.
            if ts:
                path["straight"] = ts.get("speed", 0.0)
                ts = {"speed": fp["speed"], "lifespan": ts.get("lifespan", 0.0)}
            else:
                ts = {"speed": fp["speed"]}
        arrive = None
        if pb.get("ArriveAtTargetModel"):
            af = pb["ArriveAtTargetModel"][0]["f"]
            arrive = {"time": af["timeToTake"], "expire": af.get("expireOnArrival", False),
                      "filter_moving": af.get("filterCollisionWhileMoving", False), "alt_speed": af.get("altSpeed", 0.0),
                      # ArriveAtTargetModel.curveSamples: Curve.Evaluate's samples (the share of the way).
                      "samples": [float(x) for x in (deref(af.get("curveSamples")) or [])],
                      # ArriveAtTarget.Process (VERIFIED-DECOMP @0x180c870f0): keepUpdatingTargetPos,
                      # rotateToTarget (RotateToTarget @0x180c87720, within maxTurnAngle) and
                      # positionAboveMoabTypes (z 181 boss / 121 MOAB while its Target is valid).
                      "keep_update": bool(af.get("keepUpdatingTargetPos", False)),
                      "rotate": bool(af.get("rotateToTarget", False)),
                      "max_turn": float(af.get("maxTurnAngle", 0.0) or 0.0),
                      "above_moab": bool(af.get("positionAboveMoabTypes", False))}
        cash = None
        # (A pickup with a LivesModel and no CashModel, the Support Chinook's lives crate: a cash
        # entry of 0 carrying the lives, so it is picked up like the cash crate.)
        if pb.get("CashModel") or (pb.get("PickupModel") and pb.get("LivesModel")):
            cf = pb["CashModel"][0]["f"] if pb.get("CashModel") else {"minimum": 0.0, "maximum": 0.0}
            lf = pb["LivesModel"][0]["f"] if pb.get("LivesModel") else {}
            cash = {"min": cf["minimum"], "max": cf["maximum"], "bonus": cf.get("bonusMultiplier", 0.0),
                    "lives": float(lf.get("minimum", 0.0)), "lives_max": float(lf.get("maximum", 0.0)),
                    "pickup": (pb.get("PickupModel") or [{"f": {}}])[0]["f"].get("collectRadius"),
                    # PickupModel.delayFrames (a float: (float)(int)(delay x 60), ctor @0x1811e9fa0)
                    # and isCamoPickup, which CollectCashZone.Process checks.
                    "pickup_delay": float(int(struct.unpack("<f", struct.pack("<f", struct.unpack("<f", struct.pack("<f", (pb.get("PickupModel") or [{"f": {}}])[0]["f"].get("delay", 0.0)))[0] * 60.0))[0])),
                    "pickup_camo": bool((pb.get("PickupModel") or [{"f": {}}])[0]["f"].get("isCamoPickup", False)),
                    "bonus_shared": cf.get("distributeBonusIncome", False),
                    # CashModel.salvage: the share of an uncollected pickup's cash paid as it goes
                    # (Cash.Exhausted; P-SALVAGE).
                    "salvage": float(cf.get("salvage", 0.0))}
        # CarryBloonModel (VERIFIED-DECOMP 58.2 CarryBloon.Collide @0x180fbe820, Process @0x180fbeb30).
        carry = None
        if pb.get("CarryBloonModel"):
            cf = pb["CarryBloonModel"][0]["f"]
            carry = {"tags": [t for t in items(cf.get("bloonTags")) if isinstance(t, str)],
                     "damage": cf.get("damageToBloonOnCollide", 0.0),
                     "damage_tags": [t for t in items(cf.get("bloonToDamageTags")) if isinstance(t, str)],
                     "speed": cf.get("carrySpeed", 0.0)}
        push = None
        if pb.get("PushBackModel"):
            pf = pb["PushBackModel"][0]["f"]
            push = {"amount": pf["pushAmount"], "tag": pf.get("tag") or "",
                    "only_if_damaged": bool(pf.get("onlyIfDamaged", False)),
                    "mult": {k: pf.get("multiplier" + k, 0.0) for k in ("MOAB", "BFB", "DDT", "ZOMG")}}
        # Projectile.CollideBloon runs the behaviours by (collisionPass, model order): a Slow,
        # RemoveDamageTypeModifier or AddBonusDamagePerHit placed after the DamageModel goes on
        # after the damage (P-ORDERLATE, `late`; recording x_boss_vortex rt 1468, Super Brittle).
        _order = [_b for _b in items(f["behaviors"]) if _b]
        _dmg = next(((_b["f"].get("collisionPass", 0), _k) for _k, _b in enumerate(_order) if _b["type"] in ("DamageModel", "DamageInRingRadiusModel")), None)
        if _dmg is not None:
            _late_ids = set()
            for _k, _b in enumerate(_order):
                if _b["type"] in ("SlowModel", "RemoveDamageTypeModifierModel", "AddBonusDamagePerHitToBloonModel") and (_b["f"].get("collisionPass", 0), _k) > _dmg:
                    _late_ids.add(_b["f"].get("mutationId") or "")
            for _e in effects:
                if _e.get("kind") in ("slow", "unarmor", "brittle") and _e.get("id") in _late_ids and not _e.get("after_damage"):
                    _e["late"] = True
        out = {
            "pierce": f["pierce"], "max_pierce": f.get("maxPierce", 0.0), "radius": radius_link.get(pobj["i"], f["radius"]),
            "pid": f.get("id") or "",
            # UpgradeableProjectileModel.cost (+0x38): HasUpgradeableProjectiles.Upgrade's price
            # (VERIFIED-DECOMP 58.2 @0x180fa02c0; the Dark Dungeons statue light).
            "upgrade_cost": next((b["f"].get("cost", 0.0) for b in pb.get("UpgradeableProjectileModel", [])), None),
            # BrickellFreezeOtherMinesModel (sea mines): freezeDuration (seconds).
            "freeze_others": next((b["f"].get("freezeDuration", 0.0) for b in pb.get("BrickellFreezeOtherMinesModel", [])), None),
            # ProjectileModel ctor: checkCollisionIntervalFrames = (int)(interval x 60), truncated.
            "check_frames": int(struct.unpack("<f", struct.pack("<f", float(f.get("checkCollisionInterval") or 0.0) * 60.0))[0]),
            "vs_blocker_radius": f.get("vsBlockerRadius", 0.0), "ignore_blockers": f.get("ignoreBlockers", False),
            # ProjectileModel.canCollisionBeBlockedByMapLos: a hit needs a clear line to the bloon.
            "los_blocked": bool(f.get("canCollisionBeBlockedByMapLos", False)),
            # ProjectileModel.ignoreNonTargetable: Projectile.IsCollisionValid lets it hit a
            # nonTargetable bloon (one on an invulnerable stretch of track).
            "ignore_nontarget": bool(f.get("ignoreNonTargetable", False)),
            # DamageImmunityBypassModel (Damage.Collide @0x180cd5660: each IImmunityBypass's
            # property, Enum-parsed, comes off immuneBloonProperties before Bloon.Damage).
            "damage": dmg.get("damage", 0.0), "immune": dmg.get("immuneBloonProperties", 0) & ~immunity_bypass(pb),
            "ring_inner": ring[0]["f"].get("innerRingRadius", 0.0) if ring else 0.0,
            # DamageModel.distributeToChildren / overrideDistributeBlocker.
            "distribute": bool(dmg.get("distributeToChildren", not dmg)),
            "distribute_override": bool(dmg.get("overrideDistributeBlocker", False)),
            # DistributeToChildrenBloonModifier.Collide (VERIFIED-DECOMP @0x180cb9360), pass -1:
            # a bloon with one of bloonTags (any, with none) gets distributeDamageToChildren for
            # that layer (Tech Terror's blast carries into a MOAB's Ceramics).
            "distribute_set": (lambda m: None if m is None else [t for t in (deref(m["f"].get("bloonTags")) or []) if isinstance(t, str)] or ([m["f"]["bloonTag"]] if m["f"].get("bloonTag") else []))((pb.get("DistributeToChildrenBloonModifierModel") or [None])[0]),
            # DamageModel.ignoreImmunityDestroy: false = a hit on a bloon it can't damage destroys it.
            # (Or Projectile.CanBeDepleted (VERIFIED-DECOMP @0x180c8b7b0) false: a DestroyWhenHitImmuneModel
            # with getsDestroyed off (@0x180cb8c40) keeps it through Bloon.Damage's Projectile.Deplete;
            # recording quincy_l14_r50 rt 311, the Storm of Arrows Area on a Fortified Lead.)
            "immune_keep": bool(dmg.get("ignoreImmunityDestroy", False)) or any(not m["f"].get("getsDestroyed", False) for m in pb.get("DestroyWhenHitImmuneModel", [])),
            # Whether it has a DamageModel at all (AddBehaviorToBloon's applyOnlyIfDamaged asks it).
            "damage_model": bool(pb.get("DamageModel")),
            # Its DamageModel's name has "FirstStrike": SubCommanderSupport doesn't scale its damage.
            "first_strike_dm": any("FirstStrike" in (d["f"].get("_name") or "") for d in pb.get("DamageModel", [])),
            "speed": ts.get("speed", 0.0), "lifespan": ts.get("lifespan") or age.get("lifespan", 0.0), "slowdown": slowdown, "curvy": bool(pb.get("TravelCurvyModel")), "curvy_turn": [pb["TravelCurvyModel"][0]["f"].get("turnRate", 0.0), pb["TravelCurvyModel"][0]["f"].get("maxTurnAngle", 0.0)] if pb.get("TravelCurvyModel") else None,
            "random_range": random_range,
            # Its AgeModel's lifespan (Projectile.lifespan for the exhaust duration fraction).
            "age_lifespan": pb["AgeModel"][0]["f"].get("lifespan", 0.0) if pb.get("AgeModel") else None,
            # AgeRandom.Initialise (VERIFIED-DECOMP @0x180c85cd0): lifespanFrames =
            # syncedRandom.Next(minLifespan x 60, maxLifespan x 60) as the shot is made.
            "age_random": [int(pb["AgeRandomModel"][0]["f"].get("minLifespan", 0.0) * 60), int(pb["AgeRandomModel"][0]["f"].get("maxLifespan", 0.0) * 60)] if pb.get("AgeRandomModel") and not pb.get("AgeModel") else None,
            "effect_after_target": next((int(m["f"]["time"] * 60) for m in pb.get("CreateEffectProjectileAfterTimeModel", []) if m["f"].get("useTargetPosition")), None),
            # CreateEffectProjectileAfterTime (VERIFIED-DECOMP Process @0x180ca04c0, SpawnEffect
            # @0x180ca0540): its effect once timeFrames have passed since countFrom (the creation
            # frame), at the projectile or, useTargetPosition, its target; repeat counts again from
            # then. Display only (the Sub's missile-pod FXDown, Tack Paragon meteors).
            # ScaleProjectileOverTimeModel's effect (VERIFIED-DECOMP Process @0x180cdaa20, ProcessEffect
            # @0x180cda5e0): made once, then each frame at the projectile + its direction x effectOffset,
            # scaled to min(baseScale + scalePerSecond x seconds, maxScale). Display only (Riptide).
            "scale_fx": next(({"fx": prefab_name(em["f"].get("assetId")), "offset": m["f"].get("effectOffset", 0.0),
                               "base": m["f"].get("baseScale", 1.0), "max": m["f"].get("maxScale", 1.0),
                               "per_sec": m["f"].get("scalePerSecond", 0.0)}
                              for m in pb.get("ScaleProjectileOverTimeModel", [])
                              for em in [deref(m["f"].get("effectModel"))] if em and prefab_name(em["f"].get("assetId"))), None),
            "after_fx": [{"fx": prefab_name(em["f"].get("assetId")), "scale": em["f"].get("scale", 1.0) or 1.0,
                          "frames": int(m["f"]["time"] * 60), "repeat": bool(m["f"].get("repeat")),
                          "target": bool(m["f"].get("useTargetPosition"))}
                         for m in pb.get("CreateEffectProjectileAfterTimeModel", [])
                         for em in [deref(m["f"].get("effectModel"))] if em and prefab_name(em["f"].get("assetId"))],
            "display": "#empty" if disp.get("display") in empty_displays else disp.get("display"),
            "tag_mods": [tag_mod(b) for b in pb.get("DamageModifierForTagModel", [])] + sauda_mods(pb.get("SaudaAfflictionDamageModifierModel", [])),
            # DamageModifierWrathModel (Avatar of Wrath): + total RBE on screen / rbeThreshold x
            # damage, between 0 and maxDamageBoost (DamageModifierWrath.GetDamageAdditive).
            "wrath": next(({"threshold": b["f"]["rbeThreshold"], "damage": b["f"]["damage"], "max": b["f"]["maxDamageBoost"]}
                           for b in pb.get("DamageModifierWrathModel", [])), None),
            "type_mods": [{"id": b["f"]["bloonId"], "mult": b["f"].get("damageMultiplier", 1.0),
                           "add": b["f"].get("damageAdditive", 0.0), "children": b["f"].get("includeChildren", False)}
                          for b in pb.get("DamageModifierForBloonTypeModel", [])],
            "pierce_sprites": [s for s in (deref((pb.get("SetSpriteFromPierceModel") or [{"f": {}}])[0]["f"].get("sprites")) or [])
                               if isinstance(s, str)],
            "round_time": bool(age.get("useRoundTime")),
            "rounds": age.get("rounds", 0),
            "rebound": bool(pb.get("MapBorderReboundModel")),
            "rebound_clear": bool(pb.get("MapBorderReboundModel") and pb["MapBorderReboundModel"][0]["f"].get("clearCollidedWith")),
            # ProjectileBlockerCollisionReboundModel: bounces off blocker areas' edges.
            "blocker_rebound": next(({"clear": b["f"].get("clearCollidedWith", False)} for b in pb.get("ProjectileBlockerCollisionReboundModel", [])), None),
            # BloonSlapModel (Pat Fusty 10+): its mutator (get_Mutator @0x1811c0ef0) a knockback with
            # heavyMultiplier / lightMultiplier for lifespanFrames; BloonSlap.Collide (@0x180c882b0)
            # counts valueForNormalBloons / valueForCeramicBloons against the projectile's pierce.
            "knockback": (pb.get("KnockbackModel") or [{"f": None}])[0]["f"] or next(
                ({"lightMultiplier": float(b["f"].get("lightMultiplier", 0)), "heavyMultiplier": float(b["f"].get("heavyMultiplier", 0)),
                  "moabMultiplier": float(b["f"].get("heavyMultiplier", 0)), "lifespan": b["f"].get("lifespan", 0.0)}
                 for b in pb.get("BloonSlapModel", [])), None),
            "slap": next(([b["f"].get("valueForNormalBloons", 1), b["f"].get("valueForCeramicBloons", 1)] for b in pb.get("BloonSlapModel", [])), None),
            # Bloonscrapper (58.0): the projectile's cone filter, its AddToScrapperModel (the hit bloon goes
            # into the scrapper) and ScrapProjectileModel (a shot grown by the scrap it carries).
            "cone_angle": cone_angle,
            "scrapper_add": next(({"ignore": [t for t in str(b["f"].get("ignoreTags") or "").split(",") if t],
                                   "scrap_mode": bool(b["f"].get("isScrapMode")), "scrap_per_layer": b["f"].get("scrapPerLayer", 0),
                                   "scrap_on_damage": bool(b["f"].get("giveScrapOnDamage")), "pass": b["f"].get("collisionPass", 0)}
                                  for b in pb.get("AddToScrapperModel", [])), None),
            "scrap_proj": next(({"rbe_threshold": b["f"].get("rbeThreshold", 0.0), "radius_per_rbe": b["f"].get("radiusPerRBE", 0.0),
                                 "damage_per_rbe": b["f"].get("damagePerRBE", 0.0), "max_scale": b["f"].get("maxDisplayScale", 0.0),
                                 "kill_hp": b["f"].get("instaKillHpThreshold", 0.0),
                                 "kill_tags": [t for t in str(b["f"].get("instaKillTagFilter") or "").split(",") if t],
                                 "preloaded": b["f"].get("preLoadedScrap", 0.0)}
                                for b in pb.get("ScrapProjectileModel", [])), None),
            "filters": filters,
            "filter_chance": filter_chance,
            # (Or canCollideWithBloons off: recording dand_l20_r80, the Macaque's BasePlusLightning
            # never collides, its pierce kept, so it stays for good.)
            "no_hit": "FilterAllModel" in filters or f.get("canCollideWithBloons", "runtimeTypeIndex" not in f) is False,
            # ProjectileModel.dontUseCollisionChecker: CollisionChecker.Process skips it.
            "no_checker": bool(f.get("dontUseCollisionChecker")),
            # The bosses' projectile actions (DestroyProjectilesInRadiusAction / ReflectProjectilesInRadiusAction):
            # Projectile.get_CanBeReflected needs canCollideWithBloons and neither PowerProjectile nor
            # CantBeReflected; DontDestroyOnContinue shots aren't destroyed; TrackTarget ones reflect undamped.
            "boss_fx": [bool(f.get("canCollideWithBloons", "runtimeTypeIndex" not in f)), bool(pb.get("PowerProjectileModel")),
                        bool(pb.get("CantBeReflectedModel")), bool(pb.get("DontDestroyOnContinueModel")),
                        bool(pb.get("TrackTargetModel"))],
            # FilterAllExceptTargetModel: hits only the bloon it was aimed at.
            # CollideOnlyWithTargetModel (Sniper, Boomerang glaives...): only its target.
            "only_target": "FilterAllExceptTargetModel" in filters or bool(pb.get("CollideOnlyWithTargetModel"))
                           or any(x and x["type"] == "FilterAllExceptTargetModel" for x in items(f.get("filters"))),
            # CollideOnlyWithTargetModel.collideWithFirstIfInvalidTarget: emitted without a target,
            # its first collision goes through (ignoreFirstCheck).
            "first_if_invalid": bool((pb.get("CollideOnlyWithTargetModel") or [{"f": {}}])[0]["f"].get("collideWithFirstIfInvalidTarget")),
            "exclude_bloons": exclude_bloons,
            "skip_mutated": skip_mutated,
            "need_mutated": need_mutated,
            "exclude_tags": exclude_tags, "require_tags": require_tags, "cant_moab": cant_moab,
            "glue_filter": glue_filter,
            "skip_frozen": skip_frozen,
            "cant_hit": cant_hit,
            "cant_hit_immune": cant_hit_immune,
            "override_filter": out_require_effects,
            "effects": effects,
            "effect_mods": effect_mods,
            # AddBehaviorModifierForTagModel (Corrosive Glue's dot on MOABs): tag, mutatorId,
            # mutatorMultiplier.
            "ab_mods": [{"tag": m["f"].get("tag") or "", "id": m["f"].get("mutatorId") or "", "mult": m["f"].get("mutatorMultiplier", 0.0)}
                        for m in pb.get("AddBehaviorModifierForTagModel", [])],
            "path": path,
            "arrive": arrive,
            "cash": cash,
            "push": push,
            "carry": carry,
            "clear_hits": pb["ClearHitBloonsModel"][0]["f"].get("interval", 0.0) if pb.get("ClearHitBloonsModel") else None,
            # ClearHitBloonsWhenNoLongerCollidingModel (Trample, sword charges, banana peels): a
            # bloon can be hit again once it has stopped touching the projectile.
            "clear_off": bool(pb.get("ClearHitBloonsWhenNoLongerCollidingModel")),
            "spin": (pb.get("RotateModel") or [{"f": {}}])[0]["f"].get("angle", 0.0),
            "on_exhaust": [],
            "on_contact": [],
            "instant": bool(pb.get("InstantModel")),
            # SpawnZombieOnBloonDestroyedModel (Collide @0x180cdfb80, before the damage): a hit that will
            # destroy the bloon takes graveyardManaCost from the paragon's graveyard and emits
            # zombieProjectile at the bloon (singleEmissionModel).
            "zombie": next(({"cost": int(z["f"].get("graveyardManaCost", 0)), "projectile": projectile(deref(z["f"]["zombieProjectile"])),
                             "emission": emission(deref(z["f"].get("singleEmissionModel")))}
                            for z in pb.get("SpawnZombieOnBloonDestroyedModel", []) if deref(z["f"].get("zombieProjectile"))), None),
            # DestroyProjectileIfTowerDestroyedModel: Process (@0x180cb8430) destroys it once its
            # emitting tower is gone.
            "tower_bound": bool(pb.get("DestroyProjectileIfTowerDestroyedModel")),
            # Effects (visual only): CreateEffectOnContactModel at each hit, CreateEffectOnExhausted
            # when its pierce runs out, CreateEffectOnExpireModel when it goes.
            "contact_fx": fx_list(items(f["behaviors"]), "CreateEffectOnContactModel"),
            "exhaust_fx": fx_list(items(f["behaviors"]), "CreateEffectOnExhaustedModel"),
            # CreateEffectOnExhaustFractionModel: [name, scale, fraction, goes with it]: its effect
            # once the projectile's age reaches that fraction of its lifespan, ended with the
            # projectile when its EffectModel has destroyOnTransformDestroy (Exploding Pineapple:
            # the 3-2-1 PineappleCountdown at 0.7, gone with it; its ExplosionMedium at 1.0).
            "fraction_fx": [e + [float(b["f"].get("fraction", 0.0)),
                                 bool(((deref(b["f"].get("effectModel")) or {}).get("f") or {}).get("destroyOnTransformDestroy"))]
                            for b in items(f["behaviors"])
                            if b and (b["type"] == "CreateEffectOnExhaustFractionModel" or b["type"].endswith("_CreateEffectOnExhaustFractionModel"))
                            for e in fx_list([b], "CreateEffectOnExhaustFractionModel")],
            "expire_fx": fx_list(items(f["behaviors"]), "CreateEffectOnExpireModel"),
            # ProjectileCreateEffectOnEmitModel: an effect where it's emitted. Display only.
            "emit_fx": fx_list(items(f["behaviors"]), "ProjectileCreateEffectOnEmitModel"),
            # CreateLightningEffectModel (Druid lightning): a bolt (one of displayPaths, display GUIDs)
            # drawn along each jump for lifeSpan seconds (visual only).
            "bolts": next(({"displays": [d for d in (deref(x["f"].get("displayPaths")) or []) if isinstance(d, str)],
                            "life": x["f"].get("lifeSpan", 0.3)}
                           for x in items(f["behaviors"]) if x and x["type"] == "CreateLightningEffectModel"), None),
            # InstantModel.destroyIfInvalid / dontFollowTarget.
            "instant_destroy": bool(pb.get("InstantModel") and pb["InstantModel"][0]["f"].get("destroyIfInvalid")),
            "instant_once": bool(pb.get("InstantModel") and pb["InstantModel"][0]["f"].get("dontFollowTarget")),
            "instant_keep_z": bool(pb.get("InstantModel") and pb["InstantModel"][0]["f"].get("ignoreTargetZ")),
            "retarget": None,
            "hit_sounds": behavior_sounds(items(f["behaviors"]), "CreateSoundOnProjectileCollisionModel", SOUND_KEYS),
            "expire_sounds": behavior_sounds(items(f["behaviors"]), "CreateSoundOnProjectileExpireModel", SOUND_KEYS),
            "exhaust_sounds": behavior_sounds(items(f["behaviors"]), "CreateSoundOnProjectileExhaustModel", SOUND_KEYS),
            # CreateSoundOnPickupModel (bananas, crates): played when the cash is collected.
            "pickup_sounds": behavior_sounds(items(f["behaviors"]), "CreateSoundOnPickupModel", SOUND_KEYS),
            # ShowTextOnHitModel (Crossbow Master's "Crit!"), ExpireProjectileAtScreenEdgeModel.
            "hit_text": bool(pb.get("ShowTextOnHitModel")),
            # CreateEffectFromCollisionToCollisionModel (Sniper 0-3-x+ bounces, @0x180c9ea30): its
            # effect from the last collision to this one, stretched by the distance / effectLength
            # (visual).
            "bounce_tracer": next(([prefab_name((deref(c["f"].get("effectModel")) or {"f": {}})["f"].get("assetId")), c["f"].get("effectLength", 1.0)]
                                   for c in pb.get("CreateEffectFromCollisionToCollisionModel", [])
                                   if prefab_name((deref(c["f"].get("effectModel")) or {"f": {}})["f"].get("assetId"))), None),
            "expire_at_edge": bool(pb.get("ExpireProjectileAtScreenEdgeModel")),
        }
        for k in ("TrackTargetModel", "TrackTargetWithinTimeModel"):
            if pb.get(k):
                tf = pb[k][0]["f"]
                out["seek"] = {"distance": tf.get("distance", 0.0), "turn_rate": tf.get("turnRate", 360.0),
                               "max_angle": 360.0 if tf.get("ignoreSeekAngle") else tf.get("maxSeekAngle", 360.0),
                               "new_targets": tf.get("trackNewTargets", False),
                               "lifetime": bool(tf.get("useLifetimeAsDistance")),
                               "constantly": bool(tf.get("constantlyAquireNewTarget")),
                               "within": tf.get("timeInFrames") if k == "TrackTargetWithinTimeModel" else None,
                               # Listed before the TravelStrait: it turns before the first move too.
                               "before_travel": (lambda bl: next((i for i, x in enumerate(bl) if x and x["type"] == k), 99)
                                                 < next((i for i, x in enumerate(bl) if x and x["type"] == "TravelStraitModel"), -1))(list(items(f["behaviors"])))}
        # AdoraTrackTargetModel: its own homing (AdoraTrackTarget, ported), on top of TravelStrait.
        if pb.get("AdoraTrackTargetModel"):
            af = pb["AdoraTrackTargetModel"][0]["f"]
            out["adora"] = {"rotation": af.get("rotation", 0.0), "min": af.get("minimumSpeed", 0.0),
                            "max": af.get("maximumSpeed", 0.0), "accel": af.get("acceleration", 0.0),
                            "accel_in": af.get("accelerateInAngle", 0.0),
                            "decel_gt": af.get("startDeceleratingIfAngleGreaterThan", 0.0),
                            "lifespan": af.get("lifespan", 0.0)}
        # TrackTargetAfterDelayModel (Sniper Paragon shrapnel): AdoraTrackTarget's homing after
        # a delay (TrackTargetAfterDelay.Process / UpdateVelocity / UpdateRotation / GetNewTarget,
        # @0x180cf02c0 / @0x180cf09f0 / @0x180cf0600 / @0x180cefc60).
        if pb.get("TrackTargetAfterDelayModel"):
            af = pb["TrackTargetAfterDelayModel"][0]["f"]
            out["adora"] = {"rotation": af.get("rotation", 0.0), "min": af.get("minimumSpeed", 0.0),
                            "max": af.get("maximumSpeed", 0.0), "accel": af.get("acceleration", 0.0),
                            "accel_in": af.get("accelerateInAngle", 0.0), "decel_gt": af.get("startDeceleratingIfAngleGreaterThan", 0.0),
                            "lifespan": af.get("lifespan", 0.0), "after_delay": af.get("delay", 0.0),
                            "target_type": af.get("targetType") or "First"}
        # TrackTargetOrOrbitTowerModel (Dark Dungeons' DungeonStatue light): Game::orbit_track_step.
        # .ctor (VERIFIED-DECOMP 58.2 @0x18154f030): searchDelayFrames = (int)(searchDelay x 60),
        # the *Frames speeds x (1/60), tagsToIgnore = bloonTagFilter.Split (unless null or empty).
        if pb.get("TrackTargetOrOrbitTowerModel"):
            of = pb["TrackTargetOrOrbitTowerModel"][0]["f"]
            out["orbit_track"] = {"range": of.get("maxTargetRange", 0.0), "rotation": of.get("rotation", 0.0),
                                  "min": of.get("minimumSpeed", 0.0), "max": of.get("maximumSpeed", 0.0),
                                  "accel": of.get("acceleration", 0.0), "accel_in": of.get("accelerateInAngle", 0.0),
                                  "decel_gt": of.get("startDeceleratingIfAngleGreaterThan", 0.0),
                                  "orbit_speed": of.get("orbitSpeed", 0.0), "orbit_dist": of.get("orbitDistance", 0.0),
                                  "orbit_tol": of.get("orbitTolerance", 0.0), "search_delay": of.get("searchDelay", 0.0),
                                  # (The Split separator array isn't resolved; the only model's filter,
                                  # "Purple", has no separator either way.)
                                  "ignore_tags": [t for t in (of.get("bloonTagFilter") or "").split(",") if t]}
        if hero_track and "seek" not in out and not pb.get("AdoraTrackTargetModel") and not pb.get("SilasTrackTargetModel"):
            out["seek"] = {"distance": 9999.0, "turn_rate": hero_track.get("rotation", 9.0) * 60.0,
                           "max_angle": 360.0, "new_targets": True}
        # GalvanizedModel (Skywarden x-3+-x blasts; Galvanized.Collide @0x180cbf710, Stun @0x180cc0270):
        # the stage mutators' duration, the stun (damage, duration, speed multiplier).
        # GalvanizedBehavior.ProjectileFilter: GetBehavior<TravelStraitModel> (exact type).
        if pb.get("TravelStraitModel"):
            out["travel_strait"] = True
        if pb.get("GalvanizedModel"):
            gf = pb["GalvanizedModel"][0]["f"]
            out["galvanize"] = [gf.get("duration", 0.0), gf.get("stunDuration", 0.0), gf.get("stunDamage", 0.0), gf.get("stunSpeedMultiplier", 0.0)]
            # Galvanized.Initialise: mutatorDurations from its projectile's BloonTagDamageOverrideModels
            # (each bloonIds entry -> damageAdditive, the stun's seconds for that bloon).
            gp = deref(gf.get("projectile"))
            out["galvanize_durations"] = [[bid, b["f"].get("damageAdditive", 0.0)]
                                          for b in items((gp or {}).get("f", {}).get("behaviors")) if b and b["type"] == "BloonTagDamageOverrideModel"
                                          for bid in items(b["f"].get("bloonIds"))] if gp else []
            # GalvanizedBehavior.OnBloonDamaged (VERIFIED-DECOMP @0x180feec30): a later hit whose
            # DamageModel's damage type (BloonPropertyHelper.GetDamageTypeFromImmunities, an exact
            # immuneBloonProperties lookup, .cctor @0x1804ddde0: Sharp 0x11, Shatter 1, Explosion 2,
            # Fire 8, Cold 5, Glacier 4, Energy 0x49, Plasma 0x48, Frigid 0xC, Acid 0x40, Normal 0) is
            # in chainLightningDamageTypes emits `projectile` from the bloon (EmitProjectile @0x180fede60).
            types = {"Sharp": 0x11, "Shatter": 1, "Explosion": 2, "Fire": 8, "Cold": 5, "Glacier": 4,
                     "Energy": 0x49, "Plasma": 0x48, "Frigid": 0xC, "Acid": 0x40, "Normal": 0}
            if gp:
                out["galvanize_chain"] = {"types": [types[t] for t in items(gf.get("chainLightningDamageTypes")) if t in types],
                                          "projectile": projectile(gp, 1), "emission": emission(deref(gf.get("emission"))),
                                          # GalvanizedBehavior.Process / IsTargetInSeekAngleRange / UpdateRotation
                                          # (VERIFIED-DECOMP @0x180feefb0 / @0x180fee990 / @0x180fef420): the magnet.
                                          "magnet": [gf.get("radius", 0.0), gf.get("turnStrength", 0.0), gf.get("maxAngle", 0.0)],
                                          # 58.0's emitCooldown (s): OnBloonDamaged (@0x181326900) emits only
                                          # while the behaviour's countdown is 0, then sets it to
                                          # (int)(emitCooldown x 60); Process (@0x181326d20) counts it down.
                                          "cooldown": gf.get("emitCooldown", 0.0),
                                          "magnet_props": sum({"Lead": 1, "Black": 2, "White": 4, "Purple": 8, "Frozen": 16, "Immune": 32, "Glass": 64}.get(t, 0) for t in items(gf.get("magnetBloonProperties")))}
        # WindlashModel (Skywarden 3xx and 4xx / 5xx bolts; Windlash.Collide @0x180cf8360, the bloon's
        # WindlashBehavior @0x18103c220): duration, distances, windInterval, speedMultiplier,
        # affectMoab; the arrows (windProjectile through its ArcEmission) from stage 2.
        if pb.get("WindlashModel"):
            wl = pb["WindlashModel"][0]["f"]
            arrow = deref(wl.get("windProjectile"))
            out["windlash"] = {"duration": wl.get("windlashDuration", 0.0), "min": wl.get("distanceMin", 0.0), "max": wl.get("distanceMax", 0.0),
                               "interval": wl.get("windInterval", 0.0), "speed": wl.get("speedMultiplier", 1.0), "moab": bool(wl.get("affectMoab")),
                               "arrow": projectile(arrow, depth + 1) if arrow and depth < 4 else None,
                               "arrow_emission": emission(deref(wl.get("emission"))) if deref(wl.get("emission")) else None}
            vac = deref(wl.get("vacuumProjectile"))
            ve = deref(wl.get("vacuumEmission"))
            if vac and depth < 4:
                out["windlash"]["vacuum"] = projectile(vac, depth + 1)
                out["windlash"]["vacuum_at"] = [float((ve or {}).get("f", {}).get("count", 1)), float((ve or {}).get("f", {}).get("spacing", 0.0))]
        # LightningRodEmitModel (Skywarden x-5-x blasts; LightningRodEmit.Collide @0x180cc9580, pass
        # -1): a rod at the hit bloon's closest path point once per `cooldown`, unless one of the
        # tower's rods is within minEmitDistance; the rod (LightningRodModel: radius, scaled by
        # the tower's range over towerBaseRadius, zapCooldown, its Lightning).
        if pb.get("LightningRodEmitModel") and depth < 4:
            rf = pb["LightningRodEmitModel"][0]["f"]
            rp = deref(rf.get("projectile"))
            out["rod_emit"] = {"cooldown": rf.get("cooldown", 0.0), "min_dist": rf.get("minEmitDistance", 0.0),
                               "rod": projectile(rp, depth + 1) if rp else None}
        # EmitOnDamageWithStateModel (EmitOnDamageWithState.OnBloonDegrade @0x180cbafd0): FrozenRemains
        # where this projectile degrades a bloon (with the state / id filters).
        if pb.get("EmitOnDamageWithStateModel") and depth < 4:
            out["state_emits"] = [{"must_pop": bool(m["f"].get("mustBePopped")),
                                   "states": [t for t in items(m["f"].get("bloonStates")) if isinstance(t, str)],
                                   "ids": [t for t in items(m["f"].get("bloonIds")) if isinstance(t, str)],
                                   "projectile": projectile(deref(m["f"].get("projectile")), depth + 1)}
                                  for m in pb["EmitOnDamageWithStateModel"] if deref(m["f"].get("projectile"))]
        if pb.get("LightningRodModel") and depth < 4:
            rf = pb["LightningRodModel"][0]["f"]
            zp = deref(rf.get("projectile"))
            out["rod"] = {"radius": rf.get("radius", 0.0), "scale": bool(rf.get("scaleWithTowerRadius")),
                          "base": rf.get("towerBaseRadius", 0.0), "zap_cd": rf.get("zapCooldown", 0.0),
                          "zap": projectile(zp, depth + 1) if zp else None}
        # CollideReducePierceForBloonStateModel: a synced draw per hit (its 50% check against a 0..1
        # draw never adds pierce; Collide @0x180c9cf60).
        if pb.get("CollideReducePierceForBloonStateModel"):
            out["pierce_draw"] = True
        if pb.get("WindModel"):
            wf = pb["WindModel"][0]["f"]
            out["wind"] = {"min": wf["distanceMin"], "max": wf["distanceMax"], "chance": wf.get("chance", 0.0),
                           "moabs": wf.get("affectMoab", False), "tag_scale": wf.get("distanceScaleForTags", 0.0),
                           "tags": [t for t in (wf.get("distanceScaleForTagsTags") or "").split(",") if t]
                           + [t for t in items(wf.get("distanceScaleForTagsTagsList")) if isinstance(t, str)],
                           # MoveWithWind: the bloon is carried at speedFrames x this to its spot.
                           "speed_mult": wf.get("speedMultiplier", 1.0),
                           "tag_filter": [t for t in items(wf.get("tagFilter")) if isinstance(t, str)],
                           "tag_inclusive": bool(wf.get("tagInclusive", False)),
                           # Projectile.CollideBloon runs the behaviours in projectileBehaviorsOrderedByPass
                           # (VERIFIED-DECOMP @0x180c8b970): a WindModel listed before the DamageModel (same
                           # pass) rolls before the damage (the Super Monkey's chance-0 blasts).
                           "first": (lambda tl: "DamageModel" in tl and tl.index("WindModel") < tl.index("DamageModel")
                                     and (pb["WindModel"][0]["f"].get("collisionPass", 0) <= pb["DamageModel"][0]["f"].get("collisionPass", 0)))(
                                         [b["type"] for b in items(f["behaviors"]) if b])}
        # Skywarden: ChilledModel slows non-MOABs to `multiplier` for slowDuration. (WindlashModel is
        # `windlash` above: its push comes from WindlashBehavior on the bloon, not at the hit.)
        for c in pb.get("ChilledModel", []):
            cf = c["f"]
            out["chill"] = cf.get("chilledDuration", 0.0)
            # Chilled.SlowNearby (VERIFIED-DECOMP @0x180c9b870), on a hit of a bloon past stage 1:
            # the bloons in the projectile's zone (slowRadius, BloonFilter: no 0x1000 / 0x8000 tags)
            # get radiusSlowMutator (radiusMultiplier), a MOAB-class one with affectMoab the
            # moabRadiusSlowMutator (moabStageTwoSlowMod), for slowDuration.
            # Chilled.EmitIceShrapnel (VERIFIED-DECOMP @0x180c9a170), once per projectile on a hit of
            # a bloon past stage 2: BloonManager.GetTargets(shrapnelRange, Close, shrapnelCount)
            # from the projectile, `projectile` through `emission` at the hit bloon for each.
            sp = deref(cf.get("projectile"))
            if sp and depth < 4:
                out["chill_shrapnel"] = {"range": cf.get("shrapnelRange", 0.0), "count": int(cf.get("shrapnelCount", 0) or 0),
                                         "projectile": projectile(sp, depth + 1), "emission": emission(deref(cf.get("emission")))}
            out["chill_nearby"] = {"radius": cf.get("slowRadius", 0.0), "mult": cf.get("radiusMultiplier", 1.0),
                                   "moab_mult": cf.get("moabStageTwoSlowMod", 1.0), "moab": bool(cf.get("affectMoab")),
                                   "lifespan": cf.get("slowDuration", 0.0)}
            # Chilled.Collide (VERIFIED-DECOMP @0x180c99c50): if WillDamageBloon, on the projectile's
            # first such hit, unless the bloon has the slow already.
            # (It lasts one pop: recording sky_003 rt 2555, a chilled Black's Pinks at 0.75 x;
            # sky_004 rt 1910, a chilled Black popped two layers to a Yellow at full speed.)
            effects.append({"kind": "slow", "id": "Skywarden:Chilled", "mult": cf.get("multiplier", 0.0),
                            "lifespan": cf.get("slowDuration", 0.0), "layers": 2, "glue": 0, "refresh": False,
                            "unique": True, "only_if_damaged": True, "first_hit_only": True,
                            "tags": ["!Moabs"]})
            # (With affectMoab a MOAB-class bloon gets its own slow, moabStageOneSlowMod: recording
            # sky_004 rt 80, a MOAB at 0.9 x speed.)
            if cf.get("affectMoab"):
                effects.append({"kind": "slow", "id": "Skywarden:Chilled", "mult": cf.get("moabStageOneSlowMod", 1.0),
                                "lifespan": cf.get("slowDuration", 0.0), "layers": 2, "glue": 0, "refresh": False,
                                "unique": True, "only_if_damaged": True, "first_hit_only": True, "tags": ["Moabs"]})
        # KnockBloonOutOfBoundsModel (Portable Lake Pro 0-3-0): KnockOutOfBoundsMutator for 999
        # layers (mult: bloonTravelSpeed per frame, damage: bloonSpinSpeed, visual).
        if pb.get("KnockBloonOutOfBoundsModel"):
            kf = pb["KnockBloonOutOfBoundsModel"][0]["f"]
            effects.append({"kind": "out_of_bounds", "id": "KnockOutOfBounds", "mult": kf.get("bloonTravelSpeed", 0.0),
                            "damage": kf.get("bloonSpinSpeed", 0.0), "lifespan": 0.0, "layers": 999, "glue": 0,
                            "refresh": False, "unique": True, "only_if_damaged": False, "tags": []})
        if pb.get("RemoveBloonModifiersModel"):
            rf = pb["RemoveBloonModifiersModel"][0]["f"]
            out["decamo"] = bool(rf.get("cleanseCamo"))
            out["decamo_needs_damage"] = bool(rf.get("cleanseOnlyIfDamaged", False))
            # RemoveBloonModifiers.GetCleansed (VERIFIED-DISASM @0xcd5d90) strips "Camo", "Regrow"
            # and "Fortified" from the bloon id; cleanseLead then deals a Lead its health
            # (Collide @0xcd5820).
            out["cleanse_regrow"] = bool(rf.get("cleanseRegen"))
            out["cleanse_fortified"] = bool(rf.get("cleanseFortified"))
            out["cleanse_lead"] = bool(rf.get("cleanseLead"))
            # RemoveBloonModifiers.Collide (VERIFIED-DECOMP @0x180cd5820): nothing on a bloon with a
            # tag of bloonTagExcludeList, nor on one missing a tag of bloonTagExplicitList.
            out["cleanse_exclude"] = [t for t in (deref(rf.get("bloonTagExcludeList")) or []) if isinstance(t, str)]
            out["cleanse_require"] = [t for t in (deref(rf.get("bloonTagExplicitList")) or []) if isinstance(t, str)]
            # The later RemoveBloonModifiersModels, each its own Collide in behaviour order (Ezili's
            # BaseProjectile / Splat: RemoveDdtCamo / SplatRemoveDdtCamo, cleanseCamo on Ddt only;
            # recording types_t93/ezili_l20_t93 rt 796, P-CLEANSEMORE).
            more = [{"decamo": bool(mf.get("cleanseCamo")), "needs_damage": bool(mf.get("cleanseOnlyIfDamaged", False)),
                     "regrow": bool(mf.get("cleanseRegen")), "fortified": bool(mf.get("cleanseFortified")),
                     "lead": bool(mf.get("cleanseLead")),
                     "exclude": [t for t in (deref(mf.get("bloonTagExcludeList")) or []) if isinstance(t, str)],
                     "require": [t for t in (deref(mf.get("bloonTagExplicitList")) or []) if isinstance(t, str)]}
                    for mf in (m["f"] for m in pb["RemoveBloonModifiersModel"][1:])]
            if more:
                out["cleanse_more"] = more
        # TravelAlongPathModel (Sword Charge): moves along the track at `speed` for `lifespan`,
        # from its end back when `reverse`.
        if pb.get("TravelAlongPathModel"):
            tf = pb["TravelAlongPathModel"][0]["f"]
            out["track_travel"] = {"speed": tf.get("speed", 0.0), "lifespan": tf.get("lifespan", 0.0), "reverse": bool(tf.get("reverse")),
                                   # disableRotateWithPathDirection (the Necromancer's undead): it keeps the
                                   # rotation it was made with instead of turning along the track.
                                   "fixed_rotation": bool(tf.get("disableRotateWithPathDirection"))}
        # FallToGroundModel (Monkey Ace pineapples): [timeToTake, groundOffset, expireOnContact].
        if pb.get("FallToGroundModel"):
            ff = pb["FallToGroundModel"][0]["f"]
            out["fall"] = [ff.get("timeToTake", 1.0), ff.get("groundOffset", 0.0), bool(ff.get("expireOnContact"))]
        # ScaleProjectileOverTimeModel: [baseScale, maxScale, scalePerSecond]; the collision radius
        # is scale x the model's radius.
        if pb.get("ScaleProjectileOverTimeModel"):
            sf = pb["ScaleProjectileOverTimeModel"][0]["f"]
            out["scale_over_time"] = [sf.get("baseScale", 1.0), sf.get("maxScale", 1.0), sf.get("scalePerSecond", 0.0)]
        # ScaleDamageWithTimeModel (Mermonkey): damage grows with the time flown.
        if pb.get("ScaleDamageWithTimeModel"):
            sf = pb["ScaleDamageWithTimeModel"][0]["f"]
            out["scale_damage"] = [sf.get("baseDamage", 0.0), sf.get("scalePerSecond", 0.0), sf.get("maxDamage", 1.0)]
        out["state_mods"] = [{"states": ([sf["bloonState"]] if sf.get("bloonState") else [])
                              + [t for t in items(sf.get("bloonStates")) if isinstance(t, str)],
                              "mult": sf.get("damageMultiplier", 1.0), "add": sf.get("damageAdditive", 0.0),
                              # bloonState alone: ContributionMutator.Mutate tests it for "Stun".
                              "state": sf.get("bloonState") or "",
                              # mustBeModified: the state's mutator must have mutated the bloon.
                              "must_mod": bool(sf.get("mustBeModified"))}
                             for sf in (s["f"] for s in pb.get("DamageModifierForBloonStateModel", []))]
        # SilasApplyRimeModel (Silas): hit bloons get Rime, a lasting slow (speedModifier, MOABs
        # moabSpeedModifier), and IncreaseDamageFromTypeModel adds `amount` damage to hits on
        # rimed bloons. STAND-IN P-RIME: Rime lasts until popped; its freeze / shatter explosion
        # isn't modelled.
        for s2 in pb.get("SilasApplyRimeModel", []):
            sf = s2["f"]
            rid = sf.get("rimeMutationId") or "Silas:Rime"
            # (SilasApplyRime.Collide @0x180cdb8c0: AddMutatorForNumLayers(rime mutator, every layer):
            # recording silas_l03_r20 rt 43, "Silas:Rime time -1 layers 2147483647".)
            # The Rime mutator's IncreaseDamageFromTypeModel (IncreaseDamageFromType.GetModifiedDamage,
            # VERIFIED-DECOMP @0x180ff8630): a hit whose immuneBloonProperties (useOriginalType: the
            # model's own) equals GetImmunitiesFromDamageType of one of its damageTypes does `amount`
            # more, on a bloon without armour. Silas's own shot is Frigid (12): recording
            # silas_l03_r20 rt 95, shot 476's 0 damage pops its rimed Black (the shot's first
            # collision at rt 43 met it unrimed; its later H lines at 44-58 keep pierce 9: no
            # collisions). Top-level effect_type_bonus by mutator id.
            dtypes = {"Sharp": 0x11, "Shatter": 1, "Explosion": 2, "Fire": 8, "Cold": 5, "Glacier": 4,
                      "Energy": 0x49, "Plasma": 0x48, "Frigid": 0xC, "Acid": 0x40, "Normal": 0}
            bonus = 0.0
            for x in items(sf.get("behaviors")):
                if x and x["type"] == "IncreaseDamageFromTypeModel":
                    xf = x["f"]
                    bonus += xf.get("amount", 0.0)
                    type_bonus[rid] = {"masks": sorted({dtypes[t] for t in items(xf.get("damageTypes")) if isinstance(t, str) and t in dtypes}),
                                       "original": bool(xf.get("useOriginalType"))}
            effects.append({"kind": "slow", "id": rid, "mult": sf.get("speedModifier", 1.0), "lifespan": 9999.0,
                            "layers": 2147483647, "glue": 0, "refresh": True, "tags": [], "bonus": bonus,
                            "mult_by_class": {k.upper(): sf.get(k + "SpeedModifier", sf.get("speedModifier", 1.0))
                                              for k in ("moab", "ddt", "bfb", "zomg")}})
            # (Rimed already: the freeze and the explosion, Game::silas_rime_hit.)
            dm = deref(sf.get("damageModel"))
            out["silas_rime"] = {"rime_id": rid, "freeze_id": sf.get("freezeMutationId") or "Ice:Regular:Freeze",
                                 "frames": int(sf.get("freezeLifespan", 0.0) * 60), "layers": int(sf.get("freezeLayers", 1)),
                                 "immune": int(dm["f"].get("immuneBloonProperties", 0)) if dm else 0,
                                 "moabs": bool(sf.get("canFreezeMoabs")),
                                 "explosion": ({"projectile": projectile(deref(sf["explosionProjectileModel"]), depth + 1),
                                                "emission": emission(deref(sf.get("explosionEmissionModel")))}
                                               if deref(sf.get("explosionProjectileModel")) and depth < 3 else None)}
        # DelayBloonChildrenSpawningModel (Pat's Big Squeeze): Collide (VERIFIED-DECOMP @0x180cb75e0)
        # gives the bloon's layers a WindMutator -> PatsBigSqueezeWind (startLocation the shot's
        # position, framesToWait lifespanFrames).
        # AddCorvusManaModel: OnEmit (VERIFIED-DECOMP @0x180c83ee0) gives Corvus amountOnEmit mana when
        # it is over 0; Collide (@0x180c83d60) the bloon's damageResult.nonRegrowDamage.
        if pb.get("AddCorvusManaModel"):
            out["mana"] = pb["AddCorvusManaModel"][0]["f"].get("amountOnEmit", 0)
        # ProjectileCreateShieldOnPop.OnBloonDegrade (VERIFIED-DISASM @0x180cd1c80): with
        # Simulation.canAddExtraShield, shield = min(shield + shieldPerPop x numOfDegrades, maxExtraShield).
        if pb.get("ProjectileCreateShieldOnPopModel"):
            sf = pb["ProjectileCreateShieldOnPopModel"][0]["f"]
            out["shield_on_pop"] = [float(sf.get("shieldPerPop", 0)), float(sf.get("maxExtraShield", 0))]
        if pb.get("DelayBloonChildrenSpawningModel"):
            df = pb["DelayBloonChildrenSpawningModel"][0]["f"]
            out["squeeze_frames"] = df.get("lifespanFrames") or int(df.get("lifespan", 0.0) * 60)
        # SyncProjectileMovementToTowerModel (Corvus's Spirit's body): Process (VERIFIED-DECOMP
        # @0x180ce0f90) puts it on its tower's position, TruncateVector3(1).
        if pb.get("SyncProjectileMovementToTowerModel"):
            out["sync_tower"] = True
        if haunt_spec:
            out["haunt"] = haunt_spec
        # IgnoreCollisionAfterCollideModel: Collide (VERIFIED-DISASM @0x180cc0fd0) notes the frame,
        # FilterCollision (@0x180cc1000) lets a bloon through once (now - it) >= (int)(timeAfterCollide x 60)
        # (recording rosalia_l10_r40: a grenade hits at 835 and 838).
        if pb.get("IgnoreCollisionAfterCollideModel"):
            out["ignore_after"] = float(int(pb["IgnoreCollisionAfterCollideModel"][0]["f"].get("timeAfterCollide", 0.0) * 60.0))
        if pb.get("RetargetOnContactModel"):
            rf = pb["RetargetOnContactModel"][0]["f"]
            # (Behaviours Process in model order: a TravelStrait listed before it has moved the
            # shot this frame when a delayed bounce re-aims it.)
            kinds = [b["type"] for b in items(f["behaviors"]) if b]
            after = "TravelStraitModel" in kinds and kinds.index("TravelStraitModel") < kinds.index("RetargetOnContactModel")
            out["retarget"] = {"distance": rf["distance"], "max_bounces": rf["maxBounces"], "delay": rf["delay"],
                               # RetargetOnContact.BloonFilter (VERIFIED-DECOMP @0x180cd7e90): none nearer than minDistance.
                               "min_distance": rf.get("minDistance", 0.0),
                               "expire_if_none": rf.get("expireIfNoTargetFound", False), "after_travel": after,
                               # RetargetOnContact.Retarget (VERIFIED-DECOMP 58.2 @0x180ffdfe0) ->
                               # BloonManager.GetTarget (@0x18130ada0) by targetType: Close the
                               # closest; else GetTargets' first (unsorted for an unnamed type).
                               "target_type": rf.get("targetType") or ""}
        if pb.get("LightningModel"):
            # HYPOTHESIS P-LIGHTNING: an instant shot that chains to the closest unhit bloon within
            # splitRange every `delay` until its pierce is used (the split into `splits` branches
            # isn't modelled).
            lf = pb["LightningModel"][0]["f"]
            out["instant"] = True
            # Lightning.Process hits its targets itself (Projectile.CollideBloons), not through the
            # CollisionChecker that dontUseCollisionChecker skips.
            out["lightning"] = True
            # Lightning.Process (@0x180cc84d0): splitRange, splits, targetLast, delay (its own bounce
            # in Game; no RetargetOnContact).
            out["lightning_split"] = [lf["splitRange"], float(lf.get("splits", 0)), 1.0 if lf.get("targetLast") else 0.0, lf["delay"]]
            out["lifespan"] = max(out["lifespan"] or 0.0, lf["delay"] * (f["pierce"] + 1) + 0.1)
        if pb.get("AcidPoolModel"):
            ap = pb["AcidPoolModel"][0]["f"]
            out["lifespan"] = ap["lifespan"]
            if ap.get("lifespanIfMisses", 0.0) > 0:
                out["acid_pool"] = {"lifespan": ap["lifespanIfMisses"], "radius": ap["radiusIfMisses"], "pierce": ap["pierce"]}
        # JungleVineEffect.Collide (VERIFIED-DECOMP @0x180cc23b0): the emitting weapon's
        # JungleVineLimitProjectile.AddLimiter(ageingDestroyModel.timeFrames + grab frames);
        # AgeingDestroyModel.set_Time: timeFrames = (int)(time * 60).
        if pb.get("JungleVineEffectModel"):
            jf = pb["JungleVineEffectModel"][0]["f"]
            # Its displays (visual): displayFrontAssetId (the wrap) and displayBackAssetId (the
            # growth behind the bloon), exported as effects.
            out["vine_display"] = [prefab_name(jf.get("displayFrontAssetId")), prefab_name(jf.get("displayBackAssetId"))] \
                if prefab_name(jf.get("displayFrontAssetId")) and prefab_name(jf.get("displayBackAssetId")) else None
            ad = deref(pb["JungleVineEffectModel"][0]["f"].get("ageingDestroyModel"))
            out["vine_frames"] = int(struct.unpack("<f", struct.pack("<f", struct.unpack("<f", struct.pack("<f", (ad or {}).get("f", {}).get("time", 0.0)))[0] * 60.0))[0])
        # CreateGreatWhiteEffectModel (Beast Handler 3xx+ water pet's Explosion; CreateGreatWhiteEffect
        # .Collide @0x180ca0a30, GreatWhiteEffect @0x18102c8a0..): grab and pull a bloon. Frame counts
        # as GreatWhiteEffectModel.ctor (@0x1811903c0): (int)(seconds x 60) in f32.
        if pb.get("CreateGreatWhiteEffectModel"):
            gf = pb["CreateGreatWhiteEffectModel"][0]["f"]
            f32 = lambda v: struct.unpack("<f", struct.pack("<f", v))[0]
            frames = lambda v: int(f32(f32(v) * 60.0))
            grab_name = gf.get("maxGrabBloonName") or ""
            layer = next((r["f"].get("layerNumber") for r in objs.values()
                          if r["type"] == "BloonModel" and r["f"].get("_name") == grab_name), None) if grab_name else None
            out["great_white"] = {
                "max_layer": layer, "max_pull_rbe": gf.get("maxPullRbe", 0),
                # Its display (the shark holding the bloon; animated under models/extra), visual.
                "display": prefab_name(gf.get("display")),
                "pop_scale": gf.get("bloonPopTimeScale", 0.0), "post_drag_frames": frames(gf.get("postDragTime", 0.0)),
                "max_moab_time": gf.get("maxMoabGrabTime", 0.0), "moab_dps": gf.get("moabDamagePerSecond", 0),
                # SetGrabbedBloon's percent branch caps by GreatWhiteEffectModel +0x6c, this one.
                "max_moab_time_mega": gf.get("maxMoabGrabTimeMegalodon", 0.0),
                "moab_pct": gf.get("maxMoabDamagePercentPerSecond", 0.0),
                "exit_frames": frames(gf.get("exitAnimationTime", 0.0)), "retreat_frames": frames(gf.get("playRetreatAnimationAt", 0.0)),
                "thrash_frames": frames(gf.get("thrashingProjectileRate", 0.0)),
                "thrash": projectile(deref(gf.get("thrashingProjectileModel")), depth + 1) if deref(gf.get("thrashingProjectileModel")) else None,
                "emission": emission(deref(gf.get("emissionModel"))),
                # bloonFollowProjectileModel: what a bloon it can't pull gets latched with.
                "follow": projectile(deref(gf.get("bloonFollowProjectileModel")), depth + 1) if deref(gf.get("bloonFollowProjectileModel")) else None,
            }
        if pb.get("RefreshPierceModel"):
            out["refresh_pierce"] = pb["RefreshPierceModel"][0]["f"]["interval"]
            # RefreshPierceModel ctor (VERIFIED-DECOMP @0x1811f93d0): isBuffedByRate (+0x38);
            # RefreshPierce.Process scales intervalFrames by the tower's GetTotalRateModifier.
            out["refresh_pierce_rate"] = bool(pb["RefreshPierceModel"][0]["f"].get("isBuffedByRate", False))
        # RemoveMutatorsFromBloonModel: by key (contained in the id), and by mutatorIds ("=id",
        # the whole id: Icicles, the Bloon Solver).
        out["remove_effects"] = [k.strip() for r in pb.get("RemoveMutatorsFromBloonModel", [])
                                 for k in (r["f"].get("key") or "").split(",") if k.strip()] +                                 ["=" + k.strip() for r in pb.get("RemoveMutatorsFromBloonModel", [])
                                 for k in (r["f"].get("mutatorIds") or "").split(",") if k.strip()]
        # PsiEffectModel (Psi): PsiEffect.Collide (VERIFIED-DECOMP @0x180cd3850): [damagePerTick,
        # tickRate, superCeramicPenalty, maxDurationFrames].
        out["psi"] = next(([float(x["f"].get("damagePerTick", 1)), float(x["f"].get("tickRate", 0.2)),
                            float(x["f"].get("superCeramicPenalty", 0)), float(int(round(x["f"].get("maxDuration", 15.0) * 60)))]
                           for x in pb.get("PsiEffectModel", [])), None)
        # (PsiBloonBehavior.OnDestroy @0x181005390: projectileOnBloonDestroyModel through
        # emissionOnBloonDestroy at the bloon, before its Damage: Psi 10+'s DestructiveResonance.)
        out["psi_destroy"] = next(({"projectile": projectile(deref(x["f"]["projectileOnBloonDestroyModel"]), depth + 1),
                                    "emission": emission(deref(x["f"].get("emissionOnBloonDestroy")))}
                                   for x in pb.get("PsiEffectModel", []) if deref(x["f"].get("projectileOnBloonDestroyModel")) and depth < 3), None)
        # PsiPsionicScreamModel (Psi 20's Psionic Scream): PsiPsionicScream.Collide (VERIFIED-DECOMP
        # @0x180cd3b60): a syncedRandom draw per bloon; above psiEffectChance WindModel's
        # AddBehaviorToBloonMutator (distractDistanceMin / Max, speedMultiplier; none on a carried
        # bloon), else its psiEffectModel's hold for GetFramesUntilBloonCompletelyPopped frames
        # (recording psi_l20_r80 rt 401: a ZOMG held 900 frames).
        out["psi_scream"] = None
        for x in pb.get("PsiPsionicScreamModel", []):
            xf = x["f"]
            pe = deref(xf.get("psiEffectModel"))
            pef = pe["f"] if pe else {}
            pd = deref(pef.get("projectileOnBloonDestroyModel"))
            out["psi_scream"] = {
                "chance": xf.get("psiEffectChance", 0.5),
                "wind": {"first": False, "min": xf.get("distractDistanceMin", 0.0), "max": xf.get("distractDistanceMax", 0.0),
                         "chance": 1.0, "moabs": True, "tag_scale": 0.0, "tags": [], "speed_mult": xf.get("speedMultiplier", 1.0)},
                "psi": [float(pef.get("damagePerTick", 1)), float(pef.get("tickRate", 0.2)),
                        float(pef.get("superCeramicPenalty", 0)), float(int(round(pef.get("maxDuration", 15.0) * 60)))],
                "psi_destroy": ({"projectile": projectile(pd, depth + 1), "emission": emission(deref(pef.get("emissionOnBloonDestroy")))}
                                if pd and depth < 3 else None),
            }
        # SilasTrackTargetModel: [minimumSpeedFrames, maximumSpeedFrames, accelerationFrames,
        # lifespanFrames, projectileWaitTime frames] (SilasTrackTarget, VERIFIED-DECOMP @0x180cdc970).
        # (The model's ...Frames are speed x (1 / 60f) in float32: 600 -> 10.000001; recording
        # silas_l03_r20 rt 287, shot 508 at its top speed one ulp past 10.)
        def per_frame(v):
            import struct
            f32 = lambda z: struct.unpack("<f", struct.pack("<f", z))[0]
            return f32(f32(v) * f32(1.0 / 60.0))
        out["silas"] = next(([float(x["f"].get("minimumSpeedFrames") or per_frame(x["f"].get("minimumSpeed", 0.0))),
                              float(x["f"].get("maximumSpeedFrames") or per_frame(x["f"].get("maximumSpeed", 0.0))),
                              float(x["f"].get("accelerationFrames") or per_frame(x["f"].get("acceleration", 0.0))),
                              float(x["f"].get("lifespanFrames") or int(round(x["f"].get("lifespan", 0.0) * 60))),
                              float(int(x["f"].get("projectileWaitTime", 0.0) * 60))]
                             for x in pb.get("SilasTrackTargetModel", [])), None)
        # LatchToBloonModel (the Great White's BloonFollowProjectile; LatchToBloon.Process
        # @0x180cc7200, SetTarget @0x180cc7670, OnDestroy @0x180cc7110): it rides its bloon,
        # slowing it, until the bloon is lost or it ages out.
        if pb.get("LatchToBloonModel"):
            lf = pb["LatchToBloonModel"][0]["f"]
            out["latch"] = {"rotate": bool(lf.get("rotateWithBloon")), "post_frames": lf.get("postBloonDestroyTimeFrames", 0),
                            "post_time": lf.get("postBloonDestroyTime", 0.0), "speed": lf.get("bloonSpeedMultiplier", 1.0)}
        # CreateProjectilesInAreaModel (Rosalia's Scatter Missile): CreateProjectilesInArea.Process
        # (VERIFIED-DECOMP @0x180ca8fa0): from initialDelayFrames after it is made, every
        # intervalFrames up to maxProjectileCount, the projectile at GetNextProjectilePosition
        # (@0x180ca8ab0): a SeededRandom point within range.
        # KineticChargeProjectileModel (Rosalia's Kinetic Charge): KineticChargeProjectile
        # (VERIFIED-DECOMP SetStartPosition @0x180cc60a0, Process @0x180cc5b00, UpdateMovement
        # @0x180cc63d0, Collide @0x180cc41e0, AttachToBloon @0x180cc3f80, Explode @0x180cc42c0).
        if depth < 3 and pb.get("KineticChargeProjectileModel"):
            kf = pb["KineticChargeProjectileModel"][0]["f"]
            out["kinetic"] = {"deploy_r": kf.get("deployRadiusMax", 0.0), "deploy_frames": kf.get("deployTimeFrames", 60),
                              "duration_frames": kf.get("durationFrames", 600), "speed": kf.get("travelSpeed", 0.0),
                              "max_add": kf.get("maxAdditionalDamageAmount", 0), "max_taken": kf.get("damageTakenMaxAmount", 0),
                              "explosion": projectile(deref(kf["projectileExplosionModel"]), depth + 1),
                              "emission": emission(deref(kf.get("singleEmissionModel")))}
            out["no_hit"] = True
        if depth < 3 and pb.get("CreateProjectilesInAreaModel"):
            cf = pb["CreateProjectilesInAreaModel"][0]["f"]
            out["area_spawn"] = {"interval": cf.get("intervalFrames", 1), "range": cf.get("range", 0.0),
                                 "initial": cf.get("initialDelayFrames", 0), "max": cf.get("maxProjectileCount", 0),
                                 "projectile": projectile(deref(cf["projectileModel"]), depth + 1),
                                 "emission": emission(deref(cf.get("emissionModel")))}
        if depth < 3 and pb.get("CreateProjectileOnIntervalModel"):
            cf = pb["CreateProjectileOnIntervalModel"][0]["f"]
            out["on_interval"] = {"frames": cf["intervalFrames"], "range": cf.get("range", 0.0),
                                  # isBuffedByRate: OnEmit (@0x180ca5400) scales intervalFrames by
                                  # Tower.GetTotalRateModifier.
                                  "buffed": bool(cf.get("isBuffedByRate")),
                                  "only_if_target": cf.get("onlyIfHasTarget", False),
                                  # onlyEmitOnce (DanDMonke's net): one shot, then no more.
                                  "once": bool(cf.get("onlyEmitOnce")),
                                  "projectile": projectile(deref(cf["projectile"]), depth + 1),
                                  "emission": emission(deref(cf.get("emission")))}
        # Projectile.CollideBloon (VERIFIED-DISASM @0xc8b970) runs the behaviours ordered by
        # collisionPass, keeping the model's order within a pass: a behaviour in a later pass than
        # the DamageModel, or listed after it in the same pass, sees the hit's damage done
        # (recording wizard_020: a Fireball that pops a Red explodes where the fireball was).
        order = [b for b in items(f["behaviors"]) if b]
        dmg_at = next(((i, b["f"].get("collisionPass", 0)) for i, b in enumerate(order) if b["type"] in ("DamageModel", "DamageInRingRadiusModel")), None)
        def after_damage(b):
            if dmg_at is None:
                return False
            k = (b["f"].get("collisionPass", 0), next(i for i, x in enumerate(order) if x is b))
            return k > (dmg_at[1], dmg_at[0])
        if depth < 3:
            for cc in pb.get("CreateProjectileOnContactModel", []):
                cf = cc["f"]
                out["on_contact"].append({"projectile": projectile(deref(cf["projectile"]), depth + 1),
                                          "emission": emission(deref(cf["emission"])),
                                          "pass_on_collided": cf.get("passOnCollidedWith", False),
                                          # dontCreateAtBloon: made where the shot is, not on the bloon.
                                          "at_shot": bool(cf.get("dontCreateAtBloon", False)),
                                          "pass_dir": bool(cf.get("passOnDirectionToContact", False)),
                                          "after_damage": after_damage(cc),
                                          # Listed after a RetargetOnContactModel: a hit that finds no
                                          # next target (expireIfNoTargetFound) ends the shot first
                                          # (recording rosalia_l20_r80 rt 408: no Cluster).
                                          "after_retarget": any(x["type"] == "RetargetOnContactModel" for x in order[:next(i for i, x in enumerate(order) if x is cc)])})
            for cc in pb.get("EmitOnDamageModel", []):
                cf = cc["f"]
                out["on_contact"].append({"projectile": projectile(deref(cf["projectile"]), depth + 1),
                                          "emission": emission(deref(cf["emission"])), "on_damage": True})
            # EmitOnPopModel (Ice shards): only on hits that pop the bloon.
            for cc in pb.get("EmitOnPopModel", []):
                cf = cc["f"]
                if deref(cf.get("projectile")):
                    out["on_contact"].append({"projectile": projectile(deref(cf["projectile"]), depth + 1),
                                              "emission": emission(deref(cf.get("emission"))), "on_pop": True})
        if depth < 3:
            # Every CreateProjectileOnExhaustFractionModel (a Mortar shell has its explosion, burn
            # and camo / fortified strip as separate ones).
            # (collideOnSubProjectile: CheckFraction (VERIFIED-DECOMP @0x180ca3500) has each new
            # projectile Projectile.CollideBloon the shot's Target at once while it is valid.)
            out["on_exhaust"] = [{"fraction": ce["f"]["fraction"], "duration_fraction": ce["f"]["durationfraction"],
                                  "between_rounds": bool(ce["f"].get("canCreateInBetweenRounds")),
                                  "collide_sub": bool(ce["f"].get("collideOnSubProjectile")),
                                  # passOnCollidedWith: the shot's collidedWith goes to each (P-EXHAUSTPASS).
                                  "pass_on_collided": bool(ce["f"].get("passOnCollidedWith")),
                                  "projectile": projectile(deref(ce["f"]["projectile"]), depth + 1),
                                  "emission": emission(deref(ce["f"]["emission"]))}
                                 for ce in pb.get("CreateProjectileOnExhaustFractionModel", [])]
            # FrozenRemainsExplosionModel (Skywarden x-x-5's FrozenRemains): the same behaviour
            # (recording sky_025 rt 1996, two blasts as a remains is used up), but its blast only
            # freezes: in every pair the second hits without damage (rt 1997 / 2101 / 2131; INFERRED,
            # FrozenRemainsExplosion.Initialise @0x180cbf3b0 doesn't decompile past its emission).
            for ce in pb.get("FrozenRemainsExplosionModel", []):
                fp = projectile(deref(ce["f"]["projectile"]), depth + 1)
                fp["damage"] = 0.0
                out["on_exhaust"].append({"fraction": ce["f"]["fraction"], "duration_fraction": ce["f"]["durationfraction"],
                                          "between_rounds": bool(ce["f"].get("canCreateInBetweenRounds")),
                                          "projectile": fp, "emission": emission(deref(ce["f"]["emission"]))})
            # CreateDistanceProjectileOnExhaustFractionModel (Skywarden arcs): the projectile gets
            # +piercePerInterval and +radiusPerInterval per distanceInterval flown.
            out["on_exhaust"] += [{"fraction": ce["f"]["fraction"], "duration_fraction": ce["f"]["durationfraction"],
                                   "between_rounds": bool(ce["f"].get("canCreateInBetweenRounds")),
                                   "projectile": projectile(deref(ce["f"]["projectile"]), depth + 1),
                                   "emission": emission(deref(ce["f"]["emission"])),
                                   "per_distance": [ce["f"].get("distanceInterval", 0.0), ce["f"].get("piercePerInterval", 0.0),
                                                    ce["f"].get("radiusPerInterval", 0.0)]}
                                  for ce in pb.get("CreateDistanceProjectileOnExhaustFractionModel", [])]
            # CreateProjectileOnExpireModel (First Strike's strike): spawned where it expires; a
            # target-only one inherits the expiring projectile's target.
            out["on_exhaust"] += [{"projectile": projectile(deref(ce["f"]["projectile"]), depth + 1),
                                   "emission": emission(deref(ce["f"].get("emission"))), "expire": True,
                                   "use_target": bool(ce["f"].get("useTargetPosition"))}
                                  for ce in pb.get("CreateProjectileOnExpireModel", []) if deref(ce["f"].get("projectile"))]
            # DestroyWhenCollidingWithModel (DanDMonke's net trap): after collisionCount contacts
            # it goes, firing subProjectile (as pierce running out).
            for ce in pb.get("DestroyWhenCollidingWithModel", []):
                cf = ce["f"]
                if cf.get("collisionCount"):
                    # (Counts the bloons in its hit list, not hits: recording dand_l04_r20 rt 145.)
                    out["destroy_count"] = int(cf["collisionCount"])
                if deref(cf.get("subProjectile")):
                    out["on_exhaust"] += [{"projectile": projectile(deref(cf["subProjectile"]), depth + 1),
                                           "emission": emission(deref(cf.get("projectileEmission"))),
                                           # only once the contacts are used, not on expiry
                                           "spent_only": True}]
            # ScaleProjectileOverTimeModel (Mermonkey 0-4-x): its bonusProjectile with its emission
            # once as it goes (Expired / Exhausted / CollideMap, VERIFIED-DECOMP @0x180cda410).
            for ce in pb.get("ScaleProjectileOverTimeModel", []):
                if deref(ce["f"].get("bonusProjectileModel")) and deref(ce["f"].get("emission")):
                    out["on_exhaust"] += [{"projectile": projectile(deref(ce["f"]["bonusProjectileModel"]), depth + 1),
                                           "emission": emission(deref(ce["f"]["emission"]))}]
                    # CollideMap (@0x180cd9b50): CreateBonusProjectile(vsBlockerRadius x 3): that far
                    # back along its direction (recording mermonkey_040 rt 510).
                    out["on_contact"].append({"projectile": projectile(deref(ce["f"]["bonusProjectileModel"]), depth + 1),
                                              "emission": emission(deref(ce["f"]["emission"])), "at_shot": True, "map_only": True,
                                              "back": f.get("vsBlockerRadius", 0.0) * 3.0})
            # EmitOnDestroyModel (Glue linger, Desperado): spawned whenever the projectile goes.
            out["on_exhaust"] += [{"projectile": projectile(deref(ce["f"]["projectile"]), depth + 1),
                                   "emission": emission(deref(ce["f"].get("emission")))}
                                  for ce in pb.get("EmitOnDestroyModel", []) if deref(ce["f"].get("projectile"))]
            # HYPOTHESIS P-EXHAUSTPIERCE: CreateProjectileOnExhaustPierceModel with pierceInterval 1
            # (Rocket Storm missiles) spawns its projectile at every hit, like an on-contact one.
            # CreateProjectileOnBlockerCollideModel (Dartling shots): its projectile where the
            # shot meets a map blocker (CollideMap), never on bloons.
            for ce in pb.get("CreateProjectileOnBlockerCollideModel", []):
                cf = ce["f"]
                if deref(cf.get("projectile")):
                    out["on_contact"].append({"projectile": projectile(deref(cf["projectile"]), depth + 1),
                                              "emission": emission(deref(cf.get("emission"))), "at_shot": True, "map_only": True})
            # CreateProjectilesOnTrackOnExhaustFractionModel (Spike Paragon pile): Initialise
            # (@0x180caa3e0) shuffles the path segments within `range` of its target.
            for ce in pb.get("CreateProjectilesOnTrackOnExhaustFractionModel", []):
                out["track_exhaust_range"] = ce["f"].get("range", 0.0)
            # CreateProjectilesOnTrackOnExpireModel (the Navarch's Aftershock: its Fallout):
            # Expired (VERIFIED-DECOMP @0x180caa930) picks `count` targetable path segments within
            # `range` of the shot (syncedRandom.Next(0, n - 1), removed as picked) and emits the
            # projectile at each segment's point, at it; with useRotation they take its rotation.
            for ce in pb.get("CreateProjectilesOnTrackOnExpireModel", []):
                cf = ce["f"]
                if deref(cf.get("projectile")) and depth < 4:
                    out["track_expire"] = {"projectile": projectile(deref(cf["projectile"]), depth + 1),
                                           "emission": emission(deref(cf.get("emission"))),
                                           "count": cf.get("count", 0), "range": cf.get("range", 0.0),
                                           "use_rotation": bool(cf.get("useRotation"))}
            for ce in pb.get("CreateProjectileOnExhaustPierceModel", []):
                cf = ce["f"]
                if deref(cf.get("projectile")):
                    # (Collide @0xca4050: on the bloon only with useBloonPosition, else where the
                    # shot is: recording dartling_030 rt 31.)
                    out["on_contact"].append({"projectile": projectile(deref(cf["projectile"]), depth + 1),
                                              "emission": emission(deref(cf.get("emission"))),
                                              "at_shot": not cf.get("useBloonPosition", False),
                                              "gap": float(cf.get("minimumTimeDifferenceInFrames", 0)), "max_count": min(int(cf.get("count", 0)), 4294967295),
                                              # (Collide: with destroyProjectile, the shot Expires once
                                              # creationCount reaches count; recording churchill_l03_r20
                                              # rt 393, a shell gone with its third explosion.)
                                              "destroy_at_count": bool(cf.get("destroyProjectile")),
                                              # (Its model name: CPOEPMutator's targetCPOEPId.)
                                              "cpoep_name": str(cf.get("_name") or ""),
                                              # Its own assetId: an effect at each creation
                                              # (Super Mines' ExplosionMedium). Display only.
                                              "cpoep_fx": [[prefab_name(cf["assetId"]), 1.0]]
                                              if cf.get("assetId") and prefab_name(cf["assetId"]) else []})
        # CreateTowerModel / CreateTypedTowerModel (Engineer sentries): a sub-tower where it lands.
        subs = []
        for ct in pb.get("CreateTowerModel", []):
            subs.append(sub_tower(deref(ct["f"].get("tower")), None))
        for ct in pb.get("CreateTypedTowerModel", []):
            for kind in ("crushing", "boom", "cold", "energy"):
                subs.append(sub_tower(deref(ct["f"].get(kind + "Tower")), ct["f"].get(kind + "Display")))
        out["create_tower"] = [s for s in subs if s]
        # CreateTowerModel.positionAtTarget (VERIFIED-DISASM CreateTower.Exhausted @0xcaef70, +0x3c):
        # the tower goes on the projectile's Target position, not where the projectile ended.
        out["create_at_target"] = any(ct["f"].get("positionAtTarget") for ct in pb.get("CreateTowerModel", []))
        # CreateTowerModel.useParentTargetPriority (+0x3f): Tower.SetTargetType from the emitter.
        out["create_parent_target"] = any(ct["f"].get("useParentTargetPriority") for ct in pb.get("CreateTowerModel", []))
        # CreateTowerModel.useProjectileRotation: the tower takes the projectile's rotation (an
        # Engineer's sentry); off (Special Poperations' Marine), it keeps its own. Typed sentries
        # always did (recordings engineer_*).
        out["create_proj_rot"] = any(ct["f"].get("useProjectileRotation") for ct in pb.get("CreateTowerModel", [])) or bool(pb.get("CreateTypedTowerModel"))
        # EatBloonModel (Bloon Trap): swallows bloons up to rbeCapacity, then pays out.
        eat = (pb.get("EatBloonModel") or [None])[0]
        out["eat"] = {"capacity": eat["f"]["rbeCapacity"], "cash_mult": eat["f"]["rbeCashMultiplier"]} if eat else None
        out["wall_cap"] = wall_cap
        # WallOfTrees.EmitCash (VERIFIED-DECOMP 58.2 @0x18101d160): at cashCollected >= 10 its
        # `projectile` (the "Full" cash) made by its `emission`, each worth (rbeCashMultiplier - 1) x
        # cashCollected / the count made; then the wall expires (P-WALLCASH).
        if pb.get("WallOfTreesModel"):
            wf = pb["WallOfTreesModel"][0]["f"]
            wp = deref(wf.get("projectile"))
            we = deref(wf.get("emission"))
            if wp and we:
                out["wall_cash"] = {"mult": wf.get("rbeCashMultiplier", 0.0), "projectile": projectile(wp, depth + 1), "emission": emission(we)}
        # EatBloon.PlayEffect (VERIFIED-DECOMP @0x180cba040): effectOnEatModel at the trap on each eat
        # that doesn't fill it (visual).
        if eat:
            em = deref(eat["f"].get("effectOnEatModel"))
            n = prefab_name(em["f"].get("assetId")) if em else None
            out["eat"]["fx"] = [n, em["f"].get("scale", 1.0) or 1.0] if n else None
        # EatBloon.EmitCash (@0x180cb98d0): a full trap is destroyed and its EatBloonModel.projectile
        # (the "Full" trap) made in its place; that one's AgeModel lifespan (recording
        # map_geared_engineer_204_r40: Full 1149 lives 300 frames).
        if eat and deref(eat["f"].get("projectile")):
            fp = projectile(deref(eat["f"]["projectile"]), depth + 1)
            out["eat"]["full_lifespan"] = fp.get("age_lifespan") or fp.get("lifespan")
            # Its CashModel / PickupModel; EmitCash sets min = max = (rbeCashMultiplier - 1) x
            # cashCollected (the eaten bloons' layers x the round's income multiplier).
            out["eat"]["full_cash"] = fp.get("cash")
            # Its own pierce (a new projectile; recording engineer_004 rt 3586: 500).
            out["eat"]["full_pierce"] = fp.get("pierce")
            out["eat"]["full_behaviors"] = sorted({b["type"] for b in items(deref(eat["f"]["projectile"])["f"]["behaviors"]) if b})
        # CollideExtraPierceReductionModel: each hit uses this much more pierce.
        # (By tag when one is given: each hit on a bloon with that tag uses extraAmount more.)
        tagged = [c["f"] for c in pb.get("CollideExtraPierceReductionModel", []) if c["f"].get("bloonTag")]
        # ProjectileModel.usePointCollisionWithBloons: the bloon's position as a point in the
        # projectile's circle (recording sub_500_cd: the submerged Sub's pulse meets a MOAB only once
        # its centre is within 52).
        if f.get("usePointCollisionWithBloons"):
            out["point_collision"] = True
        # DamagePercentOfMaxModel (VERIFIED-DECOMP GetDamageAdditive @0x180cb5b90, OnBloonSpawned
        # @0x180cb5d40): (uint)(maxHealth x percent) more damage on a bloon with the tags; with
        # damageBloonsOffscreenOnly only through OnBloonSpawned, which collides the new bloon at once
        # (the Ascended Shadow's Sabotage: 25% off every MOAB-class bloon the round sends).
        # PierceUpTowersModel / HeatItUpDamageBuffModel (VERIFIED-DECOMP Expired @0x180cd0960 /
        # @0x180cc07e0): as the projectile expires, TowerManager.GetTowersInRange of its radius round
        # the tower (useTowerPosition) or itself, not its own tower: Tower.AddMutatorIncludeSubTowers
        # for lifespanFrames of PierceUpMutator (@0x1811ea410: every projectile pierce + increase) or
        # HeatItUpDamageMutator (@0x1811e40b0: every DamageModel's immuneBloonProperties & ~0x11).
        tb = []
        for d in pb.get("PierceUpTowersModel", []):
            df = d["f"]
            tb.append({"kind": "pierce", "value": df.get("increase", 0.0), "frames": int(df.get("lifespanFrames") or round(df.get("lifespan", 0.0) * 60)),
                       "id": df.get("mutatorId", ""), "tower_pos": bool(df.get("useTowerPosition")), "closest": bool(df.get("useClosest"))})
        for d in pb.get("HeatItUpDamageBuffModel", []):
            df = d["f"]
            tb.append({"kind": "unimmune", "value": 17.0, "frames": int(df.get("lifespanFrames") or round(df.get("lifespan", 0.0) * 60)),
                       "id": df.get("mutatorId", ""), "tower_pos": bool(df.get("useTowerPosition")), "closest": False})
        if tb:
            out["tower_buffs"] = tb
        for d in pb.get("DamagePercentOfMaxModel", []):
            df = d["f"]
            tg = deref(df.get("tags"))
            out["pct_max"] = {"percent": df.get("percent", 0.0), "tags": [x for x in (tg if isinstance(tg, list) else items(df.get("tags"))) if isinstance(x, str)],
                              "offscreen": bool(df.get("damageBloonsOffscreenOnly"))}
        # AddTagToBloon.Collide (VERIFIED-DECOMP @0x180c842c0, collisionPass -1): Bloon.AddMutatorForNumLayers
        # of a mutator adding bloonTag to the bloon's model, for lifespanFrames ((int)(lifespan x 60)),
        # `layers` layers; FilterOutTag (@0x180c3f810) reads BloonModel.HasTag (recording sub_500_cd:
        # a reactor pulse's ReactorDamage keeps the next pulses off the bloon for a while).
        # (The serialized lifespan reads under the `_mutator` name here: the fields sit one off.)
        if pb.get("AddTagToBloonModel"):
            out["add_tags"] = [{"tag": t["f"].get("bloonTag") or "", "id": t["f"].get("mutationId") or "",
                                "frames": int((t["f"].get("lifespan") or t["f"].get("_mutator") or 0.0) * 60), "layers": t["f"].get("layers", 0)}
                               for t in pb["AddTagToBloonModel"]]
        # 58.0 CollideExtraPierceReduction.Collide (VERIFIED-DECOMP @0x180fbbec0): the model gained
        # `bloonTags` (+0x48, ctor/Clone @0x18151b050 / 0x18151ae50 = static EMPTY array for an empty
        # bloonTag); Length != 1 -> reduce only for a bloon with one of the tags, so an UNTAGGED model
        # (Dartling 0-3-x+ / Bomb 0-0-2+ main projectile) is a no-op: cost 1 (recordings dartling_050/
        # 052/250, bomb_032; research/sim/58-leads.md "Family 4"). Tagged ones stay in pierce_tags.
        out["pierce_cost"] = 1.0
        out["pierce_tags"] = [[c["bloonTag"], float(c.get("extraAmount", 0))] for c in tagged]
        # CollideExtraPierceReduction.FilterCollision (@0x180c9ca40): without
        # destroyProjectileIfPierceNotEnough, a bloon with the tag is only met while pierce >=
        # extraAmount + 1 (recording combo5_water rt 957: a 2-pierce trance passes a DDT).
        out["pierce_tags_need"] = [[c["bloonTag"], float(c.get("extraAmount", 0))] for c in tagged if not c.get("destroyProjectileIfPierceNotEnough")]
        out["morph_to"] = next((m["f"].get("bloonId") for m in pb.get("MorphBloonModel", [])), None)
        # ProjectileModel.ignorePierceExhaustion: Projectile.CollideBloon (@0xc8b970) doesn't
        # exhaust it at 0 pierce (a Wall of Fire waits for its RefreshPierce).
        out["keep_spent"] = bool(f.get("ignorePierceExhaustion"))
        # DamageModifierForCashAmountModel (VERIFIED-DISASM IsValid @0xcd2670): with at least
        # cashThreshold cash, damage x damageMultiplier + damageAdditive.
        # With one stackId only one counts: the last whose threshold is met (recording bucc_004:
        # Favored Trades' darts x3 on 10M cash, not x2 x 3). The 4th value numbers the stack.
        stacks = []
        out["cash_damage"] = []
        for cm in pb.get("DamageModifierForCashAmountModel", []):
            sid = cm["f"].get("stackId") or f"#{len(stacks)}"
            if sid not in stacks:
                stacks.append(sid)
            out["cash_damage"].append([cm["f"].get("damageMultiplier", 1.0), cm["f"].get("damageAdditive", 0.0),
                                       cm["f"].get("cashThreshold", 0.0), float(stacks.index(sid))])
        # IgnoreDmgImmunityModel (Ice Paragon...): its damage ignores these bloon properties.
        for m in pb.get("IgnoreDmgImmunityModel", []):
            if m["f"].get("chance", 0.0) >= 1.0:
                out["immune"] &= ~m["f"].get("removeBloonProperties", 0)
        # AccelerateModel: speeds up by `acceleration` per second up to maxSpeed.
        acc = (pb.get("AccelerateModel") or [None])[0]
        # (Accelerate.Process @0x180c80890 also turns TrackTarget's turnRatePerFrame up by
        # turnRateChange x (1/60)^2 a frame, to maxTurnRate / 60.)
        out["accel"] = [acc["f"].get("acceleration", 0.0), acc["f"].get("maxSpeed", 0.0),
                        acc["f"].get("turnRateChange", 0.0), acc["f"].get("maxTurnRate", 0.0)] if acc and not acc["f"].get("decelerate") else None
        return out

    def emission(e):
        out = emission_kind(e)
        # EmissionRotationOffProjectileDirectionModel (Airburst Darts): from a projectile, the
        # shots turn off its direction.
        if e is not None:
            # ArcEmissionModel.useProjectileRotation: from a projectile, its rotation, not the tower's.
            if e["f"].get("useProjectileRotation"):
                out["proj_rot"] = True
            # SingleEmmisionTowardsTarget.GetDirection (VERIFIED-DECOMP @0x180c4d0f0):
            # (Target.Position - the eject point) turned by offset, normalized.
            if e["type"] == "SingleEmmisionTowardsTargetModel":
                out["towards"] = True
                out["offset"] = e["f"].get("offset", 0.0)
            rd = next((x["f"] for x in items(e["f"].get("behaviors")) if x and x["type"] == "EmissionRotationOffProjectileDirectionModel"), None)
            if rd is not None:
                out["dir_off"] = [rd.get("startingOffset", 0.0), rd.get("angleInBetween", 0.0), 1.0 if rd.get("alwaysCentre") else 0.0]
            # EmissionArcRotationOffTowerDirectionModel (Buccaneer Grape Shot): each shot of the arc
            # (built round the tower's rotation) turns by offsetRotation from its own direction.
            ao = next((x["f"] for x in items(e["f"].get("behaviors")) if x and x["type"] == "EmissionArcRotationOffTowerDirectionModel"), None)
            if ao is not None:
                out["arc_off"] = float(ao.get("offsetRotation", 0))
            # AcidPoolEmissionModel.alwaysPoolOnCount: every that-many-th splash always pools.
            ape = next((x["f"] for x in items(e["f"].get("behaviors")) if x and x["type"] == "AcidPoolEmissionModel"), None)
            if ape is not None:
                out["pool_every"] = int(ape.get("alwaysPoolOnCount", 0))
            # EmissionOverTimeModel with EmissionSupplyRandomTargetModels (the Supply Drop crate's
            # Collectables).
            if e["type"] == "EmissionOverTimeModel":
                ef = e["f"]
                out["over_time"] = [float(ef.get("count", 1)), ef.get("timeBetween", 0.0) * 60.0, ef.get("initialFireDelay", 0.0) * 60.0]
                out["supply"] = [[x["f"].get("minRadius", 0.0), x["f"].get("maxRadius", 0.0), x["f"].get("mapBorder", 0.0),
                                  1.0 if x["f"].get("spawnProjectilesOnTarget") else 0.0]
                                 for x in items(ef.get("behaviors")) if x and x["type"] == "EmissionSupplyRandomTargetModel"]
        return out

    def emission_kind(e):
        if e is None:
            return {"kind": "Single", "count": 1}
        f = e["f"]
        # AdoraEmissionModel (Adora 10+): `count` bolts angleBetween apart, centred on the aim
        # (recording adora_l10_r40 rt 31: four at -121.45 / -91.45 / -61.45 / -31.45).
        # AdoraEmission.GetDirection (VERIFIED-DISASM @0x180c36770): bolt k at
        # (k x angleBetween + (0 - (count - 1) x (angleBetween x 0.5))) + the rotation (`adora_between`).
        if e["type"] == "AdoraEmissionModel":
            n = max(0, int(f.get("count", 1)))  # AdoraEmission loops the signed count like ArcEmission: <= 0 = no shots
            return {"kind": "Arc", "count": n, "angle": f.get("angleBetween", 0.0) * (n - 1), "offset": 0.0, "air_rot": False,
                    "adora_between": f.get("angleBetween", 0.0)}
        if e["type"] == "ArcEmissionModel":
            # ArcEmission.Emit @0x180c37400 loops `i < SliceSize` (+0x44, int): negative = no shots.
            return {"kind": "Arc", "count": max(0, f.get("SliceSize", 1)), "angle": f.get("angle", 0.0), "offset": f.get("offset", 0.0),
                    "air_rot": bool(f.get("useAirUnitRotation"))}
        if e["type"] == "LineProjectileEmissionModel":
            # A plain line (LineProjectileEmission.Emit, VERIFIED-DISASM @0x180c42910): 400 long from
            # the emit point towards the target (or along the tower with useTowerRotation), its
            # bloons found by CollisionGrid.GetInLine and collided at once, nearest first.
            # (useTargetAsEndPoint alone, +0x30: the same Emit with the length |Target - start|;
            # Adora's Ball of Light, its hits the frame it fires: recording adora_l20_r80 rt 401.)
            plain = not (f.get("useLengthSpeed")
                         or deref(f.get("projectileInitialHitModel")) or deref(f.get("projectileAtEndModel"))
                         or deref(f.get("emissionAtEndModel")))
            return {"kind": "Line", "count": 1, "line_plain": bool(plain), "line_tower_rot": bool(f.get("useTowerRotation")),
                    "line_ignore_blockers": bool(f.get("ignoreBlockers")),
                    # emitFromTarget: the line starts on the Target, emitFromTargetLength long.
                    "line_from_target": f.get("emitFromTargetLength", 0.0) if f.get("emitFromTarget") else None,
                    # useLengthSpeed (Dartling beams, LineProjectileEmission.Process @0xc45bb0).
                    "line_grow": f.get("lengthPerFrame", 0.0) if f.get("useLengthSpeed") else None,
                    "line_end": projectile(deref(f["projectileAtEndModel"]), 1) if deref(f.get("projectileAtEndModel")) else None,
                    "line_target_end": bool(f.get("useTargetAsEndPoint")),
                    "line_initial": projectile(deref(f["projectileInitialHitModel"]), 1) if deref(f.get("projectileInitialHitModel")) else None,
                    # Emit's effectAtStart / effectAtEnd (moved to the line's ends each Emit) and
                    # effectAtCollision on up to maxCollisionEffects bloons hit (visual).
                    "line_fx": line_fx(f)}
        # STAND-IN P-WERERABBIT: the Wererabbit leaps onto its target; its blast lands there.
        if e["type"] == "InstantDamageEmissionModel":
            return {"kind": "InstantDamage", "count": 1}
        if e["type"] == "WererabbitEmissionModel":
            return {"kind": "AtTarget", "count": 1}
        if e["type"] == "RandomEmissionModel":
            # RandomEmission.Emit @0x180c4a7a0 loops `i < count` (+0x34, int): a mod's negative count (a Retype/Inc
            # below zero, swag's fighter plane: -14) emits nothing, so clamp for the u32 field.
            return {"kind": "Random", "count": max(0, f.get("count", 1)), "angle": f.get("angle", 0.0), "main_rot": bool(f.get("useMainAttackRotation")),
                    "offset_start": f.get("startOffset", 0.0),
                    "eject_random": f.get("ejectPointRandomness", 0.0), "use_speed": bool(f.get("useSpeedMultiplier", False)),
                    "speed_min": f.get("speedMultiplierMin", 0.0), "speed_max": f.get("speedMultiplierMax", 0.0)}
        if e["type"] == "ParallelEmissionModel":
            # ParallelEmission.Emit @0x180c67930 returns when `count <= i` (signed int): negative = no shots.
            return {"kind": "Parallel", "count": max(0, f.get("count", 1)), "spread": f.get("spreadLength", 0.0),
                    "offset_start": f.get("offsetStart", 0.0),
                    # (Emission's per-kind fields: offset = yOffset, random_angle = linear.)
                    "offset": f.get("yOffset", 0.0), "random_angle": 1.0 if f.get("linear") else 0.0}
        if e["type"] == "RandomTargetSpreadModel":
            return {"kind": "Single", "count": 1, "target_spread": f.get("spread", 0.0)}
        # MultiEmissionModel (Super Brittle): the normal shot plus secondaryProjectileModel
        # from the tower (a map-wide pulse on brittle bloons).
        if e["type"] == "MultiEmissionModel" and deref(f.get("secondaryProjectileModel")):
            return {"kind": "Single", "count": 1, "secondary": projectile(deref(f["secondaryProjectileModel"]), 1)}
        # RandomArcEmissionModel: SliceSize shots, each turned by up to randomAngle at random.
        if e["type"] == "RandomArcEmissionModel":
            # RandomArcEmission.Emit (VERIFIED-DECOMP @0x180c49d20) draws two synced doubles,
            # then GetDirection (@0x180c4a000) per shot: (rotation - angle / 2) + offset +
            # i x slice + NextDouble x randomAngle - randomAngle / 2.
            # (The loop `i < SliceSize` is signed, so a negative count only keeps the two draws.)
            return {"kind": "RandomArc", "count": max(0, f.get("SliceSize", 1)), "angle": f.get("angle", 0.0),
                    "offset": f.get("offset", 0.0), "random_angle": f.get("randomAngle", 0.0)}
        # EmissionWithOffsetsModel (Dartling / Sub / Buccaneer barrels...): projectileCount shots
        # from its ThrowMarkerOffsetModels, each shot from the next one (spreadProjectilesAcrossMarkers).
        if e["type"] == "EmissionWithOffsetsModel":
            ms = [m["f"] for m in items(f.get("throwMarkerOffsetModels")) if m]
            # (Emit @0x180c3d170 returns when `projectileCount <= i`, signed: negative = no shots.)
            return {"kind": "Single", "count": max(0, f.get("projectileCount", 1)), "cone": f.get("randomRotationCone", 0.0),
                    "markers": [[m.get("ejectX", 0.0), m.get("ejectY", 0.0), m.get("ejectZ", 0.0)] for m in ms],
                    # rotateProjectileWithTower off (Emit @0x180c3d170): each shot goes along the
                    # normalized flat line from the tower to the Target, not the tower's heading.
                    "with_tower": bool(f.get("rotateProjectileWithTower", False))}
        # EmissionClosestOffsetModel (Brickell's sea mines): one shot from the throw marker
        # closest to the Target (EmissionClosestOffset.Emit @0x180c39750).
        if e["type"] == "EmissionClosestOffsetModel":
            ms = [m["f"] for m in items(f.get("throwMarkerOffsetModels")) if m]
            return {"kind": "Single", "count": 1,
                    "closest": [[m.get("ejectX", 0.0), m.get("ejectY", 0.0), m.get("ejectZ", 0.0), m.get("rotation", 0.0)] for m in ms],
                    "with_tower": bool(f.get("rotateProjectileWithTower", False))}
        # SingleEmissionAtTrackExitModel (DanDMonke's Magic Barrier / Quick Thinking): one shot at
        # each track exit, distanceFromEdge back along the path from its leak point.
        if e["type"] == "SingleEmissionAtTrackExitModel":
            return {"kind": "Single", "count": 1, "track_exit": f.get("distanceFromEdge", 0.0)}
        # SingleEmissionAtTowerModel (DanDMonke's Stomp): made at the tower itself, z 0, not the
        # weapon's eject point (recording dand_l08_r40 rt 2997: StompProjectile 1637 at
        # (-112.82, -30.9), the Macaque's darts from about 13 off).
        if e["type"] == "SingleEmissionAtTowerModel":
            return {"kind": "Single", "count": 1, "at_tower": True}
        # MultiInstantEmissionModel (Vine Crush): one shot per target of the attack's supplier,
        # up to `amount` (MultiInstantEmission.Emit 58.2 @0x180f37bf0, P-MULTIINSTANT).
        if e["type"] == "MultiInstantEmissionModel":
            return {"kind": "MultiInstant", "count": max(0, f.get("amount", 0))}
        return {"kind": "Single", "count": 1}

    def tap_fx(xf):
        """OverclockModel / TakeAimModel displays: initialEffect (Activate's SpawnEffect on the
        picked tower), buffDisplayPath (on it while boosted), selectionObjectPath (the marker
        OverclockInput puts on each tower it may pick)."""
        ie = (deref(xf.get("initialEffect")) or {"f": {}})["f"]
        return {"fx": prefab_name(ie.get("assetId")), "fx_scale": ie.get("scale", 0.0),
                "buff_fx": prefab_name(xf.get("buffDisplayPath")), "marker_fx": prefab_name(xf.get("selectionObjectPath")),
                # OverclockModel.ctor (@0x18128d1a0): BuffIndicatorModel(buffLocsName, buffIconName),
                # maxStackSize 0 (not stackable).
                "buff_icon": xf.get("buffIconName") or None, "buff_name": xf.get("buffLocsName") or ""}

    def tier(tobj):
        f = tobj["f"]
        attacks = []
        abilities = []
        tower_behaviors = {b["type"] for b in items(f["behaviors"]) if b}

        def parse_attack(b):
            af = b["f"]
            camo = True
            rotate = any(x and x["type"] in ("RotateToTargetModel", "RotateToPointerModel", "RotateToTargetAirUnitModel") for x in items(af["behaviors"]))
            # RotateToTargetModel.useMainAttackRotation (the Bloonscrapper's MoabCloseAttack): it acts
            # only while the main attack isn't paused (HYPOTHESIS P-ROTMAIN).
            rot_main = any(x and x["type"] == "RotateToTargetModel" and x["f"].get("useMainAttackRotation") for x in items(af["behaviors"]))
            # RotateToTargetModel with onlyRotateDuringThrow and rotateOnlyOnThrow off: it turns to
            # its target every frame (RotateToTarget.Process), not only during a throw.
            rotate_always = any(x and x["type"] == "RotateToTargetModel" and not x["f"].get("onlyRotateDuringThrow", False)
                                and not x["f"].get("rotateOnlyOnThrow", False) for x in items(af["behaviors"]))
            # RotateToTargetModel.rotateTower = False (Carrier Flagship): it aims but the tower
            # itself keeps its facing.
            turn_body = not any(x and x["type"] == "RotateToTargetModel" and not x["f"].get("rotateTower") for x in items(af["behaviors"]))
            # RotateToTarget.ApplyRotation (VERIFIED-DECOMP @0x180dd7930): it aims from the tower
            # raised in display space by 10, or with useThrowMarkerHeight by its weapons' highest ejectZ.
            marker_z = None
            if any(x and x["type"] == "RotateToTargetModel" and x["f"].get("useThrowMarkerHeight") for x in items(af["behaviors"])):
                marker_z = max([0.0] + [w["f"].get("ejectZ", 0.0) for w in items(af.get("weapons")) if w])
            # RotateToMiddleOfTargetsModel (Robo Monkey / Tech Terror / Anti-Bloon): the body faces
            # the midpoint of all its attacks' targets while each arm aims at its own.
            face_middle = any(x and x["type"] == "RotateToMiddleOfTargetsModel" for x in items(af["behaviors"]))
            # RotateToPointerModel.rate (degrees per second; Dartling 180, Mortar 9999999).
            turn_rate = next((x["f"].get("rate") for x in items(af["behaviors"]) if x and x["type"] == "RotateToPointerModel"), None)
            # Target*Model behaviours, in order: the modes the targeting buttons cycle through.
            # TargetPointerModel = "Pointer" (aims at the cursor), TargetSelectedPointModel = "Point".
            targets = []
            for x in items(af["behaviors"]):
                if not x:
                    continue
                for m in ("First", "Last", "Close", "Strong"):
                    if x["type"].replace("TargetDesperado", "Target").startswith("Target" + m) and m not in targets:
                        targets.append(m)
                for t, m in (("TargetPointerModel", "Pointer"), ("TargetSelectedPointModel", "Point"),
                             ("TargetEliteTargettingModel", "Elite")):
                    if x["type"] == t and m not in targets:
                        targets.append(m)
            # TargetEliteTargettingModel.percentageThroughMap: past it a bloon goes first (0.75 on the
            # selectable Elite mode, 0.5 on Psi's Attack2; recording psi_l10_r40 rt 2405, a Green at
            # 0.54 over a Black).
            elite_perc = next((x["f"].get("percentageThroughMap", 0.75) for x in items(af["behaviors"]) if x and x["type"] == "TargetEliteTargettingModel"), 0.75)
            # FilterParentTowerRangeModel (Etienne's drones): FilterParentTowerRange.FilterBloon
            # (VERIFIED-DECOMP @0x180c3fbe0) takes only bloons in its Process's list (@0x180c3fd30): the
            # parent tower's first Attack's GetVisibleTargets (recording etienne_l03_r20 rt 73).
            parent_range = any(flt and flt["type"] == "FilterParentTowerRangeModel"
                               for x in items(af["behaviors"]) if x and x["type"] == "AttackFilterModel"
                               for flt in items(x["f"].get("filters")))
            # TargetTrackOrDefaultModel without forceTargetTrack (Obyn's Brambles): GetTargets
            # (VERIFIED-DECOMP @0x180e07820) takes its bloon targets when there are any, the track
            # points (GeneratePoints) only otherwise. INFERRED: the bloon targets are First's.
            if not targets and any(x and x["type"] == "TargetTrackOrDefaultModel" and not x["f"].get("forceTargetTrack") for x in items(af["behaviors"])):
                targets = ["First"]
            # Spike Factory track modes (Smart Spikes and up): Normal / Close / Smart / Automatic,
            # with the set-point mode kept in its place among them.
            track_modes = {"TargetTrackModel": "Track", "CloseTargetTrackModel": "CloseTrack",
                           "SmartTargetTrackModel": "SmartTrack", "AutoTargetTrackModel": "AutoTrack",
                           "TargetSelectedPointModel": "Point"}
            tm = [track_modes[x["type"]] for x in items(af["behaviors"]) if x and x["type"] in track_modes]
            if "Track" in tm and len(tm) > 1:
                targets = tm
            require_tags, exclude_tags, skip_effects = [], [], []
            if_target_attack = None
            need_effects, mtp_filter = [], False
            # TargetMoabModel (Bomb Shooter's "Boom" attack): MOAB-class bloons first.
            prio_moab = any(x and x["type"] == "TargetMoabModel" for x in items(af["behaviors"]))
            # Attack.CalcCantTargetMoab (VERIFIED-DECOMP 58.2 @0x1810d5730): not onlyTargetsMoab
            # (CalcOnlyTargetsMoab @0x1810d57f0) and any attack behaviour's CantTargetMoab. AttackFilter
            # (@0x1810d4ef0 / OnlyTargetsMoab @0x1810d5220): any of its filters'. FilterOutTag
            # (@0x180f31160): tag "Moabs"; FilterWithTag (@0x180f323a0 / @0x180f32600): hasMoabTag and
            # inclusive / hasMoabTag and not inclusive; FilterWithTags (@0x180f326b0, VERIFIED-DISASM):
            # a "Moabs" / "Purple" tag (named), a BloonType.IsMoab tag (typed); inclusive ? named :
            # !named && !typed (58.0 / 58.1 @0x180f4bf30: inclusive ? named || typed, so the Trance
            # Totem's inclusive [Bad, Zomg, Bfb] couldn't target a lone MOAB in 58.0, recording
            # mermonkey_004; 58.2 and 57.4 can, recording psi_l20_r80); FilterMoab: flip / not flip (@0x180f308e0). RandomTarget
            # (@0x181108f60): !canTargetMoab. TargetMoab.OnlyTargetsMoab: true (@0x180527790). P-ATTACKCANTMOAB.
            att_cant_moab, att_only_moab = False, False
            for x in items(af["behaviors"]):
                if not x:
                    continue
                if x["type"] == "AttackFilterModel":
                    for flt in items(x["f"]["filters"]):
                        if not flt:
                            continue
                        ft, ff = flt["type"], flt["f"]
                        if ft == "FilterOutTagModel" and ff.get("tag") == "Moabs":
                            att_cant_moab = True
                        if ft == "FilterWithTagModel" and ff.get("hasMoabTag"):
                            if ff.get("inclusive"):
                                att_cant_moab = True
                            else:
                                att_only_moab = True
                        if ft == "FilterWithTagsModel":
                            # (As the projectile's cant_moab above: named / typed, 58.2.)
                            tg = [g for g in (deref(ff.get("tags")) or []) if isinstance(g, str)]
                            named = any(g in ("Moabs", "Purple") for g in tg)
                            typed = any(g in ("Moab", "Bfb", "Zomg", "Ddt", "Bad") for g in tg)
                            att_cant_moab |= named if ff.get("inclusive") else not (named or typed)
                        if ft == "FilterMoabModel":
                            if ff.get("flip"):
                                att_cant_moab = True
                            else:
                                att_only_moab = True
                if x["type"] == "RandomTargetModel" and not x["f"].get("canTargetMoab"):
                    att_cant_moab = True
                if x["type"] == "TargetMoabModel":
                    att_only_moab = True
            att_cant_moab = att_cant_moab and not att_only_moab
            glue_filter, skip_frozen, cant_hit, only_camo, offscreen = 0, False, 0, False, 0
            intel_camo = False
            offtrack_filter = False
            for x in items(af["behaviors"]):
                if x and x["type"] == "AttackFilterModel":
                    for flt in items(x["f"]["filters"]):
                        # FilterOfftrackModel: no off-track target (the Bloonscrapper's held bloons).
                        if flt and flt["type"] == "FilterOfftrackModel":
                            offtrack_filter = True
                        # FilterBloonIfDamageTypeModel: won't target bloons its shots can't hurt.
                        if flt and flt["type"] == "FilterBloonIfDamageTypeModel":
                            cant_hit |= flt["f"].get("ifCantHitBloonProperties", 0)
                        if flt and flt["type"] == "FilterInvisibleModel" and flt["f"].get("isActive", False):
                            camo = False
                        # FilterInvisibleSubIntel (Advanced Intel, VERIFIED-DECOMP): CantTargetCamo is
                        # the model's isActive (@0x180c1f8c0, shared with FilterInvisible), FilterBloon
                        # always passes (@0x1804ee640): camo only where another tower's grid entry sees it.
                        if flt and flt["type"] == "FilterInvisibleSubIntelModel" and flt["f"].get("isActive", True):
                            camo, intel_camo = False, True
                        # INFERRED: inclusive=True filters the tag out (Alluring Melody's attack
                        # "entrances non MOAB-Class Bloons"; its projectile filters Moabs out too).
                        if flt and flt["type"] == "FilterWithTagModel":
                            (exclude_tags if flt["f"].get("inclusive") else require_tags).append(flt["f"]["tag"])
                        if flt and flt["type"] == "FilterOutTagModel":
                            exclude_tags.append(flt["f"]["tag"])
                        # FilterWithTagsModel: as FilterWithTagModel, a list (Druid's Jungle Vine:
                        # inclusive Moabs / Frontier, no MOAB-class targets).
                        if flt and flt["type"] == "FilterWithTagsModel":
                            tags = [t for t in (deref(flt["f"].get("tags")) or []) if isinstance(t, str)]
                            # (Any of them: one "A|B" entry, as above.)
                            if flt["f"].get("inclusive"):
                                exclude_tags.extend(tags)
                            elif tags:
                                require_tags.append("|".join(tags))
                        if flt and flt["type"] == "FilterGlueLevelModel":
                            glue_filter = flt["f"]["glueLevel"]
                        if flt and flt["type"] == "FilterFrozenBloonsModel":
                            skip_frozen = True
                        # FilterOutOffscreen.FilterBloon (@0x180c3f5c0): Map.IsPointOnMap of the bloon
                        # (Druid's Jungle Vine).
                        if flt and flt["type"] == "FilterOutOffscreenModel":
                            # 1: on the map counting the bloon's radius (includeBloonRadius), 2: its
                            # centre on the map (the stricter one wins when both are there).
                            offscreen = max(offscreen, 1 if flt["f"].get("includeBloonRadius") else 2)
                        # FilterOnlyCamoIn.FilterBloon (@0xc20590): bloon.bloonModel.isCamo (Shimmer).
                        if flt and flt["type"] == "FilterOnlyCamoInModel":
                            only_camo = True
                        if flt and flt["type"] == "FilterMoabModel":
                            (exclude_tags if flt["f"].get("flip") else require_tags).append("Moabs")
                        # FilterIfAttackHasTarget.FilterBloon (VERIFIED-DISASM @0x180c1ec30): passes only while
                        # the named attack's hadValidTarget is false (Desperado's pistol beside its rifle).
                        if flt and flt["type"] == "FilterIfAttackHasTargetModel":
                            if_target_attack = flt["f"].get("attackName")
                        if flt and flt["type"] == "FilterMutatedTargetModel" and not flt["f"].get("inverse"):
                            skip_effects.append(flt["f"]["mutationId"])
                        # (inverse: only bloons carrying it; Marked To Pop's execution.)
                        if flt and flt["type"] == "FilterMutatedTargetModel" and flt["f"].get("inverse"):
                            need_effects.append(flt["f"]["mutationId"])
                        # FilterMarkedToPop.FilterBloon (VERIFIED-DISASM @0x180c1fe30): no bloon whose
                        # lineage its attack's shots have targeted this activation.
                        if flt and flt["type"] == "FilterMarkedToPopModel":
                            mtp_filter = True
            track_target = next((x["f"].get("maxOffset", 0.0) for x in items(af["behaviors"])
                                 if x and x["type"] == "TargetTrackModel"), None)
            # TargetTrackModel.onlyTargetPathsWithBloons (+0x38): GetTargets (@0x180e0b7d0) skips
            # points whose path segment holds no bloon.
            track_only_bloons = any(x["f"].get("onlyTargetPathsWithBloons") for x in items(af["behaviors"])
                                    if x and x["type"] == "TargetTrackModel")
            track_closest = False
            track_default = False
            track_fallback = False
            for x in items(af["behaviors"]):
                if x and x["type"] == "TargetTrackOrDefaultModel" and x["f"].get("forceTargetTrack"):
                    track_target = x["f"].get("maxTrackOffset", 0.0)
                    track_closest = bool(x["f"].get("useClosestTrack"))
                    track_default = True
                # Without forceTargetTrack: bloon targets if any, else the track points
                # (GetTargets @0x180e07820: Any() on the bloon enumerator, else GetTrackTargets;
                # GeneratePoints @0x180e07640: the closest visible point, or the visible in-range
                # segments). Recording obyn_l10_r40 rt 400: Brambles on (-71.1, -18.9), no bloon near.
                if x and x["type"] == "TargetTrackOrDefaultModel" and not x["f"].get("forceTargetTrack"):
                    track_target = x["f"].get("maxTrackOffset", 0.0)
                    track_closest = bool(x["f"].get("useClosestTrack"))
                    track_fallback = True
                # CloseTargetTrackModel (Cleansing Foam, Bloon Trap): the track spot nearest the
                # tower; it is the attack's default, so the selectable point mode is left out
                # (STAND-IN: one target mode per attack).
                if x and x["type"] == "CloseTargetTrackModel" and "Track" not in targets:
                    track_target, track_closest = x["f"].get("maxOffset", 0.0), True
                    targets = [m for m in targets if m != "Point"]
            weapons = []
            for w in items(af["weapons"]):
                if not w:
                    continue
                crit, alternate, spread, per_round, burst = None, None, 0.0, None, None
                alternates = []
                # EmissionOverTimeModel (Monkey Ace pineapples): `count` shots `timeBetween` apart.
                # STAND-IN P-OVERTIME: initialFireDelay isn't modelled.
                eot = deref(w["f"].get("emission"))
                if eot and eot["type"] == "EmissionOverTimeModel":
                    burst = {"count": eot["f"].get("count", 1), "frames": eot["f"].get("timeBetween", 0.0) * 60.0, "over_time": True,
                             "delay": eot["f"].get("initialFireDelay", 0.0) * 60.0, "air": b["type"] == "AttackAirUnitModel",
                             # EmissionSupplyRandomTargetModel (Sniper Paragon's Supply Drop), in order.
                             "supply": [[x["f"].get("minRadius", 0.0), x["f"].get("maxRadius", 0.0), x["f"].get("mapBorder", 0.0),
                                         1.0 if x["f"].get("spawnProjectilesOnTarget") else 0.0]
                                        for x in items(eot["f"].get("behaviors")) if x and x["type"] == "EmissionSupplyRandomTargetModel"]}
                for x in items(w["f"].get("behaviors")):
                    if x and x["type"] == "BurstWeaponBehaviorModel":
                        burst = {"count": x["f"]["count"], "frames": x["f"].get("intervalFrames", 0), "always_empty": bool(x["f"].get("alwaysEmptyClip"))}
                    # BurstWeaponIncreasingArcBehaviorModel (Skywarden 4xx): the same burst, each shot's
                    # RandomArcEmission.randomAngle = angleIncreases[arcIndex] (Process @0x180c6cb20).
                    if x and x["type"] == "BurstWeaponIncreasingArcBehaviorModel":
                        burst = {"count": x["f"]["count"], "frames": x["f"].get("intervalFrames", 0), "always_empty": bool(x["f"].get("alwaysEmptyClip")),
                                 "arcs": [float(a) for a in (deref(x["f"].get("angleIncreases")) or [])] if isinstance(deref(x["f"].get("angleIncreases")), list) else [float(a) for a in items(x["f"].get("angleIncreases"))]}
                    if x and x["type"] == "EmissionsPerRoundFilterModel":
                        per_round = x["f"]["count"]
                    if x and x["type"] == "CritMultiplierModel":
                        crit = {"damage": x["f"]["damage"], "lower": x["f"]["lower"], "upper": x["f"]["upper"],
                                # The crit shot's own display (displayModel).
                                "display": (deref(x["f"].get("displayModel")) or {}).get("f", {}).get("display")}
                    if x and x["type"] == "AlternateProjectileModel":
                        # AlternateProjectile.GetEmission (VERIFIED-DECOMP @0x180c69170): its own
                        # emissionModel only when it has one; else the weapon's (the Sun Temple
                        # plane's bombs go at their target: recording super_400 rt 252).
                        alternate = {"interval": x["f"]["interval"], "projectile": projectile(deref(x["f"]["projectile"])),
                                     "emission": emission(deref(x["f"].get("emissionModel")) or deref(w["f"].get("emission"))),
                                     "priority": int(x["f"].get("priority", 0) or 0)}
                        alternates.append(alternate)
                    if x and x["type"] == "RandomAngleOffsetModel":
                        spread = max(abs(x["f"].get("minOffset", 0)), abs(x["f"].get("maxOffset", 0)))
                # LimitProjectileModel (Bloon Trap): at most `limit` live traps that aren't full.
                limit = next((x["f"]["limit"] for x in items(w["f"].get("behaviors")) + items(af["behaviors"])
                              if x and x["type"] == "LimitProjectileModel"), None)
                # LimitProjectile (VERIFIED-DISASM FilterEmission @0xc7c530, IsEmissionLimitedByTime
                # @0xc7ced0): counts the tower's projectiles of model id projectileId; at the limit
                # each try sets limitEmissionUntilTime = now + delayInFrames.
                lp = next((x["f"] for x in items(w["f"].get("behaviors")) + items(af["behaviors"])
                           if x and x["type"] == "LimitProjectileModel"), {})
                limit_id, limit_delay = lp.get("projectileId") or "", lp.get("delayInFrames", 0)
                limit_destroyed = bool(lp.get("limitByDestroyedPriorProjectile"))
                # globalForPlayer (IsCounted @0x180c7cbd0): every projectile of that id the player
                # owns counts, from any tower (Engineer x-x-5's XXXL Trap).
                limit_global = bool(lp.get("globalForPlayer"))
                # JungleVineLimitProjectile (VERIFIED-DECOMP FilterEmission @0x180c7b880, AddLimiter
                # @0x180c7b790): `limit` slots of until-times; a shot needs one at or before roundTime.
                vl = next((x["f"] for x in items(w["f"].get("behaviors")) if x and x["type"] == "JungleVineLimitProjectileModel"), None)
                # GreatWhiteLimitProjectileModel (FilterEmission @0x180c796a0): one bite / grab at a time.
                gw_limit = any(x and x["type"] == "GreatWhiteLimitProjectileModel" for x in items(w["f"].get("behaviors")))
                vine_limit = [vl.get("limit", 0), vl.get("delayInFrames", 0)] if vl else None
                # CheckAirUnitOverTrackModel: fires only with the plane over the track.
                over_track = any(x and x["type"] == "CheckAirUnitOverTrackModel" for x in items(w["f"].get("behaviors")))
                # FireFromAirUnitModel: the shot's eject point is the air unit's (EmitPosition).
                from_air = any(x and x["type"] == "FireFromAirUnitModel" for x in items(w["f"].get("behaviors")))
                # AngleToMapCenterModel (Support Chinook crates): ProjectilesCreated turns each shot
                # toward the map's centre + offset, +- range / 2 at random (VERIFIED-DECOMP @0x180c69c90).
                atmc = next((x["f"] for x in items(w["f"].get("behaviors")) if x and x["type"] == "AngleToMapCenterModel"), None)
                map_center = [atmc.get("range", 0.0), atmc.get("offset", 0.0)] if atmc else None
                # ResetRateOnInitialiseModel (VERIFIED-DECOMP Initialise @0x180c90a80): as this weapon
                # is made, the attack's weapons of that model get lastEmission = int.MinValue.
                rr = next((x["f"] for x in items(w["f"].get("behaviors")) if x and x["type"] == "ResetRateOnInitialiseModel"), None)
                reset_rate = ((deref(rr.get("weaponModel")) or {}).get("f", {}).get("_name") or "").removeprefix("WeaponModel_") if rr else None
                parent_eject = any(x and x["type"] == "UseParentEjectModel" for x in items(w["f"].get("behaviors")))
                # Broadside guns (Buccaneer): Emission*RotationOff{Tower,Display}*Model fire at the
                # tower's facing + offsetRotation; FireWhenAlternateWeaponIsReadyModel fires only
                # with the main gun; FilterTargetAngleFilterModel needs a bloon in its arc.
                em = deref(w["f"]["emission"])
                aim_offset = next((x["f"].get("offsetRotation", 0) for x in items((em or {}).get("f", {}).get("behaviors"))
                                   if x and x["type"] in OFFSET_ROTATION_TYPES), None)
                # EmissionRotationOffBloonDirectionModel (Prince of Darkness): the shot heads for the
                # bloon from the eject point (OnEmit), or from the tower with dontSetAfterEmit.
                bloon_dir = next(("air" if x["f"].get("useAirUnitPosition") else "tower" if x["f"].get("dontSetAfterEmit") else "eject" for x in items((em or {}).get("f", {}).get("behaviors"))
                                  if x and x["type"] == "EmissionRotationOffBloonDirectionModel"), None)
                with_main = next((x["f"].get("weaponId") for x in items(w["f"].get("behaviors"))
                                  if x and x["type"] == "FireWhenAlternateWeaponIsReadyModel"), None)
                alt_id = next((x["f"].get("weaponId") for x in items(w["f"].get("behaviors"))
                               if x and x["type"] == "FireAlternateWeaponModel"), None)
                # (shareFilterTargets: the result kept minTimeBetweenFilterTargetsFrames; -1 if not shared.)
                fov = next(([x["f"]["fieldOfView"], x["f"].get("baseTowerRotationOffset", 0.0),
                             float(x["f"].get("minTimeBetweenFilterTargetsFrames", 0)) if x["f"].get("shareFilterTargets") else -1.0] for x in items(w["f"].get("behaviors"))
                            if x and x["type"] == "FilterTargetAngleFilterModel"), None)
                max_subs = next(({"ids": [s for s in (deref(x["f"].get("baseSubTowerIds")) or []) if isinstance(s, str)]
                                          or [x["f"].get("baseSubTowerId", "")],
                                  "max": int(x["f"].get("maxNumberOfSubTowers", 0))}
                                 for x in items(w["f"].get("behaviors")) if x and x["type"] == "SubTowerFilterModel"), None)
                weapons.append({"name": (w["f"].get("_name") or "").removeprefix("WeaponModel_"), "rate": w["f"]["rate"],
                                # WeaponRateMinModel: buffs can't take the interval below this.
                                "rate_min": next((x["f"].get("min", 0.0) for x in items(w["f"].get("behaviors"))
                                                  if x and x["type"] == "WeaponRateMinModel"), 0.0),
                                # PauseOtherAttacksModel: its shots pause the tower's other attacks.
                                "pause_others": next((x["f"].get("durationFrames") for x in items(w["f"].get("behaviors"))
                                                      if x and x["type"] == "PauseOtherAttacksModel"), None),
                                # BloonDistanceRateBonusModel (Desperado): faster against farther
                                # targets (rateBonusPerRange, rangeMax).
                                "dist_rate": next(([x["f"].get("rateBonusPerRange", 0.0), x["f"].get("rangeMax", 0)]
                                                   for x in items(w["f"].get("behaviors")) if x and x["type"] == "BloonDistanceRateBonusModel"), None),
                                # VagrantWeaponBehaviorModel (Desperado): faster with fewer towers and
                                # more bloons in range.
                                "vagrant": next(([x["f"].get("noTowersRateBonus", 0.0), x["f"].get("towerRangeBonusReduction", 0.0),
                                                  x["f"].get("bloonInRangeAttackSpeedBuff", 0.0), x["f"].get("maxBloonAttackSpeedBuff", 0.0)]
                                                 for x in items(w["f"].get("behaviors")) if x and x["type"] == "VagrantWeaponBehaviorModel"), None),
                                # Its BuffIndicatorModel (VagrantWeaponBehaviorModel.GetBuffIndicatorModel:
                                # none when the names are empty): (iconName, buffName).
                                "vagrant_icon": next(([x["f"].get("buffLocsName"), x["f"].get("buffLocsFullName") or x["f"].get("buffLocsName")]
                                                      for x in items(w["f"].get("behaviors")) if x and x["type"] == "VagrantWeaponBehaviorModel"
                                                      and x["f"].get("buffLocsName")), None),
                                "crit_roll": next(([x["f"].get("damageAdditive", 0.0), x["f"].get("damageMultiplier", 1.0), x["f"].get("chance", 0.0), x["f"].get("bonusPerDistance", 0.0)] for x in items(w["f"].get("behaviors")) if x and x["type"] in ("CritRollModel", "CritRollWithDistanceModel")), None),
                                # CritRoll's display (Projectile.ChosenCritDisplay: CritText) for a crit
                                # roll (visual).
                                "crit_roll_text": any(x and x["type"] in ("CritRollModel", "CritRollWithDistanceModel") and x["f"].get("display")
                                                      for x in items(w["f"].get("behaviors"))),
                                "standoff": next(([x["f"].get("maxRateIncrease", 0.0), x["f"].get("rateDecreasePerBloon", 0.0)] for x in items(w["f"].get("behaviors")) if x and x["type"] == "StandoffModel"), None),
                                # TheBlazingSunModel: [maxStacks, stacksToBurn, attackSpeedPerStack, debuffExpiresAfterFrames].
                                "blazing_sun": next(([x["f"].get("maxStacks", 0), x["f"].get("stacksToBurn", 0), x["f"].get("attackSpeedPerStack", 0.0), x["f"].get("debuffExpiresAfterFrames", 0)] for x in items(w["f"].get("behaviors")) if x and x["type"] == "TheBlazingSunModel"), None),
                                # TheBlazingSun.ProjectilesCreated (VERIFIED-DECOMP @0x180c961a0): with
                                # stacksToBurn stacks, each shot's valid Target bloon gets
                                # burnBehaviorModel (an AddBehaviorToBloon: its effects), and
                                # burnBehaviorArea is emitted through `emission` at Target.Position.
                                "blazing_burn": next(([dict(e, abtb=True) for e in projectile({"i": -1, "f": {"behaviors": [deref(x["f"].get("burnBehaviorModel"))], "pierce": 0.0, "maxPierce": 0.0, "radius": 0.0, "id": "", "ignoreBlockers": True}}, 1).get("effects", [])]
                                                      for x in items(w["f"].get("behaviors")) if x and x["type"] == "TheBlazingSunModel" and deref(x["f"].get("burnBehaviorModel"))), []),
                                "blazing_area": next((projectile(deref(x["f"].get("burnBehaviorArea")), 1)
                                                      for x in items(w["f"].get("behaviors")) if x and x["type"] == "TheBlazingSunModel" and deref(x["f"].get("burnBehaviorArea"))), None),
                                "blazing_emission": next((emission(deref(x["f"].get("emission")))
                                                          for x in items(w["f"].get("behaviors")) if x and x["type"] == "TheBlazingSunModel" and deref(x["f"].get("emission"))), None),
                                "cycle_random": any(x and x["type"] == "CycleAnimationModel" and x["f"].get("randomize") for x in items(w["f"].get("behaviors"))),
                                # CycleAnimationModel (minAnimationState, maxAnimationState, loopMode,
                                # randomize): the state each throw starts (GetAnimation @0x180c72140).
                                "cycle_anim": next(({"min": x["f"].get("minAnimationState", 0), "max": x["f"].get("maxAnimationState", 0),
                                                     "mode": x["f"].get("loopMode") or "", "random": bool(x["f"].get("randomize"))}
                                                    for x in items(w["f"].get("behaviors")) if x and x["type"] == "CycleAnimationModel"), None),
                                # LeakDangerAttackSpeedModel: up to maxRateIncreasePercent faster as bloons near the exit.
                                "leak_danger": next((x["f"].get("maxRateIncreasePercent", 0.0) for x in items(w["f"].get("behaviors"))
                                                     if x and x["type"] == "LeakDangerAttackSpeedModel"), 0.0), "animation_offset": w["f"].get("animationOffset", 0.0),
                                # WeaponModel.animation: the display state a throw sets (Weapon.Process
                                # @0x180c50670 -> SetAnimation); AlternateAnimationModel (states,
                                # originState): emissionCount % states + originState + 1 per emission.
                                "anim_state": w["f"].get("animation", 0),
                                "alt_anim": next(([x["f"].get("states", 0), x["f"].get("originState", 0)] for x in items(w["f"].get("behaviors"))
                                                  if x and x["type"] == "AlternateAnimationModel"), None),
                                         # RateBasedAnimationOffsetModel (Dartling 0-0-4 guns): (baseRate, offset).
                                         "rate_anim_offset": next(([x["f"].get("baseRate", 1.0), x["f"].get("offset", 0.0)] for x in items(w["f"].get("behaviors")) if x and x["type"] == "RateBasedAnimationOffsetModel"), None),
                                # fireBetweenRounds (weapon clock is Simulation.time, not roundTime),
                                # startInCooldown / customStartCooldown (Weapon.ApplyStartingCooldown).
                                "between_rounds": bool(w["f"].get("fireBetweenRounds")),
                                # FlipFollowPathModel (Boomerang hands): flipTowerDisplayX / Y, the eject
                                # axes mirrored when thrown with the left hand.
                                "flip_eject": next(([bool(x["f"].get("flipTowerDisplayX")), bool(x["f"].get("flipTowerDisplayY"))]
                                                    for x in items(w["f"].get("behaviors")) if x and x["type"] == "FlipFollowPathModel"), None),
                                # FlipFollowPath.Flip (VERIFIED-DECOMP @0x180c81de0): effectOnFlip at the tower
                                # when the player switches hands (visual).
                                "flip_fx": next(([prefab_name(deref(x["f"]["effectOnFlip"])["f"].get("assetId")), deref(x["f"]["effectOnFlip"])["f"].get("scale", 1.0) or 1.0]
                                                 for x in items(w["f"].get("behaviors")) if x and x["type"] == "FlipFollowPathModel" and deref(x["f"].get("effectOnFlip"))
                                                 and prefab_name(deref(x["f"]["effectOnFlip"])["f"].get("assetId"))), None),
                                "start_cooldown": bool(w["f"].get("startInCooldown")),
                                # WeaponModel.storeTargetOnAnimationStart (Weapon.Process @0x180c50670:
                                # storedTargetPosition = the Target's position as the throw starts; Weapon.Emit
                                # @0x180c4ea20 aims at it when the Target is no longer valid).
                                "store_target": bool(w["f"].get("storeTargetOnAnimationStart")),
                                # SpinModel.rotationPerSecond (Blade Maelstrom, The Tack Zone): Spin turns
                                # each shot by its running angle.
                                "spin": next((x["f"].get("rotationPerSecond", 0.0) for x in items(w["f"].get("behaviors"))
                                              if x and x["type"] == "SpinModel"), 0.0),
                                "custom_start": w["f"].get("customStartCooldown", 0.0),
                                "max_subs": max_subs,
                                # SwapProjectile.GetEmitPositionForProjectile (VERIFIED-DECOMP @0x180c93e10): the
                                # emit point is ejectFor A (B once swapped; isProjectileBActive starts false),
                                # turned with the air unit, AddDisplaySpaceHeight (recording rosalia_l03_r20 rt
                                # 15: the laser starts at (-124.31, -35.89) off her (-112.82, -30.9) at -77.13).
                                "eject": next(([x["f"].get("ejectXForA", 0.0), x["f"].get("ejectYForA", 0.0), x["f"].get("ejectZForA", 0.0)]
                                               for x in items(w["f"].get("behaviors")) if x and x["type"] == "SwapProjectileModel"),
                                              [w["f"].get("ejectX", 0.0), w["f"].get("ejectY", 0.0), w["f"].get("ejectZ", 0.0)]),
                                # HYPOTHESIS P-ABSMARKER (Mortar 0-4-x+): weapon-level ThrowMarkerOffsetModels
                                # with CycleAnimationModel and EjectEffectWithOffsetsModel: each throw starts
                                # at the next marker, turned and raised, from (0, 0).
                                "abs_markers": ([[m["f"].get("ejectX", 0.0), m["f"].get("ejectY", 0.0), m["f"].get("ejectZ", 0.0)]
                                                 for m in items(w["f"].get("behaviors")) if m and m["type"] == "ThrowMarkerOffsetModel"]
                                                if {"ThrowMarkerOffsetModel", "CycleAnimationModel", "EjectEffectWithOffsetsModel"} <= {m["type"] for m in items(w["f"].get("behaviors")) if m}
                                                else []),
                                # EjectEffectModel / AlternatingEjectEffectModel: the muzzle effect at
                                # the eject point on each throw (visual only).
                                # TheBlazingSun.ProjectilesCreated (VERIFIED-DECOMP @0x180c961a0): each shot's
                                # muzzle effect, ejectEffectModel under stacksToBurn stacks, else
                                # ejectEffectOverheatModel (visual).
                                "blazing_fx": next(([blazing_one(x["f"].get("ejectEffectModel")), blazing_one(x["f"].get("ejectEffectOverheatModel"))]
                                                    for x in items(w["f"].get("behaviors")) if x and x["type"] == "TheBlazingSunModel"), None),
                                "eject_fx": fx_list(items(w["f"].get("behaviors")), "EjectEffectModel", "AlternatingEjectEffectModel", "EjectEffectWithOffsetsModel"),
                                # LineEffectModel (Ray of Doom): the beam display (lineDisplayPath, a
                                # projectile-style display GUID) tiled every lineDisplayLength from the
                                # eject point, to the map's edge when isLineDisplayEndless; effects at
                                # its start and end (visual only).
                                "line_fx": next(({"beam": (deref(x["f"].get("lineDisplayPath")) or {}).get("f", {}).get("assetPath"),
                                                  "len": x["f"].get("lineDisplayLength", 0.0), "endless": bool(x["f"].get("isLineDisplayEndless")),
                                                  "start": prefab_name((deref(x["f"].get("effectAtStart")) or {}).get("f", {}).get("assetId")),
                                                  "end": prefab_name((deref(x["f"].get("effectAtEnd")) or {}).get("f", {}).get("assetId"))}
                                                 for x in items(w["f"].get("behaviors")) if x and x["type"] == "LineEffectModel"), None),
                                "emission": emission(deref(w["f"]["emission"])),
                                "projectile": projectile(deref(w["f"]["projectile"])), "crit": crit,
                                # BonusProjectileAfterIntervalModel (VERIFIED-DECOMP ProjectilesCreated
                                # @0x180c6baf0): every interval-th emission, once cooldownFrames of round
                                # time have passed since the last, an extra projectile (Gwendolin's Heat It Up).
                                "bonus_after": next(({"interval": int(x["f"].get("interval", 0)), "cooldown": int(x["f"].get("cooldownFrames") or round(x["f"].get("cooldown", 0.0) * 60)),
                                                      "tower_pos": bool(x["f"].get("useTowerPosition")),
                                                      "projectile": projectile(deref(x["f"]["projectileModel"])), "emission": emission(deref(x["f"]["emissionModel"]))}
                                                     for x in items(w["f"].get("behaviors")) if x and x["type"] == "BonusProjectileAfterIntervalModel"), None),
                                "alternate": alternate, "alternates": alternates if len(alternates) > 1 else [], "spread": spread, "per_round": per_round, "mana": next((int(x["f"].get("graveyardManaChange", 0)) for x in items(w["f"].get("behaviors")) if x and x["type"] == "MagusPerfectusGraveyardModel"), 0), "burst": burst,
                                # PsiLimitProjectileModel: FilterEmission only once canFireAt <= roundTime.
                                "psi_limit": any(x and x["type"] == "PsiLimitProjectileModel" for x in items(w["f"].get("behaviors"))),
                                # BananaPeelLimitProjectileModel.bananasRequired (FilterEmission @0x180f8fca0: the
                                # tower's collected-banana count >= it; ProjectilesCreated @0x180f8fe50 takes it off).
                                "peel_limit": next((int(x["f"].get("bananasRequired", 0)) for x in items(w["f"].get("behaviors")) if x and x["type"] == "BananaPeelLimitProjectileModel"), None),
                                # HasUpgradeableProjectilesModel.projectiles (VERIFIED-DECOMP 58.2 Upgrade
                                # @0x180fa02c0 / ProjectilesCreated @0x180f9fce0): the light's models by
                                # upgradeCount (the Dark Dungeons statue; Game::upgrade_projectile).
                                "upgrades": next(([projectile(p) for p in items(x["f"].get("projectiles")) if p]
                                                  for x in items(w["f"].get("behaviors")) if x and x["type"] == "HasUpgradeableProjectilesModel"), []),
                                # RandomRateModel: after each throw lastEmission += (int)(offsetRateFrames x
                                # syncedRandom.NextDouble()) (RandomRate.ProjectilesCreated, VERIFIED-DECOMP
                                # @0x180c901a0; Benjamin's Bloon Trojan).
                                "random_rate": next((round(float(x["f"].get("offsetRateFrames") or x["f"].get("offsetRate", 0.0) * 60)) for x in items(w["f"].get("behaviors")) if x and x["type"] == "RandomRateModel"), None),
                                "limit": limit, "limit_id": limit_id, "limit_delay": limit_delay, "limit_destroyed": limit_destroyed, "limit_global": limit_global, "vine_limit": vine_limit, "gw_limit": gw_limit, "over_track": over_track, "from_air": from_air, "swap_eject": any(x and x["type"] == "SwapProjectileModel" for x in items(w["f"].get("behaviors"))),
                                # LimitByHauntSpellModel: CanFire (VERIFIED-DECOMP @0x180c7c330) only while no
                                # bloon is haunted (CorvusManager.IsHauntActive).
                                "haunt_limit": any(x and x["type"] == "LimitByHauntSpellModel" for x in items(w["f"].get("behaviors"))),
                                # SwapProjectileModel's projectile B and its eject (emitBoth: Flight Boost),
                                # ChangeProjectilePerEmitModel / DuplicateProjectilePerEmitModel (Rosalia).
                                "swap_b": next(({"proj": projectile(deref(x["f"]["projectileModelB"])),
                                                 "eject": [x["f"].get("ejectXForB", 0.0), x["f"].get("ejectYForB", 0.0), x["f"].get("ejectZForB", 0.0)]}
                                                for x in items(w["f"].get("behaviors")) if x and x["type"] == "SwapProjectileModel"), None),
                                "change_emit": next(({"every": x["f"].get("forProjectileCount", 1),
                                                      "orig": (deref(x["f"]["originalProjectileModel"]) or {"f": {}})["f"].get("id"),
                                                      "proj": projectile(deref(x["f"]["changedProjectileModel"]))}
                                                     for x in items(w["f"].get("behaviors")) if x and x["type"] == "ChangeProjectilePerEmitModel"), None),
                                "dup_emit": next(({"every": x["f"].get("forProjectileCount", 1), "extra": x["f"].get("additionalProjectiles", 0),
                                                   "angle": x["f"].get("angleOffset", 0.0),
                                                   "orig": (deref(x["f"]["originalProjectileModel"]) or {"f": {}})["f"].get("id")}
                                                  for x in items(w["f"].get("behaviors")) if x and x["type"] == "DuplicateProjectilePerEmitModel"), None),
                                # BloonsInRangeAttackSpeedModel: GetRate (VERIFIED-DISASM @0x180c6b4d0).
                                "bir_speed": next(([x["f"].get("rateIncreasePerStack", 0.0), x["f"].get("bloonsPerStack", 1), x["f"].get("maxStacks", 0)]
                                                   for x in items(w["f"].get("behaviors")) if x and x["type"] == "BloonsInRangeAttackSpeedModel"), None), "map_center": map_center, "reset_rate": reset_rate or None, "parent_eject": parent_eject,
                                "aim_offset": aim_offset, "bloon_dir": bloon_dir,
                                # EmissionRotationOffDisplayModel (Aircraft Carrier, the tower not turning):
                                # the emission is laid out on the tower's rotation, each shot then sent at
                                # the attack display's rotation + offsetRotation.
                                # (With EmissionRotationOffDisplayOnEmitModel too it's laid out on the shot's
                                # own rotation: recording bucc_upgrades_r30 rt 1306, the secondary darts.)
                                "disp_rot": any(x and x["type"] == "EmissionRotationOffDisplayModel" for x in items((em or {}).get("f", {}).get("behaviors")))
                                            and not any(x and x["type"] == "EmissionRotationOffDisplayOnEmitModel" for x in items((em or {}).get("f", {}).get("behaviors"))),
                                # PrinceOfDarknessEmissionModel: this weapon sends the Prince's ghost.
                                "prince": (em or {}).get("type") == "PrinceOfDarknessEmissionModel", "with_main": with_main, "alt_id": alt_id, "fov": fov,
                                # OffsetModel (Druid thorns): each shot made turned by Next(0, 1000) x range / 1000
                                # - range / 2 + angleOffset (Offset.ProjectilesCreated @0x180c7fa10).
                                # LifeBasedAttackSpeedModel (Druid 0-0-2+): ratePerLife, lifeCap, baseRateIncrease.
                                "life_speed": next(([x["f"].get("ratePerLife", 0.0), float(x["f"].get("lifeCap", 0)), x["f"].get("baseRateIncrease", 0.0)]
                                                    for x in items(w["f"].get("behaviors")) if x and x["type"] == "LifeBasedAttackSpeedModel"), None),
                                "offset_model": next(([x["f"].get("range", 0.0), x["f"].get("angleOffset", 0.0)] for x in items(w["f"].get("behaviors"))
                                                      if x and x["type"] == "OffsetModel"), None),
                                "fire_sounds": behavior_sounds(items(w["f"].get("behaviors")),
                                                               "CreateSoundOnProjectileCreatedModel", SOUND_KEYS),
                                "to_bank": (deref(w["f"]["emission"]) or {}).get("type") == "SendToBankModel",
                                # RandomRotationWeaponBehavior.ProjectilesCreated (@0x180c90320): one
                                # synced NextDouble x 360 per shot (a display rotation).
                                "random_rot": any(x and x["type"] == "RandomRotationWeaponBehaviorModel" for x in items(w["f"].get("behaviors")))})
            # LinkProjectileRadiusToTowerRangeModel: only its projectileModel (by reference; a
            # model without one links every weapon, as before).
            link_models = [b["f"] for b in items(f["behaviors"])
                           if b and b["type"] == "LinkProjectileRadiusToTowerRangeModel"]
            links = [l.get("projectileModel") for l in link_models]
            if links:
                refs = {l.get("$ref") for l in links if isinstance(l, dict)}
                for w, wobj in zip(weapons, [w for w in items(af["weapons"]) if w]):
                    pr = wobj["f"]["projectile"]
                    if not refs or (isinstance(pr, dict) and pr.get("$ref") in refs):
                        w["projectile"]["link_radius"] = True
                        # radius = the tower's range + projectileRadiusOffset.
                        lm = next((l for l in link_models if not refs or (l.get("projectileModel") or {}).get("$ref") == pr.get("$ref")), link_models[0])
                        w["projectile"]["link_offset"] = lm.get("projectileRadiusOffset", 0.0)
                    elif isinstance(pr, dict):
                        # OnRangeChanged (VERIFIED-DECOMP @0x180d34730) finds the weapons by their
                        # projectile's id (String.Equals), so another weapon whose projectile has the
                        # linked one's id gets the radius too (Mermonkey 0-0-3: the trident, id
                        # "Projectile" like the Trance ring; recording mermonkey_003 rt 676).
                        pid = ((deref(pr) or {}).get("f") or {}).get("id")
                        lm = next((l for l in link_models if ((deref(l.get("projectileModel")) or {}).get("f") or {}).get("id") == pid), None)
                        if pid and lm is not None:
                            w["projectile"]["range_radius"] = lm.get("projectileRadiusOffset", 0.0)
                # (A MultiEmission's secondary projectile too, when a link model names one with its
                # id: the Bloonscrapper x-x-3's SuctionProjectile, its own link model; recordings
                # scrapper_003_t62 / _t33, suction hits up to range 60 past the bloon's edge, not 30.)
                for w, wobj in zip(weapons, [w for w in items(af["weapons"]) if w]):
                    sec = (w.get("emission") or {}).get("secondary")
                    em = deref(wobj["f"].get("emission")) or {}
                    sid = ((deref((em.get("f") or {}).get("secondaryProjectileModel")) or {}).get("f") or {}).get("id")
                    lm = next((l for l in link_models if ((deref(l.get("projectileModel")) or {}).get("f") or {}).get("id") == sid), None)
                    if isinstance(sec, dict) and sid and lm is not None:
                        sec["range_radius"] = lm.get("projectileRadiusOffset", 0.0)
            prio_camo = any(x and "PrioCamo" in x["type"] for x in items(af["behaviors"]))
            # TargetDesperado*Model: the upgrade panel's camo and bounty (marked) toggles.
            desperado = [x["f"] for x in items(af["behaviors"]) if x and x["type"].startswith("TargetDesperado")]
            random_position = next(([x["f"]["minRadius"], x["f"]["maxRadius"]] for x in items(af["behaviors"])
                                    if x and x["type"] == "RandomPositionBasicModel"), None)
            random_basic = next((x["f"].get("mapBorder", 0.0) for x in items(af["behaviors"])
                                 if x and x["type"] == "RandomPositionBasicModel"), None)
            rpm = next((x["f"] for x in items(af["behaviors"]) if x and x["type"] == "RandomPositionModel"), None)
            random_land = None
            if rpm and random_position is None:
                random_position = [rpm["minDistance"], rpm["maxDistance"]]
                random_land = rpm.get("targetRadius", 0.0) if (rpm.get("areaType") or "").lower() == "land" else None
            # (areaType goes through String.ToLower before the enum parse: UpdateValidPositions
            # @0x180dd3470; Brickell's sea mines say "water".)
            # RandomPosition (VERIFIED-DISASM): rings of candidate offsets, shuffled, sorted into
            # in / out of idealDistanceWithinTrack x placeable with / without blocking towers.
            random_pos = ({"min": rpm["minDistance"], "max": rpm["maxDistance"], "point": rpm["pointDistance"],
                           "radius": rpm.get("targetRadius", 0.0), "ideal": rpm.get("idealDistanceWithinTrack", 0.0),
                           "water": (rpm.get("areaType") or "").lower() == "water"}
                          if rpm and (rpm.get("areaType") or "").lower() in ("land", "water") else None)
            friendly_ignore = ",".join(x["f"].get("ignoreList") or "" for x in items(af["behaviors"])
                                       if x and x["type"] == "TargetFriendlyModel")
            attack_brew = next((br for w in items(af["weapons"]) if w
                                for br in [brew(deref(w["f"]["projectile"]), friendly_ignore)] if br), None)
            # The targeting model's own ignore list: TargetFriendlyModel.ignoreList (acid) or
            # BrewTargettingModel.towerIgnoreList (berserk).
            if attack_brew is not None:
                ti = [t.strip() for t in friendly_ignore.split(",") if t.strip()]
                for x in items(af["behaviors"]):
                    if x and x["type"] == "BrewTargettingModel":
                        lst = deref(x["f"].get("towerIgnoreList"))
                        ti += [v for v in (lst if isinstance(lst, list) else []) if isinstance(v, str)]
                attack_brew = dict(attack_brew, target_ignore=ti)
            pool_fallback = any(x and x["type"] == "TargetTrackOrDefaultAcidPoolModel" for x in items(af["behaviors"]))
            min_range = next((x["f"]["minimumRange"] for x in items(af["behaviors"])
                              if x and x["type"] == "AttackMinimumRangeModel"), 0.0)
            # Target*SharedRangeModel.isSharedRangeEnabled (Advanced Intel): also targets bloons
            # in range of any other tower.
            shared_range = any(x and x["type"].endswith("SharedRangeModel") and x["f"].get("isSharedRangeEnabled")
                               for x in items(af["behaviors"]))
            # TargetSupplierSharedRange.PressTheGridsTogether (VERIFIED-DECOMP @0x180df0320): a pressed
            # segment has line of sight only with shareLineOfSight or the attack's own sight of it.
            shared_los = any(x and x["type"].endswith("SharedRangeModel") and x["f"].get("isSharedRangeEnabled") and x["f"].get("shareLineOfSight")
                             for x in items(af["behaviors"]))
            # (Silas's shared-range attacks also have specificTowerType IceMonkey: NOT exported yet.)
            # RotateToTargetModel.additionalRotation: the tower turns this far past its target
            # (Buccaneer: -90, broadside on).
            extra_rotation = next((x["f"].get("additionalRotation", 0) for x in items(af["behaviors"])
                                   if x and x["type"] == "RotateToTargetModel"), 0)
            # TargetLeftHandModel / TargetRightHandModel (Robo Monkey's arms): the attack targets
            # with that hand's own mode (the Super Monkey panel's two target rows).
            hand = {"TargetLeftHandModel": "left", "TargetRightHandModel": "right"}.get(
                (deref(af.get("targetProvider")) or {}).get("type"))
            # NecromancerEmissionModel (Necromancer, Prince of Darkness): the weapon spends the
            # tower's graveyard (RBE popped in range) on undead bloons walking back up the track.
            necro = None
            for w in items(af["weapons"]):
                em = w and deref(w["f"].get("emission"))
                if em and em["type"] == "NecromancerEmissionModel":
                    ef = em["f"]
                    necro = {k: ef.get(k, 0) for k in ("damageRbePerStack", "damageStackMax", "maxBloonsSpawnedPerWave",
                                                       "minBloonsSpawnedPerWave", "maxPiercePerBloon", "maxRbeSpawnedPerSecond",
                                                       "maxRbeStored", "rateRbePerStack", "rateStackMax", "roundsBeforeDecay",
                                                       "maxPathRandomRange", "maxPathOffset")}
                if em and em["type"] == "PrinceOfDarknessEmissionModel" and deref(em["f"].get("alternateProjectile")):
                    necro = dict(necro or {}, prince=projectile(deref(em["f"]["alternateProjectile"])),
                                 princePierce=em["f"].get("minPiercePerBloon", 0),
                                 # The Prince's own spot on the track and offset (Emit @0xc493b0).
                                 princeRange=em["f"].get("maxPathRandomRange", 0),
                                 princeOffset=em["f"].get("maxPathOffset", 0))
            # TargetGrapplableModel (Buccaneer Paragon's grapples, as a plain attack's target
            # provider): only MOAB-class bloons it has the hooks for (a BAD needs 9999999), never
            # a Boss; recording bucc_paragon_r40, no grapple at the Blacks, Ceramics and its MOAB
            # gone before the Paragon is active. (MultiHookManager's hook sharing and reload, and
            # zomgHooksRequired, aren't modelled: no hook fires in the recordings.)
            grap = next((deref(af.get("targetProvider"))["f"] for _ in [0]
                         if (deref(af.get("targetProvider")) or {}).get("type") == "TargetGrapplableModel"), None)
            if grap is not None:
                require_tags = list(require_tags) + ["Moabs"]
                exclude_tags = list(exclude_tags) + ["Boss"] + (["Bad"] if grap.get("badHooksRequired", 0) > 100 else [])
            # (The Navarch's grapples: their shot is a MOAB Takedown hook (MoabTakedownModel on the
            # weapon's projectile), thrown through GrappleEmission; P-GRAPPLEHOOK.)
            mt_att = next((y["f"] for w in items(af.get("weapons")) if w
                           for y in items((deref(w["f"]["projectile"]) or {"f": {}})["f"].get("behaviors"))
                           if y and y["type"] == "MoabTakedownModel"), None)
            grapple = None
            if grap is not None and mt_att is not None:
                grapple = {"hooks": grap.get("hooks", 1), "zomg": grap.get("zomgHooksRequired", 9999999),
                           "bad": grap.get("badHooksRequired", 9999999), "mult": mt_att.get("multiplier", 1.0),
                           "add": mt_att.get("additive", 0.0), "increase": bool(mt_att.get("increaseMoabBloonWorth", True)),
                           "range": af.get("range", 0.0)}
            return {"rot_main": rot_main, "offtrack_filter": offtrack_filter, "hand": hand, "necro": necro, "brew": attack_brew, "pool_fallback": pool_fallback, "min_range": min_range, "extra_rotation": extra_rotation, "shared_range": shared_range, "shared_los": shared_los, "intel_camo": intel_camo,
                    # (Attack.InitTargetPathSegments @0x180daeef0: with addsToSharedGrid its segments in
                    # range (sharedGridRange when it is non-zero, else its range) go to the
                    # SharedTowerGrid that Advanced Intel's TargetSupplierSharedRange presses.)
                    "adds_shared": bool(af.get("addsToSharedGrid")), "shared_grid_range": af.get("sharedGridRange", 0.0),
                    "turn_body": turn_body, "marker_z": marker_z, "rotate_always": rotate_always, "air_rotate": any(x and x["type"] == "RotateToTargetAirUnitModel" for x in items(af["behaviors"])), "air_target": any(x and x["type"] in ("TargetFirstAirUnitModel", "TargetLastAirUnitModel", "TargetStrongAirUnitModel") for x in items(af["behaviors"])), "face_middle": face_middle,
                    # AttackModel name: Tower.UpdatedModel keeps the Attack of the same name.
                    "model_name": af.get("_name") or "",
                    "grapple": grapple,
                    "range": af["range"], "camo": camo, "rotate": rotate, "turn_rate": turn_rate,
                    "turn_tower": next((bool(x["f"].get("rotateTower")) for x in items(af["behaviors"]) if x and x["type"] == "RotateToPointerModel"), True),
                    "turn_eject_z": next((x["f"].get("weaponEjectZ", 0.0) for x in items(af["behaviors"]) if x and x["type"] == "RotateToPointerModel"), 0.0),
                    # RotateToPointerModel.rotateOnlyOnEmit (Mortar): one turn step as a throw starts.
                    "turn_on_emit": any(x and x["type"] == "RotateToPointerModel" and x["f"].get("rotateOnlyOnEmit") for x in items(af["behaviors"])),
                    # A RotateToTargetModel (rotateTower) beside the RotateToPointerModel (only a mod adds
                    # one: BTD6 mod BOH's Dartling): its throw turns the tower to the pointer Target.
                    # (Only when set: the shipped game data never has the key.)
                    **({"ptr_throw_turn": True} if any(x and x["type"] == "RotateToPointerModel" for x in items(af["behaviors"]))
                       and any(x and x["type"] == "RotateToTargetModel" and x["f"].get("rotateTower") for x in items(af["behaviors"])) else {}),
                    # TranceBloon (Mermonkey totems): the attack's FilterOutTag also keeps its
                    # projectile off those bloons (recording combo4_beast_mermonkey rt 619: a 2-0-4
                    # totem's trance passes a Zomg, pierce unspent, and takes the DDT).
                    "targets": targets, "weapons": [dict(w, projectile=dict(w["projectile"], exclude_tags=list(dict.fromkeys(w["projectile"].get("exclude_tags", []) + exclude_tags))))
                                                    if any(e.get("kind") == "trance" for e in w["projectile"].get("effects", [])) else w for w in weapons],
                    # FighterPilotPattern* target suppliers (carrier planes) with the attack's
                    # FilterTargetAngleModel fieldOfView: the plane's pattern target, in that arc.
                    "fighter": (next((flt["f"].get("fieldOfView", 360.0) for y in items(af["behaviors"]) if y and y["type"] == "AttackFilterModel"
                                      for flt in items(y["f"]["filters"]) if flt and flt["type"] == "FilterTargetAngleModel"), 360.0)
                                if any(y and y["type"].startswith("FighterPilotPattern") for y in items(af["behaviors"])) else None),
                    "prio_camo": prio_camo, "desperado_camo": any(d.get("canPrioritiseCamo") for d in desperado),
                    "desperado_marked": any(d.get("canTargetMarked") for d in desperado), "skip_effects": skip_effects, "need_effects": need_effects, "mtp_filter": mtp_filter, "if_target_attack": if_target_attack, "fixed_range": bool(af.get("fixedRange")), "track_target": track_target, "track_only_bloons": track_only_bloons, "track_closest": track_closest, "track_default": track_default, "track_fallback": track_fallback,
                    "require_tags": require_tags, "exclude_tags": exclude_tags, "cant_moab": att_cant_moab, "only_camo": only_camo,
                    # RandomTargetModel targetProvider (Benjamin's Bloon Trojan): RandomTarget.GetTarget.
                    "random_target": bool(deref(af.get("targetProvider")) and deref(af.get("targetProvider"))["type"] == "RandomTargetModel"),
                    # RotateToTargetAttackOffsetModel: the attack turns itself from its offset spot,
                    # [offsetX, offsetY, additionalRotation, startRotation].
                    "offset_rot": next(([af.get("offsetX", 0.0), af.get("offsetY", 0.0), float(x["f"].get("additionalRotation", 0)), x["f"].get("startRotation", 0.0)]
                                        for x in items(af["behaviors"]) if x and x["type"] == "RotateToTargetAttackOffsetModel"), None),
                    # AttackModel.offsetZ: the attack transform's height (its y sits z / tan60 down
                    # in the sim frame; recorder ATE line, brickell_l10_r40: (-9, 2.49, 18.2) for a
                    # tower at (-9, 9) with offsetY 4).
                    "offset_z": af.get("offsetZ", 0.0),
                    # RotateToTargetAttackOffsetModel.ignoreParentRotationTime: after a throw the
                    # attack's transform ignores the tower's rotation this long (SetRotation
                    # @0x180ddb500), then turns with it again (Process @0x180ddb390).
                    "offset_ignore": next((x["f"].get("ignoreParentRotationTime", 0.0) for x in items(af["behaviors"])
                                           if x and x["type"] == "RotateToTargetAttackOffsetModel"), 0.0),
                    # FilterTargetAngleModel in the attack's filter (not a carrier plane's pattern):
                    # [fieldOfView, baseTowerRotationOffset, ignoreTowerRotation].
                    "target_angle": (None if any(y and y["type"].startswith("FighterPilotPattern") for y in items(af["behaviors"])) else
                                     next(([flt["f"].get("fieldOfView", 360.0), flt["f"].get("baseTowerRotationOffset", 0.0), 1.0 if flt["f"].get("ignoreTowerRotation") else 0.0]
                                           for y in items(af["behaviors"]) if y and y["type"] == "AttackFilterModel"
                                           for flt in items(y["f"]["filters"]) if flt and flt["type"] == "FilterTargetAngleModel"), None)),
                    # FilterBloonsToWithinAngleModel in the attack's filter: [originDegrees,
                    # angleDegrees, useTowerOrigin] (P-WITHINANGLE).
                    "within_angle": next(([flt["f"].get("originDegrees", 0.0), flt["f"].get("angleDegrees", 360.0), 1.0 if flt["f"].get("useTowerOrigin") else 0.0]
                                          for y in items(af["behaviors"]) if y and y["type"] == "AttackFilterModel"
                                          for flt in items(y["f"]["filters"]) if flt and flt["type"] == "FilterBloonsToWithinAngleModel"), None),
                    "glue_filter": glue_filter, "skip_frozen": skip_frozen, "offscreen": offscreen, "cant_hit": cant_hit, "prio_moab": prio_moab, "elite_perc": elite_perc, "parent_range": parent_range, "random_position": random_position, "random_land": random_land, "random_basic": random_basic, "random_pos": random_pos,
                    "while_fx": next(([prefab_name((deref(x["f"].get("effectModel")) or {"f": {}})["f"].get("assetId")) or "", prefab_name((deref(x["f"].get("exitEffectModel")) or {"f": {}})["f"].get("assetId")) or ""] for x in items(af["behaviors"]) if x and x["type"] == "CreateEffectWhileAttackingModel"), None),
                    "fire_without_target": af.get("fireWithoutTarget", False),
                    # TargetSelectedPointOrDefaultModel: its default GetTarget (P-CANCELNOTARGET).
                    "point_default": any(x and x["type"] == "TargetSelectedPointOrDefaultModel" for x in items(af["behaviors"])),
                    # AttackModel.attackThroughWalls: no Map.IsTargetLineClear check.
                    "through_walls": bool(af.get("attackThroughWalls", False)),
                    # CheckTargetsWithoutOffsetsModel: Attack.CheckFromOffset (@0x180dac780) is zero, so
                    # the line of sight is checked from the tower only.
                    "los_no_offset": any(x and x["type"] == "CheckTargetsWithoutOffsetsModel" for x in items(af["behaviors"])),
                    # TargetSelectedPointModel.startWithClosestTrackPoint: the point starts on the
                    # attack's visible in-range path segment (TargetSelectedPoint.Process).
                    "point_start_track": any(x and x["type"] == "TargetSelectedPointModel" and x["f"].get("startWithClosestTrackPoint")
                                             for x in items(af["behaviors"])),
                    # TargetSelectedPointModel.lockToInsideTowerRange: the point can only be set within
                    # the attack's range (TargetSelectedPoint.IsPointInRangeOfAttack @0x180dec7e0: Wall
                    # of Fire with a top-path Wizard, Bloon Trap, Cleansing Foam, Spike Factory, Skywarden).
                    "point_lock": any(x and x["type"] in ("TargetSelectedPointModel", "TargetSelectedPointOrDefaultModel")
                                      and x["f"].get("lockToInsideTowerRange") for x in items(af["behaviors"]))}

        def share_ids(v):
            """AbilityShareCooldownWithAbilityModel.abilityIds (decoded as one comma-separated string)."""
            v = deref(v)
            if isinstance(v, str):
                return [x.strip() for x in v.split(",") if x.strip()]
            if isinstance(v, dict) and "items" in v:
                v = [deref(i) for i in v["items"]]
            return [str(i) for i in (v or []) if isinstance(i, str)]

        def ability(b):
            """AbilityModel: ActivateAttackModel attacks (on for `lifespan` seconds, or one volley
            when isOneShot) and TurboModel (attack rate x multiplier for `lifespan`)."""
            bf = b["f"]
            out = {"name": bf["displayName"], "cooldown": bf.get("cooldown") or 0.0, "model": bf.get("_name", ""),
                   "description": bf.get("description"), "upgrade": bf.get("addedViaUpgrade"),
                   "ready": bool(bf.get("startOffCooldown")), "activate": [], "turbo": None,
                   # activateOnPreLeak (Bomb Blitz), maxActivationsPerRound, resetCooldownOnTierUpgrade.
                   "pre_leak": bool(bf.get("activateOnPreLeak")), "on_leak": bool(bf.get("activateOnLeak")), "on_lives_lost": bool(bf.get("activateOnLivesLost")), "per_round": bf.get("maxActivationsPerRound", 0),
                   "full_start": bool(bf.get("resetCooldownOnTierUpgrade")),
                   # AbilityModel.livesCost (Sacrificial Totem: 10; recording ezili_l10_r40 rt 400).
                   "lives_cost": bf.get("livesCost", 0) or 0,
                   # LeakDamageMultiplierModel (DanD's Magic Barrier, activateOnPreLeak): the leak that
                   # set it off costs x multiplier (LeakDamageMultiplier.CheckMutator @0x180e37900).
                   "leak_mult": next((x["f"].get("multiplier", 0.0) for x in (deref(y) for y in items(bf.get("behaviors"))) if x and x.get("type") == "LeakDamageMultiplierModel"), 0.0),
                   # GroundZeroBombBuffModel (Ground Zero / Tsar Bomba): Activate (58.2 @0x181169890)
                   # adds its mutator to the tower (P-GZPMSWITCH).
                   "gz_buff": any(x and x.get("type") == "GroundZeroBombBuffModel" for x in (deref(y) for y in items(bf.get("behaviors")))),
                   # DetectCamoOnAbilityModel (Monkey Knowledge's GrantCamoDetectForAbility):
                   # lifespanFrames of camo detection on the tower and its sub-towers per activation.
                   # EmergencyUnlockModel (Monkey Knowledge's Dartling ability): [swivelSpeedMultiplier,
                   # durationFrames].
                   "emergency_unlock": next(([x["f"].get("swivelSpeedMultiplier", 1.0), float(x["f"].get("durationFrames") or int(round(x["f"].get("duration", 0.0) * 60)))]
                                   for x in items(bf.get("behaviors")) if x and x["type"] == "EmergencyUnlockModel"), None),
                   "camo_frames": next((int(struct.unpack("<f", struct.pack("<f", struct.unpack("<f", struct.pack("<f", x["f"].get("lifespan", 0.0)))[0] * 60.0))[0]) for x in items(bf.get("behaviors"))
                                        if x and x["type"] == "DetectCamoOnAbilityModel"), 0),
                   # cooldownSpeedScale (+0x88): Ability.Process (@0x180dfafc0) takes 1 / (1 - it)
                   # off the cooldown a frame (a Beast Handler ContributionMutator raises it).
                   "speed_scale": bf.get("cooldownSpeedScale", 0.0),
                   # canActivateBetweenRounds: Ability.IsReady (VERIFIED-DECOMP @0x180df9e80) skips
                   # its AreRoundsActive check (Overclock, Supply Drop...).
                   "between_rounds": bool(bf.get("canActivateBetweenRounds")),
                   # ToggleableAbilityBehaviorModel.startsToggledOn false: it starts toggled off
                   # (Sniper 0-4-x's AmmoSwap beside Supply Drop).
                   "toggled_off": any(x and x["type"] == "ToggleableAbilityBehaviorModel" and not x["f"].get("startsToggledOn")
                                      for x in items(bf.get("behaviors"))),
                   "supports": [], "loan": None,
                   # ActivateSlowZoneOnAbilityModel (Eclipse of Fimbulwinter): Activate (VERIFIED-DECOMP 58.2
                   # @0x181143090) makes a zone that slows the bloons its FilterBloon (@0x1811433c0) takes
                   # (BloonEnter @0x181143260 adds the mutator; BloonExit removes it); Process
                   # (@0x1811439b0) destroys it after lifetime frames.
                   "slow_zones": [dict(zone_of(x["f"]), lifetime=x["f"].get("lifetime", 0.0))
                                  for x in items(bf.get("behaviors")) if x and x["type"] == "ActivateSlowZoneOnAbilityModel"],
                   # FlightBoostAbilityModel (Rosalia): Activate (VERIFIED-DECOMP @0x180e31f60) turns
                   # RosaliaMovement.TogglePursuit on, Deactivate (@0x180e32750) off after lifespanFrames.
                   "flight_boost": next((x["f"].get("lifespanFrames", 0) for x in items(bf.get("behaviors"))
                                         if x and x["type"] == "FlightBoostAbilityModel"), None),
                   # FlightBoostAbilityModel.moveSpeedMultiplier: 58.0 Activate adds an AirUnitMutator that
                   # multiplies Rosalia's movement floats by it (VERIFIED-DECOMP @0x1815cb250).
                   "flight_boost_mult": next((x["f"].get("moveSpeedMultiplier", 1.0) for x in items(bf.get("behaviors"))
                                              if x and x["type"] == "FlightBoostAbilityModel"), 1.0),
                   # activateOnRoundEnd: it goes off by itself as each round ends (Jungle's Bounty).
                   "round_end": bool(bf.get("activateOnRoundEnd")),
                   # AbilityShareCooldownWithAbilityModel.abilityIds: Activate (VERIFIED-DECOMP 58.2
                   # @0x1811233f0) gives the tower's other abilities whose name contains one of them
                   # their own full cooldown (Bloonscrapper 0-4-x / 0-5-x ScrapCash <-> ScrapProjectile).
                   "share_cd": [i for x in items(bf.get("behaviors")) if x and x["type"] == "AbilityShareCooldownWithAbilityModel"
                                for i in share_ids(x["f"].get("abilityIds"))],
                   # BlockAbilityDuringAbilityModel.abilityNames: CanUseAbility (VERIFIED-DECOMP 58.2
                   # @0x18114ab50) refuses while an ability of the tower with one of these display
                   # names IsActive (DanD: Transform / LeapingSmash during Warcry and back).
                   "block_during": [i for x in items(bf.get("behaviors")) if x and x["type"] == "BlockAbilityDuringAbilityModel"
                                    for i in share_ids(x["f"].get("abilityNames"))],
                   "sounds": behavior_sounds(items(bf.get("behaviors")), "CreateSoundOnAbilityModel", SOUND_KEYS),
                   # ToggleEffectWhileAbilityActiveModel: [effect while active, effect otherwise]
                   # (the Druid Paragon's cyclone and its Wrath cyclone). Display only.
                   "toggle_fx": next(([prefab_name((deref(x["f"].get("effectActiveModel")) or {"f": {}})["f"].get("assetId")),
                                       prefab_name((deref(x["f"].get("effectNotActiveModel")) or {"f": {}})["f"].get("assetId"))]
                                      for x in items(bf.get("behaviors")) if x and x["type"] == "ToggleEffectWhileAbilityActiveModel"), None),
                   # CreateEffectOnAbilityModel: the prefab played on the tower as it's used, [name, scale].
                   "fx": [[prefab_name((deref(x["f"].get("effectModel")) or {"f": {}})["f"].get("assetId")),
                           (deref(x["f"].get("effectModel")) or {"f": {}})["f"].get("scale", 0.0)]
                          for x in items(bf.get("behaviors")) if x and x["type"] == "CreateEffectOnAbilityModel"
                          and prefab_name((deref(x["f"].get("effectModel")) or {"f": {}})["f"].get("assetId"))]}
            for x in items(bf.get("behaviors")):
                if not x:
                    continue
                xf = x["f"]
                # MOAB / ZOMG Takedown (Buccaneer x-4-x / x-5-x): a grapple attack whose
                # projectile has a MoabTakedownModel and whose target provider is
                # TargetGrapplableModel; handled as its own behaviour, not as an attack.
                takedown = None
                if x["type"] == "ActivateAttackModel":
                    for a in items(xf.get("attacks")):
                        tg = next((y["f"] for y in items(a["f"].get("behaviors")) if y and y["type"] == "TargetGrapplableModel"), None)
                        mt = next((y["f"] for w in items(a["f"].get("weapons")) if w
                                   for y in items((deref(w["f"]["projectile"]) or {"f": {}})["f"].get("behaviors"))
                                   if y and y["type"] == "MoabTakedownModel"), None)
                        if tg and mt:
                            excl = [t for y in items(a["f"].get("behaviors")) if y and y["type"] == "AttackFilterModel"
                                    for flt in items(y["f"]["filters"]) if flt and flt["type"] == "FilterWithTagsModel" and flt["f"].get("inclusive")
                                    for t in (deref(flt["f"].get("tags")) or []) if isinstance(t, str)]
                            takedown = {"hooks": tg.get("hooks", 1), "zomg": tg.get("zomgHooksRequired", 9999999),
                                        "bad": tg.get("badHooksRequired", 9999999), "mult": mt.get("multiplier", 1.0),
                                        "add": mt.get("additive", 0.0), "exclude": excl,
                                        # increaseMoabBloonWorth: false pays the plain worth (P-TAKEDOWNWORTH).
                                        "increase": bool(mt.get("increaseMoabBloonWorth", True)),
                                        # TargetGrapplable.GetTargets: BloonManager.GetTargets within the
                                        # attack's range (Attack +0x9c).
                                        "range": a["f"].get("range", 0.0),
                                        "turn": next((y["f"].get("additionalRotation", 0) for y in items(a["f"].get("behaviors")) if y and y["type"] == "RotateToTargetModel"), 0),
                                        "eject": next(([w["f"].get("ejectX", 0.0), w["f"].get("ejectY", 0.0), w["f"].get("ejectZ", 0.0)] for w in items(a["f"].get("weapons")) if w), [0.0, 0.0, 0.0]),
                                        # CreateRopeEffectModel on the hook (display only): [chain prefab,
                                        # hook prefab, spriteSpacing, spriteOffset].
                                        "rope": next(([prefab_name(y["f"].get("assetId")), prefab_name(y["f"].get("endAssetId")),
                                                       y["f"].get("spriteSpacing", 12.0), y["f"].get("spriteOffset", 12.0)]
                                                      for w in items(a["f"].get("weapons")) if w
                                                      for y in items((deref(w["f"]["projectile"]) or {"f": {}})["f"].get("behaviors"))
                                                      if y and y["type"] == "CreateRopeEffectModel"), None)}
                    if takedown:
                        # The hook's CreateEffectOnContactModel (HookHit; display only).
                        hit = next((fx for w in items(a["f"].get("weapons")) if w
                                    for fx in fx_list(items((deref(w["f"]["projectile"]) or {"f": {}})["f"].get("behaviors")), "CreateEffectOnContactModel")), None)
                        takedown["hit_fx"] = hit
                        out["takedown"] = takedown
                # FinalStrikeModel (the Navarch's Final Strike, VERIFIED-DECOMP FinalStrike.*): a
                # countdown of countdownFrames, then three missiles launchRateFrames apart (Strong,
                # First, Close), each the projectile thrown from the tower + throwOffset turned by its
                # rotation at a bloon.
                if x["type"] == "FinalStrikeModel":
                    out["final_strike"] = {"countdown": xf.get("countdown", 0.0), "launch_rate": xf.get("launchRate", 0.0),
                                           "offset": [xf.get("throwOffsetX", 0.0), xf.get("throwOffsetY", 0.0), xf.get("throwOffsetZ", 0.0)],
                                           "projectile": projectile(deref(xf["projectileModel"])),
                                           "emission": emission(deref(xf.get("emissionModel")))}
                if x["type"] == "ActivateAttackModel" and not takedown:
                    out["activate"].append({"lifespan": xf.get("lifespan", 0.0), "one_shot": bool(xf.get("isOneShot")),
                                            "process_on_activate": bool(xf.get("processOnActivate")),
                                            # cancelIfNoTargets: ActivateAttack.CanUseAbility (P-CANCELNOTARGET).
                                            "cancel_no_targets": bool(xf.get("cancelIfNoTargets")),
                                            "turn_off_existing": bool(xf.get("turnOffExisting")),
                                            # endOnRoundEnd: ActivateAttack.OnRoundEnd (P-ACTIVATEROUNDEND).
                                            "end_on_round_end": bool(xf.get("endOnRoundEnd")),
                                            "attacks": [parse_attack(a) for a in items(xf.get("attacks")) if a]})
                # MarkedToPopModel (Desperado; MarkedToPop.Activate @0x180e3b6d0 / Process @0x180e3c0b0):
                # the marking attack, then the execution attack, the tower's others paused; see
                # Game::mtp_step. [markingTimeFrames, executionTimeMaxFrames].
                if x["type"] == "MarkedToPopModel" and deref(xf.get("executionAttackModel")) and deref(xf.get("markingAttackModel")):
                    out["activate"].append({"lifespan": 0.0, "one_shot": False, "turn_off_existing": True,
                                            "mtp": [xf.get("markingTimeFrames", 0), xf.get("executionTimeMaxFrames", 0)],
                                            "attacks": [parse_attack(deref(xf["markingAttackModel"])), parse_attack(deref(xf["executionAttackModel"]))]})
                if x["type"] == "TurboModel":
                    out["turbo"] = {"lifespan": xf.get("lifespan", 0.0), "mult": xf.get("multiplier", 0.0),
                                    "extra_damage": xf.get("extraDamage", 0),
                                    # dontBlockActivation: Turbo.IsActive is false (P-TURBOBLOCK).
                                    "dont_block": bool(xf.get("dontBlockActivation")),
                                    # TurboMutator.Mutate (VERIFIED-DECOMP @0x180e7ac90): each weapon's
                                    # projectile takes projectileDisplay while it runs (visual).
                                    "display": (deref(xf.get("projectileDisplay")) or {"f": {}})["f"].get("assetPath") or None}
                if x["type"] == "DamageUpModel":
                    out["turbo"] = {"lifespan": xf.get("lifespanFrames", 0) / 60.0, "mult": 1.0,
                                    "extra_damage": xf.get("additionalDamage", 0),
                                    "display": (deref(xf.get("projectileDisplay")) or {"f": {}})["f"].get("assetPath") or None}
                if x["type"] == "ImfLoanModel":
                    out["loan"] = {"amount": xf.get("amount", 0.0), "rate": xf.get("incomeRecoveryRate", 0.0)}
                # OverclockModel (Engineer): boosts one chosen tower; OverclockPermanentModel
                # (Ultraboost) also leaves a permanent stack on it.
                if x["type"] == "OverclockModel":
                    out.setdefault("overclock", {})
                    out["overclock"].update({"frames": xf.get("lifespanFrames", 0), "rate": xf.get("rateModifier", 1.0),
                                             "village_range": xf.get("villageRangeModifier", 1.0),
                                             "tier_mult": [v for v in (deref(xf.get("tierBasedDurationMultiplier")) or [])
                                                           if isinstance(v, (int, float))]})
                    out["overclock"].update(tap_fx(xf))
                # ChangeDamageTypeModel / MutateProjectileOnAbilityModel (Armor Piercing Shells,
                # Frostbite): for lifespanFrames the tower's projectiles get these immune
                # properties / +damageIncrease and the added DamageModifierForTagModel.
                if x["type"] == "ChangeDamageTypeModel":
                    out.setdefault("boosts", []).append({"frames": xf.get("lifespanFrames", 0), "immune": xf.get("immuneBloonProperties", 0)})
                # MutateDamageOnAbilityModel (MOAB Barrage's +3): DamageMutator.Mutate
                # (VERIFIED-DECOMP @0x181282950) adds damageIncrease to every DamageModel whose name
                # ends with targetDamageId for lifespanFrames: as a boost on the projectiles
                # owning such a DamageModel (by id; one id here, the cannon's Explosion).
                if x["type"] == "MutateDamageOnAbilityModel":
                    target = xf.get("targetDamageId") or ""
                    owners = sorted({pm["f"].get("id") for pm in objs.values() if pm["type"] == "ProjectileModel"
                                     and any(isinstance(b, dict) and b.get("type") == "DamageModel"
                                             and str(b["f"].get("_name", "")).endswith(target)
                                             for b in (deref(y) for y in items(pm["f"].get("behaviors"))))})
                    if len(owners) != 1:
                        # (Unfamiliar game data: warn and leave this boost out; UPDATE_DAY.md.)
                        print(f"WARNING: MutateDamageOnAbility: {len(owners)} projectiles own {target!r} ({owners[:5]}); boost left out", file=sys.stderr)
                    else:
                        out.setdefault("boosts", []).append({"frames": xf.get("lifespanFrames", 0), "damage": xf.get("damageIncrease", 0),
                                                             "proj_id": owners[0]})
                # MutateCreateProjectileOnExhaustPierceOnAbilityModel (Armor Piercing Shells):
                # its CPOEPMutator raises the count of the CreateProjectileOnExhaustPierceModel named
                # targetCPOEPId by countIncrease for lifespanFrames (recording churchill_l05_r40 rt
                # 809: a shell fired in the ability keeps flying after its third explosion).
                if x["type"] == "MutateCreateProjectileOnExhaustPierceOnAbilityModel":
                    out.setdefault("boosts", []).append({"frames": xf.get("lifespanFrames", 0),
                                                         "cpoep": [xf.get("countIncrease", 0), xf.get("targetCPOEPId") or ""]})
                if x["type"] == "MutateProjectileOnAbilityModel":
                    pbm = deref(xf.get("projectileBehaviorModel"))
                    out.setdefault("boosts", []).append({
                        "frames": xf.get("lifespanFrames", 0), "damage": xf.get("damageIncrease", 0),
                        "tag_mods": [tag_mod(pbm)] if pbm and pbm["type"] == "DamageModifierForTagModel" else [],
                        # DetonateEffectModel (Frostbite): effectMutationIds split as effectTagsArray.
                        "detonate": ({"tags": [t for t in str(pbm["f"].get("effectMutationIds") or "").split(",") if t],
                                      "dps": pbm["f"].get("damagePerSecondRemaining", 0.0)}
                                     if pbm and pbm["type"] == "DetonateEffectModel" else None),
                        # ProjectileMutator.Mutate matches projectileModel by name (one-to-one with id).
                        "proj_id": (deref(xf.get("projectileModel")) or {"f": {}})["f"].get("id")})
                # BiohackModel (Benjamin): the affectedCount nearest towers deal +damageIncrease
                # for `lifespan` (the shutdown after it isn't modelled). filterTowers: baseIds
                # FilterTower refuses; shutoff: GetShutOffFrames (@0x1812721d0: the first
                # DelayedShutoffModel's shutoffTimeFrames, else 2) when `behaviors` isn't empty.
                if x["type"] == "BiohackModel":
                    bhv = [b for b in items(xf.get("behaviors")) if b]
                    dso = next((b for b in bhv if b["type"] == "DelayedShutoffModel"), None)
                    out["biohack"] = {"count": xf.get("affectedCount", 0), "damage": xf.get("damageIncrease", 0.0),
                                      "lifespan": xf.get("lifespan", 0.0),
                                      "filter": [s for s in (deref(xf.get("filterTowers")) or []) if isinstance(s, str)],
                                      "shutoff": (int(dso["f"].get("shutoffTime", 0.0) * 60) if dso else 2) if bhv else None}
                # LongArmOfLightModel (Adora): range x multiplier, projectile radius x
                # projectileRadiusMultiplier, these immune properties, +damageIncrease.
                if x["type"] == "LongArmOfLightModel":
                    frames = xf.get("lifespan", 0.0) * 60
                    out["range_up"] = {"frames": frames, "mult": xf.get("multiplier", 0.0), "add": 0.0}
                    out.setdefault("boosts", []).append({"frames": frames, "immune": xf.get("immuneBloonProperties", 0),
                                                         "damage": xf.get("damageIncrease", 0),
                                                         "radius_mult": xf.get("projectileRadiusMultiplier", 1.0),
                                                         "adora_mult": xf.get("multiplier", 0.0),
                                                         # Mutate also scales every ProjectileModel's pierce (+0x3c).
                                                         "pierce_mult": xf.get("multiplier", 0.0)})
                # MoabBarrageModel (Churchill): the `targets` strongest MOAB-class bloons take
                # damage every interval for the ability's duration.
                if x["type"] == "MoabBarrageModel":
                    dm = (deref(xf.get("damageOverTimeModel")) or {"f": {}})["f"]
                    out["barrage"] = {"targets": xf.get("targets", 0), "damage": dm.get("damage", 0),
                                      "interval": dm.get("interval", 1.0), "lifespan": xf.get("durationFrames", 0) / 60.0,
                                      "immune": dm.get("immuneBloonProperties", 0),
                                      "initial_delay": dm.get("initialDelay", 0.0), "random_delay": dm.get("randomDelayMax", 0.0),
                                      "missiles": dm.get("numOfMissiles", 0), "duration_frames": xf.get("durationFrames", 0)}
                # PlaceProjectileAtModel (Mega Mine): the projectile at a picked point after `delay`.
                if x["type"] == "PlaceProjectileAtModel" and deref(xf.get("projectileModel")):
                    out["place_at"] = {"projectile": projectile(deref(xf["projectileModel"])), "delay": xf.get("delay", 0.0)}
                # BrickellFreezeMinesAbilityBuffModel (Blast Chain): Activate (@0x180e19130) adds its
                # BrickellFreezeMinesMutator (Mutate @0x181273f80: BrickellFreezeOtherMinesModel
                # freezeDuration x multiplier, the SeaMineSeeking TravelStrait speed x
                # projectileSpeedMultiplier) for `lifespan` to the tower and every projectile it
                # emitted, and freezes those mines for the mutated duration.
                if x["type"] == "BrickellFreezeMinesAbilityBuffModel":
                    out["freeze_mines"] = [xf.get("multiplier", 0.0), xf.get("projectileSpeedMultiplier", 1.0), xf.get("lifespan", 0.0)]
                # SwordChargeModel (Sauda): its projectile runs along the track. LeapingSwordModel
                # (LeapingSword.StartJumpTo @0x180e39ff0 / Land @0x180e39230): landDelayFrames,
                # timeUntilFinishFrames, the impact and then the DoT projectile at the landing spot.
                # SwordChargeModel: initialDelayFrames / endDelayFrames as LeapingSwordModel's
                # (int)(x * 60f) (every model: 0.5 s, 30), iterations (1..3).
                if x["type"] == "SwordChargeModel" and deref(xf.get("projectileModel")):
                    f60 = lambda v: int(struct.unpack("<f", struct.pack("<f", struct.unpack("<f", struct.pack("<f", v))[0] * 60.0))[0])
                    out["track_charge"] = {"projectile": projectile(deref(xf["projectileModel"])),
                                           "initial": f60(xf.get("initialDelay", 0.0)), "end": f60(xf.get("endDelay", 0.0)),
                                           "iterations": xf.get("iterations", 1)}
                if x["type"] == "LeapingSwordModel" and deref(xf.get("impactProjectileModel")):
                    dot = deref(xf.get("dotProjectileModel"))
                    out["leap"] = {"projectile": projectile(deref(xf["impactProjectileModel"])),
                                   "dot": projectile(dot) if dot else None,
                                   # LeapingSwordModel.ctor (@0x181287670): xFrames = (int)(x * 60f), in f32.
                                   "land": int(struct.unpack("<f", struct.pack("<f", struct.unpack("<f", struct.pack("<f", xf.get("landDelay", 0.0)))[0] * 60.0))[0]),
                                   "finish": int(struct.unpack("<f", struct.pack("<f", struct.unpack("<f", struct.pack("<f", xf.get("timeUntilFinish", 0.0)))[0] * 60.0))[0])}
                # ActivateLightningRodZapModel (Skywarden x-5-x Thunder Charge; Activate @0x180e05320,
                # Process @0x180e059e0, Emit @0x180e053c0): the lightningRod projectile through its
                # lineEmission from rod to rod.
                if x["type"] == "ActivateLightningRodZapModel":
                    zp = deref(xf.get("lightningRod"))
                    out["rod_zap"] = {"rate": xf.get("rate", 0.0), "damage": xf.get("damage", 0.0),
                                      "pierce_per_jump": xf.get("piercePerJump", 0.0), "delay": xf.get("delayPerJump", 0.0),
                                      "duration": xf.get("duration", 0.0), "proj": projectile(zp, 1) if zp else None}
                # SyphonFundingModel (Benjamin): for `lifespan`, see P-SYPHON.
                if x["type"] == "SyphonFundingModel":
                    out["syphon"] = xf.get("lifespan", 0.0)
                # AbilityCancelLeakModel (Quick Thinking): leaks cost nothing for durationFrames.
                if x["type"] == "AbilityCancelLeakModel":
                    out["immunity"] = xf.get("durationFrames", 0) / 60.0
                # ImmunityModel (Legend of the Night): leaks cost no lives for `lifespan` seconds.
                if x["type"] == "ImmunityModel":
                    out["immunity"] = xf.get("lifespan", 0.0)
                    # Immunity.SpawnEffects (VERIFIED-DECOMP @0x180e36a20): effectModel at each
                    # Map.GetTrackEndPoints point while it lasts (visual).
                    out["immunity_fx"] = blazing_one(xf.get("effectModel"))
                # RedeployModel (Heli Pilot): the pad moves to any picked spot.
                if x["type"] == "RedeployModel":
                    # (Redeploy.GetCustomInputData @0x180e522c0: RedeployCIData.helperMsg is the
                    # model's helperMessageLocsKey.)
                    out["darkshift"] = {"radius": 0.0, "restrict": False, "helper": xf.get("helperMessageLocsKey") or ""}
                # BloodSacrificeModel (Adora): BloodSacrifice.Activate (58.2 @0x18114aea0) and
                # BloodSacrificeMutator.Mutate (@0x1815d5030) read these.
                if x["type"] == "BloodSacrificeModel":
                    out["blood_sac"] = {"xp_mult": xf.get("xpMultiplier", 0.0),
                                        "rate": xf.get("rateBonusMultiplier", 0.0),
                                        "range": xf.get("rangeBonusMultiplier", 0.0),
                                        "frames": xf.get("buffDurationFrames", 0),
                                        "per": xf.get("bonusMultiplierPerSacrifice", 0.0),
                                        "amount": xf.get("bonusSacrificeAmount", 0.0),
                                        "max": xf.get("maxBonusCount", 0)}
                # DarkshiftModel (Dark Knight): the tower teleports to a picked spot within radius.
                if x["type"] == "DarkshiftModel":
                    # (StartDarkshift @0x180e22bd0: frameToMove = now + towerSpawnDelay frames;
                    # Process moves it on that frame, EndDarkshift.)
                    out["darkshift"] = {"radius": xf.get("placementZoneAssetRadius", 0.0),
                                        "restrict": bool(xf.get("restrictToTowerRadius")),
                                        "delay": int(round(xf.get("towerSpawnDelay", 0.0) * 60)),
                                        # (Darkshift.GetCustomInputData @0x180e21b30: RepositionTowerCIData.
                                        # helperMsg = helperMessageLocsKey, RepositionTowerInput's message.)
                                        "helper": xf.get("helperMessageLocsKey") or "",
                                        # StartDarkshift / EndDarkshift: disappearEffectModel at the old
                                        # spot, reappearEffectModel at the new one (visual).
                                        "out_fx": blazing_one(xf.get("disappearEffectModel")),
                                        "in_fx": blazing_one(xf.get("reappearEffectModel"))}
                    # EndDarkshift (VERIFIED-DECOMP 58.2 @0x1811594f0): with createProjectileOnFinish
                    # and projectileEmission, the emission makes it at the tower's new spot (DanD's
                    # LeapingSmash Explosion, P-DARKSHIFTFINISH).
                    fin = deref(xf.get("createProjectileOnFinish"))
                    if isinstance(fin, dict) and fin.get("type") == "ProjectileModel" and deref(xf.get("projectileEmission")):
                        out["darkshift"]["finish"] = projectile(fin)
                    # delaySpawnUntilEffectIsFinished: StartDarkshift (VERIFIED-DECOMP 58.2 @0x18115ac60)
                    # hides the tower (HideTower pauses its attacks) and sets forceSpawnDelayEndAt =
                    # frame + maxSpawnDelay x 60; Process (@0x18115a680) shows it once the reappear
                    # effect (lifespan seconds) is gone or that frame comes (P-DARKSHIFTHIDE).
                    if xf.get("delaySpawnUntilEffectIsFinished"):
                        ap = deref(xf.get("reappearEffectModel"))
                        out["darkshift"]["hide"] = [xf.get("maxSpawnDelay", 0.0),
                                                    (ap or {}).get("f", {}).get("lifespan", 0.0) if isinstance(ap, dict) else 0.0]
                # TakeAimModel (Desperado): range x rangeModifier on a picked tower.
                if x["type"] == "TakeAimModel":
                    out["overclock"] = {"frames": xf.get("lifespanFrames", 0), "rate": 1.0, "village_range": 1.0,
                                        "range": xf.get("rangeModifier", 1.0), "tier_mult": [], **tap_fx(xf),
                                        # TakeAim.Activate (VERIFIED-DECOMP @0x180e5cf10): Tower.
                                        # AddMutatorIncludeSubTowers, its child towers too.
                                        "include_subs": True}
                # IncreaseRangeModel (Transforming Tonic): the tower's own range for a while.
                if x["type"] == "IncreaseRangeModel":
                    out["range_up"] = {"frames": xf.get("lifespanFrames", 0), "mult": xf.get("multiplier", 0.0),
                                       "add": xf.get("addative", 0.0)}
                if x["type"] == "OverclockPermanentModel":
                    out.setdefault("overclock", {})
                    out["overclock"]["permanent"] = {"rate": xf.get("rateModifier", 1.0),
                                                     "village_range": xf.get("villageRangeModifier", 1.0),
                                                     "max_stacks": xf.get("maxStacks", 1)}
                    # OverclockPermanentMutator.ctor (@0x18128f440): BehaviorMutator with the model's
                    # child BuffIndicatorModel (GetBuffIndicatorModel @0x18128e560); its query's
                    # availableBuffCount is StackCount (@0x180a4a1c0: stacks).
                    bi = next((c["f"] for c in items(xf.get("childDependants")) if c and c["type"] == "BuffIndicatorModel"), None)
                    if bi:
                        out["overclock"]["permanent"].update({"buff_icon": bi.get("iconName") or None, "buff_name": bi.get("buffName") or "",
                                                              "buff_max": bi.get("maxStackSize", 0) if bi.get("stackable") else 0})
                # DroneSwarmModel (Etienne): `count` more drones for `duration`; UCAVModel: the
                # UCAV for `duration`. Temporary sub-towers like Summon Phoenix.
                if x["type"] == "DroneSwarmModel":
                    ds = (deref(xf.get("droneSupportModel")) or {"f": {}})["f"]
                    dm = deref(ds.get("droneModel"))
                    sp = sub_tower(dm, None)
                    if sp:
                        out.setdefault("create_tower", []).extend([dict(sp, lifespan=xf.get("duration", 0.0), drone=drone_spec(ds, dm))] * int(ds.get("count", 1)))
                # UCAV.Activate (VERIFIED-DECOMP @0x180e7bab0) makes the UCAV in place of the UAV
                # (PathMovement.Copy, the UAV destroyed); Deactivate (@0x180e7c190) the reverse.
                if x["type"] == "UCAVModel":
                    sp = sub_tower(deref(xf.get("ucavTowerModel")), None)
                    if sp:
                        out.setdefault("create_tower", []).append(dict(sp, lifespan=xf.get("duration", 0.0), ucav=True))
                # AbilityCreateTowerModel (Summon Phoenix): a temporary sub-tower.
                if x["type"] == "AbilityCreateTowerModel":
                    sp = sub_tower(deref(xf.get("towerModel")), None)
                    if sp:
                        out.setdefault("create_tower", []).append(sp)
                # SwitchDisplayModel (Lord Phoenix, Transforming Tonic): another model for `lifespan`.
                if x["type"] == "SwitchDisplayModel":
                    out["switch"] = {"display": prefab_name(xf.get("display")), "lifespan": xf.get("lifespan", 0.0)}
                # ExpireTowerAfterAbilityModel (Battle Cat): the tower is destroyed `rounds` round ends
                # (at least 1) or timeFrames frames after its first use (ExpireTowerAfterAbility.Activate
                # / Process / OnRoundEnd, VERIFIED-DECOMP @0x181163ea0 / @0x181164540 / @0x181164440);
                # useRoundTime: frames count only while rounds are active.
                if x["type"] == "ExpireTowerAfterAbilityModel":
                    out["expire_after"] = {"rounds": xf.get("rounds", 0), "frames": xf.get("timeFrames", 0),
                                           "round_time": bool(xf.get("useRoundTime")), "fx": blazing_one(xf.get("effectModel"))}
                # TechBotLinkModel (Tech Bot's Link): linkedTowerMax, ambushTechActive (+0x84),
                # zoneActive / activateInRadius (TechBotLink.Process @0x181198f50); TechBotUnlinkModel
                # (Unlink); AmbushTechModel.radius (Ambush Tech's zone).
                if x["type"] == "TechBotLinkModel":
                    out["tech_link"] = {"max": xf.get("linkedTowerMax", 1), "ambush": bool(xf.get("ambushTechActive")),
                                        "zone": bool(xf.get("zoneActive")), "in_radius": bool(xf.get("activateInRadius"))}
                # HideAbilityModel.hideAbility: HideAbility.ShowInAbilityMenu (@0x181169ae0) false.
                if x["type"] == "HideAbilityModel":
                    out["hidden"] = bool(xf.get("hideAbility"))
                if x["type"] == "TechBotUnlinkModel":
                    out["tech_unlink"] = True
                # Tech Bot Prime's Link mutators (TechLinkCooldownScale / AbilityProjectileDamage /
                # ActivateTowerDamage), TechLinkTriggerUnlinkedAbility, "Go Go Go Send It"
                # (TechLinkActivateRadius) and ActivateTechBot (tech_bot_prime_re.md).
                if x["type"] == "TechLinkCooldownScaleModel":
                    out["tech_cd_scale"] = xf.get("abilityCooldownSpeedScale", 1.0)
                if x["type"] == "TechLinkAbilityProjectileDamageModel":
                    out["tech_ability_damage"] = xf.get("abilityDamageModifier", 1.0)
                if x["type"] == "TechLinkActivateTowerDamageModel":
                    out["tech_tower_damage"] = xf.get("abilityDamageModifier", 1.0)
                if x["type"] == "TechLinkTriggerUnlinkedAbilityModel":
                    out["tech_trigger_unlinked"] = True
                if x["type"] == "TechLinkActivateRadiusModel":
                    out["go_go"] = {"timer": xf.get("cooldownReductionTimer", 0.0), "chance": xf.get("cooldownReductionChance", 0.0),
                                    "amount": xf.get("cooldownReductionAmount", 0.0), "skip": xf.get("towersSkipCooldownPercent", 0.0)}
                if x["type"] == "ActivateTechBotModel":
                    out["activate_tech"] = True
                # Portable Lake Pro 3-0-0's Hovercraft: DoorGunnerModel (pick a tower up) and
                # DeployModel (put it down at a point).
                # (Helper texts: messageLocKey / helperMessage, visual.)
                if x["type"] == "DoorGunnerModel":
                    out["door_gunner"] = True
                    out["pick_helper"] = xf.get("messageLocKey") or ""
                if x["type"] == "DeployModel":
                    out["deploy"] = True
                    out["pick_helper"] = xf.get("helperMessage") or ""
                if x["type"] == "AmbushTechModel":
                    out["ambush_radius"] = xf.get("radius", 0.0)
                # MutateRemoveAllAttacksOnAbilityActivateModel: the tower's own attacks stop meanwhile.
                if x["type"] == "MutateRemoveAllAttacksOnAbilityActivateModel":
                    out["mute"] = xf.get("lifespan", 0.0)
                if x["type"] == "MonkeyFanClubModel":
                    out["fan_club"] = {"lifespan": xf.get("lifespan", 0.0), "max_tier": xf.get("maxTier", 2),
                                       "count": xf.get("towerCount", 10), "range": xf.get("range", 0.0),
                                       "rate": xf.get("reloadModifier", 1.0), "immune": xf.get("immuneBloonProperties", 0),
                                       "pierce": xf.get("bonusPierce", 0.0), "damage": xf.get("bonusDamage", 0),
                                       "projectile_radius": xf.get("projectileRadius", 0.0),
                                       "eject": [xf.get("ejectX", 0.0), xf.get("ejectY", 0.0), xf.get("ejectZ", 0.0)],
                                       "display": prefab_name(xf.get("towerDisplay")),
                                       # Display only: effectModel (each fan as it turns), the
                                       # endDisplayModel's effect (as it turns back), effectId (on each fan).
                                       "start_fx": prefab_name((deref(xf.get("effectModel")) or {"f": {}})["f"].get("assetId")),
                                       "end_fx": prefab_name((deref((deref(xf.get("endDisplayModel")) or {"f": {}})["f"].get("effectModel")) or {"f": {}})["f"].get("assetId")),
                                       "fan_fx": prefab_name(xf.get("effectId")),
                                       "leader_fx": prefab_name(xf.get("effectLeaderId"))}
                # CreateProjectileOnAbilityActivateModel: a projectile fired from the tower on use.
                # (Activate, VERIFIED-DECOMP @0x180e1f640: chance > 0 draws syncedRandom.NextDouble()
                # and fires only when it is >= 1 - chance; 0 fires with no draw. DanDMonke's
                # LightningSpawner has 0.)
                if x["type"] == "CreateProjectileOnAbilityActivateModel" and deref(xf.get("projectile")):
                    out.setdefault("on_activate", []).append({"projectile": projectile(deref(xf["projectile"])),
                                                              "emission": emission(deref(xf.get("emission"))),
                                                              "act_chance": float(xf.get("chance", 0.0) or 0.0),
                                                              "follow_tower": bool(xf.get("followTower"))})
                # FrozenCascadeModel (Silas's Frozen Cascade; FrozenCascade.Activate / Process).
                if x["type"] == "FrozenCascadeModel" and deref(xf.get("projectile")):
                    out["cascade"] = {"bases": [b.strip() for b in str(xf.get("towerId") or "").split(",") if b.strip()],
                                      "max": int(xf.get("maxExplosions", 0)), "time_scale": float(xf.get("timeScale", 1.0)),
                                      "projectile": projectile(deref(xf["projectile"])),
                                      "emission": emission(deref(xf.get("emission")))}
                # WarcryModel (DanD's Warcry; Warcry.Activate / Process / ProcessAttack, VERIFIED-DECOMP
                # 58.2 @0x181256e80 / 0x181258240 / 0x181257c90).
                if x["type"] == "WarcryModel" and deref(xf.get("projectileModel")):
                    out["warcry"] = {"range": float(xf.get("targetRange", 0.0)), "interval": int(xf.get("attackIntervalFrames", 0)),
                                     "max": int(xf.get("maxDurationFrames", 0)), "dist": float(xf.get("projectileTravelDistance", 0.0)),
                                     "projectile": projectile(deref(xf["projectileModel"])),
                                     "emission": emission(deref(xf.get("emissionModel")))}
                # FrozenBurialModel (Silas's Frozen Burial; FrozenBurial.Activate / Process).
                if x["type"] == "FrozenBurialModel" and deref(xf.get("icewallProjectile")):
                    out["burial"] = {"spacing": int(xf.get("icewallSpacing", 0)), "delay": int(xf.get("icewallDelay", 0)),
                                     "per": int(xf.get("timePerIcewall", 0)),
                                     "projectile": projectile(deref(xf["icewallProjectile"])),
                                     "emission": emission(deref(xf.get("emission")))}
                # ActivateAbilitiesOnAbilityModel (Support Drop -> Supply Drop): uses that one too.
                if x["type"] == "ActivateAbilitiesOnAbilityModel" and xf.get("abilityToFind"):
                    out["also"] = xf["abilityToFind"]
                # AbilityReduceCooldownOnLivesLostModel: lives lost take reductionSeconds off the
                # cooldown, at most once per delaySeconds.
                if x["type"] == "AbilityReduceCooldownOnLivesLostModel":
                    out["leak_cdr"] = [xf.get("reductionSeconds", 0.0), xf.get("delaySeconds", 0.0)]
                # MorphTowerModel with mutateAll (Total Transformation): up to maxTowers towers on
                # affectList with no path above maxTier become secondaryTowerModel for lifespan.
                if x["type"] == "MorphTowerModel" and xf.get("mutateAll") and deref(xf.get("secondaryTowerModel")):
                    st = deref(xf["secondaryTowerModel"])
                    out["morph"] = {"max": xf.get("maxTowers", 1), "max_tier": xf.get("maxTier", 5),
                                    "affect": [s.strip() for s in (xf.get("affectList") or "").split(",") if s.strip()],
                                    "ignore": [s.strip() for s in (xf.get("ignoreWithMutators") or "").split(",") if s.strip()],
                                    "max_cost": xf.get("maxCost", 9999999.0),
                                    "lifespan": xf.get("lifespan", 0.0), "tier": tier(st),
                                    "display": prefab_name(st["f"].get("display"))}
                # MorphTowerModel with mutateSelf (DanDMonke's Transform): MorphTower.Activate
                # (VERIFIED-DECOMP @0x180e3e900) pauses the tower; Process (@0x180e412e0) runs
                # FinishActivation once morphDelayFrames have passed: the tower becomes towerModel for
                # lifespan (-1: for good).
                if x["type"] == "MorphTowerModel" and xf.get("mutateSelf") and deref(xf.get("towerModel")):
                    st = deref(xf["towerModel"])
                    out["morph_self"] = {"tier": tier(st), "delay": int(round(xf.get("morphDelay", 0.0) * 60)),
                                         "lifespan": xf.get("lifespan", -1.0), "display": prefab_name(st["f"].get("display")),
                                         # LinkedAbilityCooldowns: [ability, the one whose cooldown it takes] (MorphTowerModel.
                                         # UpdateMutatorAndSaveAbilityData @0x1815e43f0).
                                         "links": [list(p) for p in (deref(xf.get("LinkedAbilityCooldowns")) or []) if isinstance(p, (list, tuple)) and len(p) == 2]}
                if x["type"] == "AbilityDamageAllModel":
                    out.setdefault("damage_all", []).append(
                        {"damage": xf.get("damage", 0), "tags": [s for s in (deref(xf.get("tags")) or []) if isinstance(s, str)],
                         "inclusive": bool(xf.get("inclusive"))})
                if x["type"] == "CashPerTowerInRangeModel":
                    out["bounty"] = {"towers": [s for s in (deref(xf.get("towerIds")) or []) if isinstance(s, str)],
                                     "base": xf.get("baseCash", 0.0), "per_tier": deref(xf.get("extraCashPerTier")) or [],
                                     "max": xf.get("maxCashGeneration", 0.0), "range_add": xf.get("rangeIncrease", 0.0)}
                if x["type"] == "BonusLivesOnAbilityModel":
                    out["lives"] = xf.get("amount", 0.0)
                if x["type"] == "SniperAmmoSwapBehaviorModel" and xf.get("appliesToSelf"):
                    out["ammo"] = {"delay": xf.get("initialDelay", 0.0), "shots": xf.get("amtOfAttacksBeforeExpire", 0),
                                   "pierce": xf.get("pierceIncrease", 0), "damage_mult": xf.get("damageMultiplier", 1.0),
                                   "lifespan_mult": xf.get("lifeSpanMultiplier", 1.0),
                                   "immune": xf.get("newImmuneBloonProperties", 0) if xf.get("overrideDamageType") else None,
                                   # DoAbility (VERIFIED-DECOMP @0x180e56250): mainMonkeyAbilityEffect on
                                   # the tower when the ammo arrives (visual).
                                   "fx": blazing_one(xf.get("mainMonkeyAbilityEffect"))}
                # Timed support zones, in the same shape as the tower's own supports.
                kind = {"ActivateRateSupportZoneModel": "rate", "CallToArmsModel": "cta",
                        "ActivateRangeSupportZoneModel": "range", "ActivatePierceSupportZoneModel": "pierce",
                        "ActivateVisibilitySupportZoneModel": "camo",
                        "ActivateProjectileSpeedSupportZoneModel": "speed",
                        "ActivateDamageBypassSupportZoneModel": "immune",
                        "ActivateRicochetSupportZoneModel": "ricochet",
                        "ActivateTowerDamageSupportZoneModel": "damage",
                        "ActivateDamageModifierSupportZoneModel": "tag_damage",
                        # SpreadMutator.Mutate (VERIFIED-DECOMP @0x1811540d0): emission spreads x
                        # spreadModifier (`Buff::spread`).
                        "ActivateSpreadSupportZoneModel": "spread",
                        # AttackCollisionMutator.Mutate (VERIFIED-DECOMP @0x181149b10): attacks through
                        # walls, projectiles past blockers and map line of sight (`Buff::walls`).
                        "ActivateAttackCollisionSupportZoneModel": "walls"}.get(x["type"])
                if kind:
                    mult, add = 0.0, 0.0
                    if x["type"] == "ActivateRateSupportZoneModel":
                        mult = xf.get("rateModifier", 1.0)
                    if x["type"] == "CallToArmsModel":
                        # CallToArmsMutator.Mutate (VERIFIED-DECOMP @0x181274ad0): every weapon's
                        # rate / multiplier, every projectile's pierce x multiplier.
                        mult = xf.get("multiplier") or 1.0
                    if kind == "range":
                        mult, add = xf.get("multiplier", 0.0), xf.get("additive", 0.0)
                    if kind == "pierce":
                        add = xf.get("pierceIncrease", 0.0)
                    # ProjectileSpeedMutator.Mutate (VERIFIED-DISASM @0x180e25680): every TravelStraitModel
                    # in the tower's model gets set_Speed(speed + speedIncrease) (recording
                    # sky_ricochet_dart rt 137: a 0-0-2 dart at 350 + 200 = 550, 9.17 a frame).
                    if kind == "speed":
                        kind, add = "speed_add", xf.get("speedIncrease", 0.0)
                    # DamageBypass: projectiles may damage these BloonProperties (a mask of the
                    # 16 low property bits that stay immune).
                    if kind == "immune":
                        bits = {"Lead": 1, "Black": 2, "White": 4, "Purple": 8, "Frozen": 16}
                        bypass = sum(v for k2, v in bits.items() if k2 in str(xf.get("properties", "")))
                        add = float(0xFFFF & ~bypass)
                    if kind == "damage":
                        add = xf.get("damageIncrease", 0.0)
                    if kind == "spread":
                        mult = xf.get("spreadModifier", 0.0)
                    # ActivateDamageModifierSupportZoneModel: its DamageModifierForTagModel on every
                    # tower it buffs (Grand Sabotage: +2 vs Moabs; recording ninja_050 rt 142, a
                    # shuriken takes 3 off a MOAB).
                    zone_tag_mod = None
                    zdmm = deref(xf.get("damageModifierModel")) if kind == "tag_damage" else None
                    if zdmm and zdmm["type"] == "DamageModifierForTagModel":
                        zone_tag_mod = tag_mod(zdmm)
                    sets, bases, area_types = [], [], []
                    for flt in items(xf.get("filters")):
                        if flt and flt["type"] == "FilterInSetModel":
                            sets.append(flt["f"]["towerSet"])
                        if flt and flt["type"] == "FilterInBaseTowerIdModel":
                            bases += [s for s in (deref(flt["f"].get("baseIds")) or []) if isinstance(s, str)]
                        # FilterTowerByPlaceableAreaModel (non-exclusive; Naval Tactics: water).
                        if flt and flt["type"] == "FilterTowerByPlaceableAreaModel" and not flt["f"].get("exclusive"):
                            area_types += [v for v in (deref(flt["f"].get("areaTypes")) or []) if isinstance(v, int)]
                    rng = xf.get("range") or 0.0
                    # (ActivateTowerDamage / AttackCollision / Spread SupportZone.GetRange, VERIFIED-DECOMP
                    # @0x181144fd0 / @0x181139b00 / @0x181141ac0: useTowerRange gives the tower's range
                    # and the model's range is unused: Mizaru's 9999999 zones reach only the 45 round it.)
                    glob = bool(xf.get("isGlobal")) or (rng >= 999999 and not xf.get("useTowerRange"))
                    use_tower = xf.get("useTowerRange") or rng <= 0
                    # CallToArms.Activate (VERIFIED-DISASM @0x180e19737): towers within the
                    # village's range when useRadius, else within float.MaxValue (all of them);
                    # never the village itself; mutated at once, not from the next frame.
                    if x["type"] == "CallToArmsModel":
                        glob, use_tower = not xf.get("useRadius"), bool(xf.get("useRadius"))
                    # RicochetMutator.Mutate (VERIFIED-DISASM @0x180e26bf0): every ProjectileModel in the
                    # tower's model with a TravelStraitModel and no InstantModel gets a RetargetOnContactModel
                    # (distance, maxBounces, delay, targetType, expireIfNoTargetFound) added at the end.
                    ric = {"distance": xf.get("distance", 0.0), "max_bounces": int(xf.get("maxBounces", 0) or 0), "delay": xf.get("delay", 0.0),
                           "expire_if_none": bool(xf.get("expireIfNoTargetFound")), "after_travel": True} if kind == "ricochet" else None
                    # Its displayModel: on each tower it buffs while it runs (Thunder's Decree's
                    # ThundersDecreeAbilityOnTowers; visual).
                    zdm = deref(xf.get("displayModel"))
                    zone_fx = prefab_name(zdm["f"].get("display")) if zdm else None
                    out["supports"].append({"kind": kind, "mult": mult, "add": add, "retarget": ric, "display": zone_fx, "tag_mod": zone_tag_mod,
                                            "id": xf.get("mutatorId") or x["type"], "global": glob,
                                            "radius": None if glob or use_tower else rng,
                                            "self": x["type"] != "CallToArmsModel" and (bool(xf.get("canEffectThisTower", False)) if x["type"] in CAN_EFFECT_TYPES else
                                                                     bool(xf.get("canAffectThisTower", False)) if x["type"] in CAN_AFFECT_TYPES else True),
                                            # (oneShotInRange: the zone mutates the towers in range once, inside
                                            # Activate, as Call to Arms does: recording dand_l20_r80, Battlecry's
                                            # x1.2 rate on its own tower in the activation frame with the turbo.)
                                            "instant": x["type"] == "CallToArmsModel" or bool(xf.get("oneShotInRange")),
                                            "stacks": 1, "sets": sets, "bases": bases, "area_types": area_types, "tier_cap": 5,
                                            "lifespan": xf.get("lifespan", 0.0),
                                            "icon": xf.get("buffIconName") if xf.get("showBuffIcon") else None,
                                            "buff_name": xf.get("buffLocsName") or "", "buff_max": xf.get("maxStackSize") or 0})
                    # DamageMutator.Mutate (VERIFIED-DECOMP @0x181150f30): with replaceImmuneBloonProperties
                    # every DamageModel's immuneBloonProperties becomes the zone's (Mizaru: 0, so the
                    # clone's immune mask AND 0, which equals the replacement only for 0).
                    if kind == "damage" and xf.get("replaceImmuneBloonProperties"):
                        if xf.get("immuneBloonProperties", 0):
                            raise SystemExit("replaceImmuneBloonProperties with a non-zero mask: not modelled")
                        out["supports"].append(dict(out["supports"][-1], kind="immune", mult=0.0, add=0.0, id=(xf.get("mutatorId") or x["type"]) + ":immune"))
            return out

        for b in items(f["behaviors"]):
            if not b:
                continue
            if b["type"] == "AbilityModel":
                # (attack_pos: the tower's attacks listed before it; its ActivateAttack attacks
                # process in that place: recording obyn_l20_r80, Brambles' list shuffled before
                # the Totem attack's.)
                abilities.append(dict(ability(b), attack_pos=len(attacks)))
            if b["type"] in ("AttackModel", "AttackAirUnitModel"):
                attacks.append(parse_attack(b))
        # Corvus's spells' attacks (SpearModel / AncestralMightModel / MalevolenceModel ... .attack): on the
        # tower but acting only while the spell is cast (recording corvus_l10_r40: Ancestral Might's
        # weapon 2 never fires). `spell` keeps them paused.
        spell_names = {(deref(x["f"].get("attack")) or {"f": {}})["f"].get("_name") for x in items(f["behaviors"])
                       if x and x["type"] in SPELL_TYPES and deref(x["f"].get("attack"))}
        for a in attacks:
            if a.get("model_name") in spell_names:
                a["spell"] = True
        # Monkeyopolis.Process (VERIFIED-DECOMP @0x180d49350), once: Banana Farms below tier 5 in
        # range are destroyed and their worth summed; crates = max(worth / valueRequiredForCrate,
        # 1); its EmissionMutator (Mutate @0x180d48480) sets every EmissionsPerRoundFilter's
        # count to cratesPerRound and every CashModel's minimum and maximum to (crates x
        # cashFromCrate + baseIncome) / cratesPerRound. The count is fixed here; the cash is set at
        # run time (Game::monkeyopolis_absorb), 1 crate's worth until then.
        # MagusPerfectusGraveyardStateManagerModel: maxManaStoredInGraveyard and the attack lists of
        # its states (attackManagerStates: Consuming 0, Generating 1, DrainingOverTime 2).
        magus = None
        mgm = next((b["f"] for b in items(f["behaviors"]) if b and b["type"] == "MagusPerfectusGraveyardStateManagerModel"), None)
        if mgm:
            order = {"Consuming": 0, "Generating": 1, "DrainingOverTime": 2}
            states = [[], [], []]
            ams = mgm.get("attackManagerStates")
            ams = values.get(ams["$ref"]) if isinstance(ams, dict) and "$ref" in ams else ams
            for e in (ams or {}).get("items", []):
                if isinstance(e, list) and len(e) == 2 and e[0] in order:
                    lst = values.get(e[1]) if isinstance(e[1], int) else e[1]
                    states[order[e[0]]] = [x for x in (lst or []) if isinstance(x, str)]
            # (UpdateGraveyardFillThreshold @0x180d37d30: at AvailableMana / max >= rateBonusThreshold the
            # paragon gets RateSupportMutator(rateMultplierAmount), @0x18121bc70.)
            magus = {"max": int(mgm.get("maxManaStoredInGraveyard", 0)), "states": states,
                     "rate_threshold": mgm.get("rateBonusThreshold", 0.0), "rate_mult": mgm.get("rateMultplierAmount", 1.0)}
        mopolis = next((b["f"] for b in items(f["behaviors"]) if b and b["type"] == "MonkeyopolisModel"), None)
        mopolis_out = None
        if mopolis:
            n = mopolis.get("cratesPerRound", 1) or 1
            per_crate = (1 * float(mopolis.get("cashFromCrate", 0)) + float(mopolis.get("baseIncome", 0))) / n
            mopolis_out = {"filter": mopolis.get("filterTower") or "", "value": int(mopolis.get("valueRequiredForCrate", 1) or 1),
                           "crate_cash": float(mopolis.get("cashFromCrate", 0)), "base": int(mopolis.get("baseIncome", 0)),
                           "crates": int(n)}
            def mut(o):
                if isinstance(o, dict):
                    if "per_round" in o and o["per_round"] is not None and "emission" in o:
                        o["per_round"] = n
                    if isinstance(o.get("cash"), dict) and "min" in o["cash"]:
                        o["cash"]["min"] = o["cash"]["max"] = per_crate
                    for v in o.values():
                        mut(v)
                elif isinstance(o, list):
                    for v in o:
                        mut(v)
            mut(attacks)
        # MonkeyopolisUpgradeCostModel: MonkeyopolisUpgradeCost.GetUpgradeCost (@0x180d489a0) /
        # IsUpgradeBlocked (@0x180d48d60) on `path`: the same owner's towerFilter towers below tier 5
        # in range (squared distance < range^2) x costPerFarm; blocked with none.
        mcost = next((b["f"] for b in items(f["behaviors"]) if b and b["type"] == "MonkeyopolisUpgradeCostModel"), None)
        mopolis_cost = {"path": int(mcost.get("path", 0)), "per_farm": float(mcost.get("costPerFarm", 0)),
                        "filter": mcost.get("towerFilter") or ""} if mcost else None
        zones = []
        for b in items(f["behaviors"]):
            if b and b["type"] == "SlowBloonsZoneModel":
                zones.append(zone_of(b["f"]))
        orbit = None
        for b in items(f["behaviors"]):
            if b and b["type"] == "OrbitModel":
                op = deref(b["f"]["projectile"])
                disp = next((x["f"].get("display") for x in items(op["f"]["behaviors"]) if x and x["type"] == "DisplayModel"),
                            op["f"].get("display"))
                spin = next((x["f"].get("angle", 0.0) for x in items(op["f"]["behaviors"]) if x and x["type"] == "RotateModel"), 0.0)
                orbit = {"count": b["f"]["count"], "range": b["f"]["range"], "display": disp, "spin": spin}
        round_start_rate = next(({"mult": b["f"]["modifier"], "duration": b["f"]["duration"]} for b in items(f["behaviors"])
                                 if b and b["type"] == "StartOfRoundRateBuffModel"), None)
        # VigilanteTowerBehaviorModel (Desperado): on losing lives, weapon rates x
        # loseLifeAttackSpeedBuff and range + loseLifeRangeBuff for the duration, then a cooldown.
        vigilante = next(([b["f"]["loseLifeAttackSpeedBuff"], b["f"]["loseLifeRangeBuff"],
                           b["f"]["loseLifeBuffDurationFrames"], b["f"]["loseLifeBuffCooldownFrames"]]
                          for b in items(f["behaviors"]) if b and b["type"] == "VigilanteTowerBehaviorModel"), None)
        # Its buffDisplay: on the tower while the buff runs (VigilanteMutator; visual).
        vigilante_fx = next((prefab_name(b["f"].get("buffDisplay")) for b in items(f["behaviors"])
                             if b and b["type"] == "VigilanteTowerBehaviorModel"), None)
        bank = next(({"capacity": b["f"]["capacity"], "interest": b["f"]["interest"], "auto": b["f"].get("autoCollect", False)}
                     for b in items(f["behaviors"]) if b and b["type"] == "BankModel"), None)
        # BankDepositsModel (Monkey Knowledge's BankDeposits): depositPercent, on the bank.
        if bank is not None:
            dep = next((b["f"].get("depositPercent", 0.0) for b in items(f["behaviors"]) if b and b["type"] == "BankDepositsModel"), None)
            if dep is not None:
                bank["deposit"] = dep
        # Buffs this tower gives others in range (Village, Shinobi Tactics).
        support_kinds = {"RangeSupportModel": "range", "RateSupportModel": "rate", "PierceSupportModel": "pierce",
                         "ProjectileSpeedSupportModel": "speed", "VisibilitySupportModel": "camo",
                         "DamageTypeSupportModel": "immune", "SupportShinobiTacticsModel": "rate",
                         "DamageSupportModel": "damage",
                         # AbilityCooldownScaleSupportModel: abilities in range recharge faster;
                         # MonkeyCityIncomeSupportModel (Monkey City): income x incomeModifier.
                         "AbilityCooldownScaleSupportModel": "ability_cd", "MonkeyCityIncomeSupportModel": "income",
                         # SupportRemoveFilterOutTagModel (MIB): towers in range ignore their
                         # FilterOutTag filters.
                         "SupportRemoveFilterOutTagModel": "unfilter",
                         # FreeUpgradeSupportModel (Primary Mentoring / Expertise): upgrades up to
                         # `upgrade` free for towers in range: a 100% discount up to that tier.
                         "FreeUpgradeSupportModel": "discount",
                         # BananaCentralBuffModel: Banana Farms' income x multiplier (global);
                         # CentralMarketBuffModel: Merchantmen's income x multiplier per Central
                         # Market, up to maxStackCount (global).
                         "BananaCentralBuffModel": "income", "CentralMarketBuffModel": "income",
                         # SupportStackingRangeModel (SelfStackingSupportCompounding, Mermonkey 0-0-2+):
                         # each such tower's MutatorTower multiplies range x (1 + rangeMultiplier).
                         "SupportStackingRangeModel": "range_x",
                         # MonkeySubParagonSupportModel: split into Sub / hero entries below.
                         "MonkeySubParagonSupportModel": "subparagon"}

        def supports_of(behaviors):
          supports = []
          for b in behaviors:
              if not b:
                  continue
              sf, kind = b["f"], support_kinds.get(b["type"])
              mult, add = sf.get("multiplier", 0.0), sf.get("additive", 0.0)
              if b["type"] == "PierceSupportModel":
                  add = sf.get("pierce", 0.0)
              if b["type"] == "DamageTypeSupportModel":
                  add = sf.get("immuneBloonProperties", 0)
              if b["type"] == "FreeUpgradeSupportModel":
                  mult = 1.0
              base_filter = {"BananaCentralBuffModel": ["BananaFarm"], "CentralMarketBuffModel": ["MonkeyBuccaneer"]}.get(b["type"], [])
              if b["type"] == "DamageSupportModel":
                  add = sf.get("increase", 0.0)
              if b["type"] == "SupportStackingRangeModel":
                  mult = sf.get("rangeMultiplier", 0.0)
              if b["type"] == "AbilityCooldownScaleSupportModel":
                  mult = sf.get("abilityCooldownSpeedScale", 1.0)
              if b["type"] == "MonkeyCityIncomeSupportModel":
                  mult = sf.get("incomeModifier", 1.0)
              if b["type"] == "AddBehaviorToTowerSupportModel":
                  for x in items(sf.get("behaviors")):
                      if x and x["type"] == "CashIncreaseModel":
                          kind, mult, add = "cash", x["f"].get("multiplier", 0.0), x["f"].get("increase", 0.0)
              # SubCommanderSupportModel: +pierceIncrease pierce and x damageScale damage (+
              # damageIncrease) to Subs in range, itself included; unique (no stacking).
              extra = []
              # SupportShinobiTactics.MutatorTower.Mutate (VERIFIED-DISASM @0xd92090): weapon rates x
              # multiplier, and every projectile's pierce + (1 - multiplier) x the original's.
              if b["type"] == "SupportShinobiTacticsModel":
                  extra = [("pierce_pct", mult, 0.0)]
              if b["type"] == "SubCommanderSupportModel":
                  kind, add = "pierce_all", sf.get("pierceIncrease", 0)
                  extra = [("damage_mult", sf.get("damageScale", 1.0), sf.get("damageIncrease", 0))]
              if not kind:
                  continue
              sets, bases, min_tiers, skins, area_types = [], [], [0, 0, 0], [], []
              # FilterHighestTowerTierModel (FilterTowerModel VERIFIED-DECOMP @0x180e16b40): for a
              # tower whose baseId is in forTowerIds (or any, the list empty), heroes pass unless
              # applyFilterToHeroLevel; else minTier <= TowerModel.tier <= maxTier (the Skywarden's
              # +3 range: only towers up to tier 2 .. 5).
              highest = None
              # FilterTowerParentModel (FilterTower @0x180c216a0): not the owner's parent tower.
              not_parent = any(x and x["type"] == "FilterTowerParentModel" for x in items(sf.get("filters")))
              for x in items(sf.get("filters")):
                  if x and x["type"] == "FilterInTowerTiersModel":
                      min_tiers = [x["f"].get("path%dMinTier" % k, 0) for k in (1, 2, 3)]
                  if x and x["type"] == "FilterHighestTowerTierModel":
                      highest = [x["f"].get("minTier", 0), x["f"].get("maxTier", 5), bool(x["f"].get("applyFilterToHeroLevel")),
                                 [t.strip() for t in str(deref(x["f"].get("forTowerIds")) or "").split(",") if t.strip()]]
                  if x and x["type"] == "FilterInSetModel":
                      sets.append(x["f"]["towerSet"])
                  if x and x["type"] == "FilterInBaseTowerIdModel":
                      bases += [s for s in (deref(x["f"].get("baseIds")) or []) if isinstance(s, str)]
                  # FilterInHeroSkinIdModel (FilterTowerModel @0x180e16f40): TowerModel.skinName in skinIds
                  # (Sword of Power / She-Ra: the She-Ra and He-Man hero skins).
                  if x and x["type"] == "FilterInHeroSkinIdModel":
                      skins += [s for s in (deref(x["f"].get("skinIds")) or []) if isinstance(s, str)]
                  # FilterTowerByPlaceableAreaModel (non-exclusive): Admiral Brickell's +1 pierce only
                  # for water towers (recordings hr_admiralbrickell_l10/15/20_team: none on the Super
                  # Monkey in her range).
                  if x and x["type"] == "FilterTowerByPlaceableAreaModel" and not x["f"].get("exclusive"):
                      area_types += [v for v in (deref(x["f"].get("areaTypes")) or []) if isinstance(v, int)]
              bases += [s for s in (deref(sf.get("towerBaseIdList")) or []) if isinstance(s, str)] + base_filter
              supports.append({"kind": kind, "mult": mult, "add": add,
                               "id": sf.get("mutatorId") or sf.get("stackName") or b["type"],
                               "global": bool(sf.get("isGlobal") or sf.get("isGlobalRange")),
                               "radius": sf["customRadius"] if sf.get("isCustomRadius") else None,
                               "self": bool(sf.get("appliesToOwningTower") or b["type"] in ("SupportShinobiTacticsModel", "SupportStackingRangeModel")),
                               # RangeSupport.MutatorTower (@0x180d795b0) stretches TravelStrait
                               # lifespans too; ability range zones' Mutator (@0x180d79db0) doesn't.
                               "range_life": b["type"] == "RangeSupportModel",
                               # SupportModel.onlyAffectParagon: Support.AddMutator (@0x180d9d6a0)
                               # adds it with AddParagonMutator, the only way onto a Paragon.
                               "only_paragon": bool(sf.get("onlyAffectParagon")),
                               "min_tiers": min_tiers,
                               "stacks": max(sf.get("maxStacks") or 0, sf.get("stackLimit") or 0, sf.get("maxStackCount") or 0, 1),
                               "sets": sets, "not_parent": not_parent, "bases": bases, "skins": skins, "area_types": area_types, "highest_tier": highest, "tier_cap": sf["upgrade"] if b["type"] == "FreeUpgradeSupportModel" else sf.get("tierCap", 5),
                               # BuffIndicatorUi: the icon shown over towers this buffs.
                               "icon": sf.get("buffIconName") if sf.get("showBuffIcon") else None,
                               # SupportModel's BuffIndicatorModel (.ctor @0x181249bb0): buffName,
                               # maxStackSize (stackable when over 1); FullName = icon + name.
                               "buff_name": sf.get("buffLocsName") or "", "buff_max": sf.get("maxStackSize") or 0})
              for k2, m2, a2 in extra:
                  supports.append(dict(supports[-1], kind=k2, mult=m2, add=a2, id=supports[-1]["id"] + "_" + k2))
              # MonkeySubParagonSupportModel (Navarch): Filter (@0x180d3dee0) takes a Tower whose
              # baseId is MonkeySub or whose TowerModel IsHero. Its MutatorTower.Mutate
              # (VERIFIED-DISASM @0x180d45640): every ProjectileModel's DamageModel not named
              # FirstStrike gets damage += damage x (hero ? heroBonusDamage : subBonusDamage)
              # (DamageModifierForTag additives untouched), every projectile pierce += pierce x
              # (hero ? heroBonusPierce : subBonusPierce); a hero (HeroModel) also gets xpScale x
              # heroXpMultiplier and every weapon SetRate(rate x heroRateMultiplier); Subs no rate.
              # Kind "subparagon": mult = the damage bonus, add = the pierce bonus.
              if b["type"] == "MonkeySubParagonSupportModel" and supports and supports[-1]["kind"] == "subparagon":
                  base = supports.pop()
                  for who, d, pc, r, xpm in (("sub", sf.get("subBonusDamageMultiplier", 0.0), sf.get("subBonusPierceMultiplier", 0.0), None, None),
                                             ("hero", sf.get("heroBonusDamageMultiplier", 0.0), sf.get("heroBonusPierceMultiplier", 0.0),
                                              sf.get("heroRateMultiplier", 1.0), sf.get("heroXpMultiplier", 1.0))):
                      filt = {"bases": ["MonkeySub"], "heroes": False} if who == "sub" else {"bases": [], "heroes": True}
                      supports.append(dict(base, kind="subparagon", mult=d, add=pc, id="SubParagon_" + who, **filt))
                      if r is not None:
                          supports.append(dict(base, kind="rate", mult=r, add=0.0, id="SubParagon_" + who + "_rate", **filt))
                      if xpm is not None:
                          supports.append(dict(base, kind="hero_xp", mult=xpm, add=0.0, id="SubParagon_" + who + "_xp", **filt))
          return supports
        supports = supports_of(items(f["behaviors"]))
        tiers = items(f["tiers"])
        # AirUnitModel (Heli Pilot, Monkey Ace): the flying unit the attacks fire from. A Heli
        # (HeliMovementModel) steers; its modes are the main attack's *SettingModels. An Ace
        # (PathMovementModel) flies the first air attack's selectable *PatternModels.
        air, air_modes = None, []
        for b in items(f["behaviors"]):
            if b and b["type"] == "AirUnitModel":
                bs = [x for x in items(b["f"].get("behaviors")) if x]
                hm = next((x["f"] for x in bs if x["type"] == "HeliMovementModel"), None)
                pm = next((x["f"] for x in bs if x["type"] == "PathMovementModel"), None)
                fm = next((x["f"] for x in bs if x["type"] == "FighterMovementModel"), None)
                rm = next((x["f"] for x in bs if x["type"] == "RosaliaMovementModel"), None)
                if rm:
                    # RosaliaMovement (VERIFIED-DISASM ApplyMovement @0x180d81400, UpdateMovement
                    # @0x180d85c60, UpdateJump @0x180d85880): her AirUnit, on her spot until Flight
                    # Boost's pursuit, jumping back after. GetHeight (@0x180d82980): terrain height
                    # while AirUnitModel.blocksPlacement (levels 1-6), else 250.
                    air = {"display": prefab_name(b["f"].get("display")), "speed": rm["maxSpeed"],
                           "accel": rm["movementForceStart"], "slowdown": rm.get("slowdownRadiusMax", 0.0),
                           "grounded": bool(b["f"].get("blocksPlacement")),
                           "rosalia": {k: rm.get(k, 0.0) for k in ("maxSpeed", "rotationSpeed", "movementForceStart",
                                       "movementForceEnd", "slowdownRadiusMax", "slowdownRadiusMinSquared",
                                       "slowdownRadiusMin", "minVelocityCapScale", "pursuitDistance", "groupingOffset",
                                       "jumpUpTimeFrames", "jumpDownTimeFrames", "jumpSpeedScale",
                                       "noTargetSlowdownDistance", "noTargetVelocityScale")}}
                elif fm:
                    # STAND-IN P-FIGHTER: FighterMovementModel (Aircraft Carrier planes) steers
                    # at maxSpeed with no slow-down, turning at most turningSpeed rad per frame
                    # (sideways acceleration speed x turningSpeed x 60), so it overshoots and
                    # comes round again like the game's flyovers. Rolls and loops aren't drawn.
                    air = {"display": prefab_name(b["f"].get("display")), "speed": fm["maxSpeed"],
                           "accel": fm["maxSpeed"] * fm.get("turningSpeed", 0.035) * 60.0, "slowdown": 1.0,
                           # FighterMovement.Process (VERIFIED-DISASM @0x180d23c90): maxSpeed,
                           # turningSpeed, minDistanceToTargetBeforeFlyover, distanceOfFlyover.
                           "fighter": [fm["maxSpeed"], fm.get("turningSpeed", 0.035), fm.get("minDistanceToTargetBeforeFlyover", 40.0),
                                       fm.get("distanceOfFlyover", 75.0)]}
                elif hm:
                    air = {"display": prefab_name(b["f"].get("display")), "speed": hm["maxSpeed"],
                           "accel": hm["movementForceStart"], "slowdown": hm["slowdownRadiusMax"],
                           # HeliMovement.ApplyMovement / UpdateRotation / GetRepulsionVector
                           # (VERIFIED-DISASM @0x180d29c30, @0x180d2d460, @0x180d2b280).
                           "heli": {k: hm.get(k, 0.0) for k in ("maxSpeed", "rotationSpeed", "strafeDistanceSquared",
                                    "otherHeliRepulsionRange", "movementForceStart", "movementForceEnd",
                                    "otherHeliRepulsonForce", "slowdownRadiusMax", "slowdownRadiusMin",
                                    "slowdownRadiusMinSquared", "minVelocityCapScale")}}
                elif pm:
                    air = {"display": prefab_name(b["f"].get("display")), "speed": pm["speed"],
                           "catch_up": pm.get("catchUpSpeed", 0.0), "patterns": [],
                           # PathMovement.Process: turn rate (deg/s) off the path and banking.
                           "turn": pm.get("rotation", 0.0), "bank": pm.get("bankRotation", 0.0),
                           "bank_mul": pm.get("bankRotationMul", 0.0),
                           # PathMovement.TakeOffAnimation: scale and pitch as it takes off.
                           "takeoff": {"time": pm.get("takeOffTime", 0.0), "exp": pm.get("takeOffExponent", 1.0),
                                       "anim": pm.get("takeOffAnimTime", 0.0), "scale": pm.get("takeOffScale", 1.0),
                                       "scale_exp": pm.get("takeOffScaleExponent", 1.0), "pitch": pm.get("takeOffPitch", 0.0),
                                       "pitch_exp": pm.get("takeOffPitchExponent", 1.0)} if pm.get("takeOffAnimTime") else None}
        # SpiritTowerMovementModel (Corvus's Spirit): the tower itself flies. STAND-IN P-SPIRIT:
        # steered like a drone at maxSpeed, accelerationPerFrame per frame, slowing within
        # `tolerance`; its leash to Corvus (`distance`) isn't modelled.
        sm = next((b["f"] for b in items(f["behaviors"]) if b and b["type"] == "SpiritTowerMovementModel"), None)
        if sm and not air:
            air = {"display": prefab_name(f.get("display")), "speed": sm.get("maxSpeed", 100.0),
                   "accel": sm.get("accelerationPerFrame", 0.1667) * 3600.0, "slowdown": max(sm.get("tolerance", 1.0), 1.0),
                   # SpiritTowerMovement (`spirit_step`); the *Frames fields: (int)(seconds x 60) (the recording's R lines: Range(79, 180)).
                   "spirit_move": {"distance": sm.get("distance", 0.0), "tolerance": sm.get("tolerance", 0.0),
                                   "accel_pf": sm.get("accelerationPerFrame", 0.0), "min_pf": sm.get("minSpeedPerFrame", 0.0),
                                   "max_pf": sm.get("maxSpeedPerFrame", 0.0), "rotation": sm.get("rotation", 0.0),
                                   "accel_angle": sm.get("accelerateInAngle", 0.0),
                                   "decel_angle": sm.get("startDeceleratingIfAngleGreaterThan", 0.0),
                                   "search_frames": int(sm.get("searchDelay", 0.0) * 60),
                                   "retreat_frames": int(sm.get("delayUntilNoTargetRetreat", 0.0) * 60),
                                   "idle_min_frames": int(sm.get("delayBetweenIdleMin", 0.0) * 60),
                                   "idle_max_frames": int(sm.get("delayBetweenIdleMax", 0.0) * 60)}}
        if air:
            for b in items(f["behaviors"]):
                if b and b["type"] in ("AttackModel", "AttackAirUnitModel"):
                    for x in items(b["f"]["behaviors"]):
                        m = {"FollowTouchSettingModel": "Pointer", "LockInPlaceSettingModel": "Point",
                             "PursuitSettingModel": "Pursuit"}.get(x["type"]) if x else None
                        if m and m not in air_modes:
                            air_modes.append(m)
                        if "patterns" not in air or not x:
                            continue
                        # (A pattern the player can't pick still flies its tower: the Sun Temple's
                        # plane circles; recording super_probe/super_400 PM lines.)
                        selectable = bool(x["f"].get("isSelectable"))
                        xf = x["f"]
                        p = None
                        if x["type"] == "CirclePatternModel":
                            p = {"mode": "Circle", "rx": xf["radius"], "ry": xf["radius"],
                                 "reverse": bool(xf.get("reverse"))}
                        elif x["type"] == "FigureEightPatternModel":
                            p = {"mode": "Infinite" if xf.get("rotated") else "FigureEight",
                                 "rx": xf["radius"], "ry": xf["radius"],
                                 "use_tower": bool(xf.get("useTowerPosition", True))}
                        elif x["type"] == "CenterElipsePatternModel":
                            p = {"mode": "Centered", "rx": xf["widthRadius"], "ry": xf["heightRadius"],
                                 "reverse": bool(xf.get("reverse")), "use_tower": False}
                        if p and p["mode"] not in air_modes and p["mode"] not in [q["mode"] for q in air["patterns"]]:
                            air["patterns"].append(p)
                            if selectable:
                                air_modes.append(p["mode"])
        # BeastHandlerLeashModel: the pet(s) this tier leashes (towerModel / towerModelSecond),
        # spawned as permanent sub-towers inside the handler's range (HYPOTHESIS P-PET).
        pets = []
        leash_rotate = False
        merge_fx = merged_fx = power_fx = None
        merge_sound = []
        leash_power = {}
        paragon_towers = []
        for b in items(tobj["f"]["behaviors"]):
            # TowerCreateTowerModel (Corvus's Spirit, Lord Phoenix's PermaPhoenix): a permanent
            # sub-tower that exists while the tower does, kept like pets.
            if b and b["type"] == "TowerCreateTowerModel":
                sp = sub_tower(deref(b["f"].get("towerModel")), None)
                if sp:
                    # (Corvus's spells' attacks (SpearModel.attack...) are on his Spirit but only act
                    # while the spell is cast: recording corvus_l03_r20, the Spear never fires.)
                    spell_attacks = {(deref(x["f"].get("attack")) or {"f": {}})["f"].get("_name") for x in items(tobj["f"]["behaviors"])
                                     if x and x["type"] in SPELL_TYPES and deref(x["f"].get("attack"))}
                    if spell_attacks and isinstance(sp.get("tier"), dict):
                        sp["tier"]["attacks"] = [a for a in sp["tier"].get("attacks", []) if a.get("model_name") not in spell_attacks]
                    pets.append(sp)
            # TowerCreateParagonTowerModel (Magus Perfectus's Dark Phoenix): one tower, made once the
            # paragon is active (Process @0x180da3fe0), towerModels[min(degree / 20, 4)]
            # (GetParagonTowerModelTier @0x180da3cf0); not a pet (made at run time).
            if b and b["type"] == "TowerCreateParagonTowerModel":
                # (isAirBasedTower: CreateTower at z 250, the constant @0x183e4fed8.)
                air_based = bool(b["f"].get("isAirBasedTower"))
                paragon_towers.extend(dict(sp, air_based=air_based) for sp in (sub_tower(deref(m), None) for m in items(b["f"].get("towerModels"))) if sp)
            # TranceTotemSpawnerModel (Mermonkey x-x-4+): its TranceTotem sub-tower, on the
            # Mermonkey's spot while no target point is set (Process @0x180dbc4a0), kept like pets.
            if b and b["type"] == "TranceTotemSpawnerModel":
                sp = sub_tower(deref(b["f"].get("tower")), None)
                if sp:
                    pets.append(sp)
            # DroneSupportModel (Etienne): `count` drones (droneModel), kept like pets.
            if b and b["type"] == "DroneSupportModel":
                dm = deref(b["f"].get("droneModel"))
                sp = sub_tower(dm, None)
                if sp:
                    pets += [dict(sp, drone=drone_spec(b["f"], dm))] * int(b["f"].get("count", 1))
            if b and b["type"] == "BeastHandlerLeashModel":
                # rotateToLeashedTower (+0x4c): RotateToLeashedTower turns the handler to a moved pet.
                leash_rotate = bool(b["f"].get("rotateToLeashedTower"))
                # validMergeTargetObjectPath (+0x88): the merge input's marker on valid targets.
                merge_fx = prefab_name(b["f"].get("validMergeTargetObjectPath"))
                # mergedTextDisplayPrefab / powerTextDisplayPrefab / mergeSound: Contribute's texts
                # and sound.
                merged_fx = prefab_name(b["f"].get("mergedTextDisplayPrefab"))
                power_fx = prefab_name(b["f"].get("powerTextDisplayPrefab"))
                merge_sound = sounds(b, ["mergeSound"])
                # piranhaPetModel / microraptorPetModel / gyrfalconPetModel (+0x90 / 0x98 / 0xa0):
                # GetMatchingPetModel by beast (merges: GetTotalPowerForBeast, the contributor cap).
                for beast, key in (("Piranha", "piranhaPetModel"), ("Microraptor", "microraptorPetModel"), ("Gyrfalcon", "gyrfalconPetModel")):
                    pm = deref(b["f"].get(key))
                    if pm:
                        leash_power[beast] = pet_power(pm["f"])
                for key in ("towerModel", "towerModelSecond"):
                    sp = sub_tower(deref(b["f"].get(key)), None)
                    if sp:
                        pets.append(sp)
        # Skywarden: ToggleFocusStanceModel (Focus: range / interval / lifespan multipliers) and
        # DamageBasedAttackSpeedModel (faster per `threshold` damage dealt, reset when idle).
        stance, damage_speed, rod_manager, state_pierce = None, None, None, None
        for b in items(tobj["f"]["behaviors"]):
            # StatePoppedBasedPierceModel (Skywarden x-x-2+; StatePoppedBasedPierce.OnBloonDamaged
            # @0x180d990e0, PierceMutator.Mutate @0x180d92b80).
            if b and b["type"] == "StatePoppedBasedPierceModel":
                bf = b["f"]
                state_pierce = {"states": [t for t in items(bf.get("bloonStates")) if isinstance(t, str)],
                                "duration": bf.get("buffDuration", 0.0), "mult": bf.get("pierceMultiplier", 0.0),
                                "add": bf.get("pierceAdditive", 0.0), "cap": bf.get("pierceCap", 0.0),
                                "must_mod": bool(bf.get("mustBeModified"))}
            # LightningRodManagerModel (Skywarden x-5-x; LightningRodManager.OnBloonDamaged
            # @0x180d32ea0): the damage types whose hits make a rod zap.
            if b and b["type"] == "LightningRodManagerModel":
                rod_manager = [t for t in items(b["f"].get("damageTypesToZap")) if isinstance(t, str)]
            if b and b["type"] == "ToggleFocusStanceModel":
                bf = b["f"]
                stance = {"range": bf.get("rangeMultiplier", 1.0), "rate": bf.get("rateMultiplier", 1.0),
                          "lifespan": bf.get("projectilelifespanMultiplier", 1.0)}
            if b and b["type"] == "DamageBasedAttackSpeedModel":
                bf = b["f"]
                damage_speed = {"threshold": bf.get("damageThreshold", 1.0), "increase": bf.get("increasePerThreshold", 0.0),
                                "max_stacks": bf.get("maxStacks", 0), "idle_frames": bf.get("maxTimeInFramesWithoutDamage", 0),
                                "cap": bf.get("damageCap", 0.0)}
        # RoundBasedAttackSpeedModel (Engineer Paragon): (bonusAttackSpeedPerRoundPercent,
        # maxWeaponAttackSpeed).
        round_speed = next(([b["f"].get("bonusAttackSpeedPerRoundPercent", 0.0), b["f"].get("maxWeaponAttackSpeed", 0.0)]
                            for b in items(tobj["f"]["behaviors"]) if b and b["type"] == "RoundBasedAttackSpeedModel"), None)
        # GyrfalconPatternModel (Beast Handler birds): dive, grab bloons, grapple them.
        grapple = None
        for b in items(tobj["f"]["behaviors"]):
            if not (b and b["type"] == "AttackAirUnitModel"):
                continue
            for x in items(b["f"].get("behaviors")):
                if not (x and x["type"] == "GyrfalconPatternModel"):
                    continue
                xf = x["f"]
                dmg = lambda k: ((deref(xf.get(k)) or {}).get("f") or {})
                gf = [y for z in items(b["f"].get("behaviors")) if z and z["type"] == "AttackFilterModel" for y in items(z["f"].get("filters")) if y]
                # noGrabEffect (PlayNoGrabEffect, UpdateMovement @0x180dc8130): a strike that
                # leaves the bird holding nothing (Pouakai's PouakaiFx). Display only.
                no_grab = prefab_name((dmg("noGrabEffectModel") or {}).get("assetId"))
                grapple = {"no_grab_fx": [[no_grab, 1.0]] if no_grab else [],
                           "speed": xf.get("maxSpeed", 80.0), "exclude_tags": [y["f"]["tag"] for y in gf if y["type"] == "FilterOutTagModel"], "exclude_bloons": [y["f"]["bloonId"] for y in gf if y["type"] == "FilterOutBloonModel"], "camo_filter": any(y["type"] == "FilterInvisibleModel" and y["f"].get("isActive") for y in gf), "immune": dmg("initialDamageModel").get("immuneBloonProperties", 0), "snap": xf.get("snapDistance", 5.0), "y_offset": xf.get("initialYOffset", 30.0), "moab_scale": xf.get("moabSpeedScale", 1.0), "idle_min": xf.get("idleMinTimeFrames", 0), "idle_max": xf.get("idleMaxTimeFrames", 0), "dive_mult": xf.get("bloonTargetSpeedMultiplier", 1.0),
                           "cooldown": xf.get("cooldown", 1.0), "rate": xf.get("grappleDamageRate", 1.0),
                           "initial": dmg("initialDamageModel").get("damage", 0.0),
                           "grapple": dmg("grapplingDamageModel").get("damage", 0.0),
                           "initial_moab": dmg("initialDamageMoabModifierModel").get("damageAddative", 0.0),
                           "grapple_moab": dmg("grapplingDamageMoabModifierModel").get("damageAddative", 0.0),
                           "regrow_add": dmg("regrowDamageModifierModel").get("damageAddative", 0.0),
                           "amount": xf.get("grabAmount", 1), "radius": xf.get("grabRadius", 10.0),
                           # extraGrabAmount (+0x100, a float): UpdateMovement (@0x180dc8130) adds it
                           # to grabAmount (a Beast Handler ContributionMutator sets it).
                           "extra": xf.get("extraGrabAmount", 0.0),
                           "rot_speed": xf.get("rotationSpeed", 0.0),
                           "keep": bool(xf.get("keepPickingUpBloons")), "adjacent": bool(xf.get("enableAdjacentHover")), "keep_range": xf.get("keepPickingBloonsRange", 0.0),
                           "penalty": {"Lead": xf.get("leadPiercePenalty", 0), "Ceramic": xf.get("ceramicPiercePenalty", 0),
                                       "Moab": xf.get("moabPiercePenalty", 0), "Bfb": xf.get("bfbPiercePenalty", 0),
                                       "Zomg": xf.get("zomgPiercePenalty", 0), "Ddt": xf.get("ddtPiercePenalty", 0)}}
        # SubmergeModel (Sub x-3-x+): the "Submerge" target mode swaps the attacks for
        # submergeAttackModel (camo-stripping / Bloontonium pulses); towers in range get their
        # ability cooldowns sped up and heroes more XP.
        # DruidVengeanceEffectModel (Avatar of Wrath): glow effects and bolt displays by how many
        # damage "stacks" Wrath adds (smallGlowEffectStacks / medium / epic).
        # BuffBlowbackZoneModel (DanD level 15+): towers in range get every WindModel's distance
        # x multiplier (mutationId wind_buff, not stacking).
        blowback = None
        for b in items(tobj["f"]["behaviors"]):
            if b and b["type"] == "BuffBlowbackZoneModel":
                blowback = [b["f"].get("multiplier", 1.0), b["f"].get("range", 0.0)]
        vengeance = None
        for b in items(tobj["f"]["behaviors"]):
            if b and b["type"] == "DruidVengeanceEffectModel":
                vf = b["f"]
                fx = [prefab_name((deref(vf.get(k)) or {}).get("f", {}).get("assetId")) for k in
                      ("smallGlowEffectModel", "mediumGlowEffectModel", "epicGlowEffectModel")]
                vengeance = {"fx": fx, "stacks": [vf.get("smallGlowEffectStacks", 0), vf.get("mediumGlowEffectStacks", 0),
                                                   vf.get("epicGlowEffectStacks", 0)],
                             "displays": [vf.get("defaultProjectilePath"), vf.get("weakProjectilePath"),
                                          vf.get("mediumProjectilePath"), vf.get("epicProjectilePath")]}
        # MonkeyTempleModel (Sun Temple / True Sun God): upgrading to it sacrifices the towers in
        # range; each TempleTowerMutatorGroup (Tier One: Sun Temple's, Tier Two: True Sun God's)
        # whose tower set's sacrificed worth reaches `cost` applies its mutators
        # (MonkeyTemple.ActOnSacrifice, VERIFIED-DISASM @0xd5cd30: worth >= cost).
        temple = None
        for b in items(tobj["f"]["behaviors"]):
            if b and b["type"] == "MonkeyTempleModel":
                # towerGroupCount: StartSacrifice keeps only this many tower sets, by worth
                # descending (Sun Temple 3, True Sun God 4).
                temple = {"groups": [], "delay": b["f"].get("weaponDelay", 0.0),
                          "group_count": b["f"].get("towerGroupCount", 0),
                          "fx": prefab_name((deref(b["f"].get("effectModel")) or {}).get("f", {}).get("assetId")),
                          # towerEffectModel: on each tower it consumes (visual).
                          "tower_fx": prefab_name((deref(b["f"].get("towerEffectModel")) or {}).get("f", {}).get("assetId"))}
        for b in items(tobj["f"]["behaviors"]):
            if not (temple is not None and b and b["type"].startswith("TempleTowerMutatorGroupTier")):
                continue
            g = {"set": b["f"]["towerSet"], "cost": b["f"]["cost"], "two": b["type"].endswith("TwoModel"),
                 "attacks": [], "muts": []}
            for m in items(b["f"]["mutators"]):
                if not m:
                    continue
                mf = m["f"]
                # Each mutator on its own (MonkeyTemple applies them one by one, in priority
                # order, and evaluates each one's conditionalId on a sacrifice): its
                # BehaviorMutator.priority (each Initialise's BaseMutator ctor, VERIFIED-DECOMP, e.g.
                # AddAttackTowerMutator.Initialise @0x180c1c1f0: 5), kind, value, the attack it adds
                # (index into `attacks`, else -1) and its CheckTempleUnderLevel.
                MUT_VALUE = {"DamageTowerMutatorModel": "damage", "PierceTowerMutatorModel": "pierce",
                             "ProjectileSpeedTowerMutatorModel": "speedModifier",
                             "ProjectileSizeTowerMutatorModel": "sizeModifier", "RangeTowerMutatorModel": "rangeIncrease",
                             "ReloadTimeTowerMutatorModel": "multiplier", "WindChanceTowerMutatorModel": "windChance"}
                mc = deref(mf.get("conditionalId"))
                mu = {"p": {"AddAttackTowerMutatorModel": 5, "AddBehaviorToTowerMutatorModel": 10,
                            "RangeTowerMutatorModel": 1}.get(m["type"], 20),
                      "a": len(g["attacks"]) if m["type"] == "AddAttackTowerMutatorModel"
                      and deref(mf.get("attackModel")) else -1,
                      "k": m["type"].removesuffix("TowerMutatorModel"),
                      "v": mf.get(MUT_VALUE.get(m["type"], ""), 0.0) or 0.0,
                      "u": [mc["f"]["towerSet"], mc["f"]["cost"]] if mc and mc["type"] == "CheckTempleUnderLevelModel" else None,
                      "supports": [], "round_cash": 0.0}
                if m["type"] == "AddBehaviorToTowerMutatorModel":
                    bs = [x for x in items(mf.get("behaviors")) if x]
                    mu["supports"] = supports_of(bs)
                    mu["round_cash"] = sum(x["f"].get("cashPerRound", 0.0) for x in bs if x["type"] == "PerRoundCashBonusTowerModel")
                    # BonusCashZoneModel (the Support groups): x multiplier on pop cash in the tower's
                    # range (BonusCashZone.GetRange @0x180c36130: towerModel.range), one per stackName.
                    mu["cash_zones"] = [[x["f"].get("multiplier", 0.0), x["f"].get("stackName") or ""] for x in bs if x["type"] == "BonusCashZoneModel"]
                g["muts"].append(mu)
                if m["type"] == "AddAttackTowerMutatorModel" and deref(mf.get("attackModel")):
                    am = deref(mf["attackModel"])
                    # The attack's family: its name without the version (TrueGoldenGlaivesV2 ->
                    # TrueGoldenGlaives).
                    fam = re.sub(r"V\d+$", "", (am["f"].get("_name") or "").removeprefix("AttackModel_").rstrip("_"))
                    g["attacks"].append([fam, parse_attack(am)])
            temple["groups"].append(g)
        submerge = None
        for b in items(tobj["f"]["behaviors"]):
            if b and b["type"] == "SubmergeModel" and deref(b["f"].get("submergeAttackModel")):
                bf = b["f"]
                # The effect each pulse shows: SubmergeEffectModel's (Bloontonium scanners).
                # SubmergeModel.attackDisplayPath (SubmergeEffect) is a display that stays on the
                # Sub while it is under (display_fx below; vis_monkeysub_500: one, all along).
                sub_fx = next((prefab_name(deref(x["f"].get("effectModel"))["f"].get("assetId"))
                               for x in items(tobj["f"]["behaviors"])
                               if x and x["type"] == "SubmergeEffectModel" and deref(x["f"].get("effectModel"))), None)
                sub_attack = parse_attack(deref(bf["submergeAttackModel"]))
                sub_attack["fire_fx"] = sub_fx
                submerge = {"attack": sub_attack,
                            "display_fx": prefab_name(bf.get("attackDisplayPath")),
                            "cooldown_scale": bf.get("abilityCooldownSpeedScale", 1.0),
                            "cooldown_scale_global": bf.get("abilityCooldownSpeedScaleGlobal", 1.0),
                            "hero_xp": bf.get("heroXpScale", 1.0), "depth": bf.get("submergeDepth", 0.0)}
        # SupportShinobiTactics.MutatorTower.Mutate (VERIFIED-DISASM @0xd92090) adds a share of the
        # pierce of the first projectile in the tower model with the same id (recording ninja_032:
        # the caltrops, id "Projectile" like the shurikens, get 8% of the shuriken's 2).
        def walk_projs(x):
            if isinstance(x, dict):
                if "pid" in x and "pierce" in x:
                    yield x
                for v in x.values():
                    yield from walk_projs(v)
            elif isinstance(x, list):
                for v in x:
                    yield from walk_projs(v)
        first_pierce = {}
        for pj in walk_projs(attacks):
            first_pierce.setdefault(pj["pid"], pj["pierce"])
        for pj in walk_projs(attacks):
            pj["shinobi_base"] = first_pierce[pj["pid"]]
        return {"name": f["_name"], "tiers": tiers, "range": f["range"], "global": f.get("isGlobalRange", False),
                "air": air, "submerge": submerge, "air_modes": air_modes,
                # PursuitSettingModel.pursuitDistance (PursuitSetting.GetPursuitDestination).
                "pursuit_distance": next((x["f"].get("pursuitDistance", 0.0) for b in items(f["behaviors"]) if b and b["type"] in ("AttackModel", "AttackAirUnitModel")
                                          for x in items(b["f"]["behaviors"]) if x and x["type"] == "PursuitSettingModel"), None), "grapple": grapple, "stance": stance, "damage_speed": damage_speed, "state_pierce": state_pierce, "rod_manager": rod_manager, "round_speed": round_speed, "magus": magus, "paragon_towers": paragon_towers, "mopolis": mopolis_out, "mopolis_cost": mopolis_cost,
                # TapTowerAbilityBehavior.IsBanned (VERIFIED-DECOMP @0x180e5dcb0), the model part:
                # Overclock / Take Aim can't pick a paragon, a Beast Handler pet, an
                # IgnoreAllMutatorsTowerModel tower, an ignoreTowerForSelection one (IsSelectable), a
                # power tower (powerName) or a base id in its static list (.cctor @0x180e5e170).
                # A Beast Handler of tier 1+ needs an active beast other than a Gyrfalcon (runtime).
                "tap_banned": bool(f.get("isParagon") or f.get("ignoreTowerForSelection") or f.get("powerName")
                                   or tower_behaviors & {"BeastHandlerPetModel", "IgnoreAllMutatorsTowerModel"}
                                   or (f.get("baseId") or "") in TAP_BANNED),
                "tap_beasts": (f.get("baseId") == "BeastHandler" and (f.get("tier") or 0) >= 1),
                # RestockGeraldoInventoryOnUpgradeModel (Geraldo level 20): its OnUpgraded
                # (@0x180d81260) has the owner's shop stocked to the maximum once
                # (UnityToSimulation.MaxGeraldoStock -> GeraldoShopInventory.SetStockToMax).
                "restock_items": any(b and b["type"] == "RestockGeraldoInventoryOnUpgradeModel" for b in items(f["behaviors"])),
                # OverrideCamoDetectionModel (Monkey Sense): FirstUpdate gives the tower and its
                # sub-towers a camo-detection mutator (Tower.AddMutatorIncludeSubTowers).
                "detect_camo": any(b and b["type"] == "OverrideCamoDetectionModel" and b["f"].get("detectCamo") for b in items(f["behaviors"])),
                # Display only. The tower's extra displays (TowerModel DisplayModels besides its body:
                # Mermonkey's base, Arctic Wind's snow, Ball Lightning's base, Superstorm's cloud) and
                # LinkDisplayScaleToTowerRangeModel: a display (by prefab name) scaled to range /
                # displayRadius (those extras, the Inferno Ring loop).
                "extras": [{"name": prefab_name(b["f"].get("display")), "scale": b["f"].get("scale", 0.0)}
                           for b in items(f["behaviors"]) if b and b["type"] == "DisplayModel"
                           and b["f"].get("display") and b["f"].get("display") != f.get("display") and prefab_name(b["f"].get("display"))],
                # CreateEffectOnUpgradeModel: the effect this tier plays as it's bought (Beast
                # Handler's BeastUpgradeFx, Etienne's radar pulse; most towers the generic ones).
                "upgrade_fx": next((prefab_name((deref(b["f"].get("effectModel")) or {"f": {}})["f"].get("assetId"))
                                    for b in items(f["behaviors"]) if b and b["type"] == "CreateEffectOnUpgradeModel"), None),
                # CreateEffectOnParentOnAttackModel: [effect, scale] on the parent tower as this one attacks
                # (the Trance Totem's siren spiral on its Mermonkey). Display only.
                "parent_attack_fx": next(([prefab_name((deref(b["f"].get("effectModel")) or {"f": {}})["f"].get("assetId")),
                                           (deref(b["f"].get("effectModel")) or {"f": {}})["f"].get("scale", 0.0)]
                                          for b in [x for a in items(f["behaviors"]) if a for x in [a] + (items(a["f"].get("behaviors")) if a["type"] == "AttackModel" else [])]
                                          if b and b["type"] == "CreateEffectOnParentOnAttackModel"), None),
                # PointLineEffectModel (Skywarden x-5-x): a line display (`beam`, a display GUID, every
                # lineDisplayLength) along its line shots. Display only.
                "point_line": next(({"beam": (deref(b["f"].get("lineDisplayPath")) or {"f": {}})["f"].get("assetPath"),
                                     "len": b["f"].get("lineDisplayLength", 0.0), "endless": False, "start": None, "end": None}
                                    for b in items(f["behaviors"]) if b and b["type"] == "PointLineEffectModel"), None),
                # CreateEffectOnRoundEndModel: an effect on the tower as each round ends (the Rare Quincy
                # Action Figure). Display only.
                "round_end_fx": next((prefab_name((deref(b["f"].get("effectModel")) or {"f": {}})["f"].get("assetId"))
                                      for b in items(f["behaviors"]) if b and b["type"] == "CreateEffectOnRoundEndModel"), None),
                # CreateEffectOnAirUnitModel: an effect kept on the tower's air unit (Heli x-3-x+'s
                # DowndraftGust). Display only.
                "air_fx": next((prefab_name((deref(b["f"].get("effectModel")) or {"f": {}})["f"].get("assetId"))
                                for b in items(f["behaviors"]) if b and b["type"] == "CreateEffectOnAirUnitModel"), None),
                "range_links": [[prefab_name(b["f"].get("displayPath")), b["f"].get("displayRadius", 0.0)]
                                for b in items(f["behaviors"]) if b and b["type"] == "LinkDisplayScaleToTowerRangeModel"
                                and prefab_name(b["f"].get("displayPath")) and b["f"].get("displayRadius")],
                # Corvus's passives: AttunementModel (Attunement.Process -> CorvusManager.ActivateAttunement,
                # VERIFIED-DECOMP @0x180faf000) and SpiritualWillModel (SpiritualWill.Process @0x180fc2260).
                "corvus": next(({"attune": next(([a["f"].get("maxSpeedMultiplier", 1.0), a["f"].get("maxDamageMultiplier", 1.0)]
                                                  for a in items(f["behaviors"]) if a and a["type"] == "AttunementModel"), None),
                                 "will": next((a["f"].get("manaPerSecond", 0) for a in items(f["behaviors"]) if a and a["type"] == "SpiritualWillModel"), 0),
                                 # BalanceModel: Balance.ManaGenerationEquation (VERIFIED-DECOMP @0x180faf220).
                                 "balance": next(([a["f"].get("maxGenerationManaPoolThreshold", 0.0), a["f"].get("maxGenerationRate", 1.0),
                                                   a["f"].get("minGenerationManaPoolThreshold", 0.0), a["f"].get("minGenerationRate", 1.0)]
                                                  for a in items(f["behaviors"]) if a and a["type"] == "BalanceModel"), None)}
                                for b in items(f["behaviors"]) if b and b["type"] in ("AttunementModel", "SpiritualWillModel", "BalanceModel")), None),
                # TowerSellModel (Monkey Knowledge Better Sell Deals / Flat Pack Buildings): each one's
                # multiplier joins Tower.GetTotalSaleTransforms (TowerSell.TransformSalePerc while it has
                # charges: all of them 9999999).
                "sell_transforms": [b["f"].get("multiplier", 0.0) for b in items(f["behaviors"]) if b and b["type"] == "TowerSellModel"],
                # WeaponReloadPercentageOnTargetPrioModel (Monkey Knowledge Flanking Maneuvers): while the
                # tower targets targetType, a ReloadTimeTowerMutator (rate - rate x multiplier).
                "reload_prio": [[b["f"].get("targetType"), b["f"].get("multiplier", 0.0)] for b in items(f["behaviors"])
                                if b and b["type"] == "WeaponReloadPercentageOnTargetPrioModel"],
                "attacks": attacks, "pets": pets, "leash_rotate": leash_rotate, "merge_fx": merge_fx, "merged_fx": merged_fx, "power_fx": power_fx, "merge_sound": merge_sound, "leash_power": leash_power, "abilities": abilities, "orbit": orbit, "zones": zones, "vengeance": vengeance, "blowback": blowback, "temple": temple,
                "round_start_rate": round_start_rate, "vigilante": vigilante, "vigilante_fx": vigilante_fx,
                # VigilanteTowerBehavior.OnBloonLeaked (VERIFIED-DECOMP @0x180dc0f30): while the buff runs,
                # a leaked bloon pays GetCashForLayers x income multiplier x bloonLeakValueModifier.
                "vigilante_leak": next((b["f"].get("bloonLeakValueModifier", 0.0) for b in items(f["behaviors"])
                                        if b and b["type"] == "VigilanteTowerBehaviorModel"), 0.0),
                # GetModifiedLeakLivesLost (VERIFIED-DECOMP @0x180ddf3c0): while the buff runs, a bloon whose
                # layerNumber is at most oneHealthHighestBloon's costs at most 1 life.
                "vigilante_one_hp": next((b["f"].get("oneHealthHighestBloon") or None for b in items(f["behaviors"])
                                          if b and b["type"] == "VigilanteTowerBehaviorModel"), None), "bank": bank, "supports": supports,
                # PerRoundCashBonusTowerModel (Merchantman, Favored Trades...): cash each round end.
                # SpiritOfTheForestModel (Druid x-x-4+): vines along the track; each zone's
                # DamageOverTimeCustomModel by distance from the Druid (close / middle / far).
                # (Vines: offsetMax jitters each other path segment's point; currentRadius grows by
                # amountPerFrame a round frame from the range to circleRadius, a ring of vines each
                # generateRadius; SpiritOfTheForest.GeneratePositions / Process / Update.)
                "spirit": next(({"close": b["f"].get("closeRange", 0.0), "middle": b["f"].get("middleRange", 0.0),
                                 "offset": b["f"].get("offsetMax", 0.0), "circle": b["f"].get("circleRadius", 0.0),
                                 "step": b["f"].get("generateRadius", 0.0), "per_frame": b["f"].get("amountPerFrame", 0.0),
                                 # AddObjectAtPosition (VERIFIED-DECOMP @0x180d92f10): the effect prefabs by
                                 # band, and the rotation / scale ranges (visual).
                                 # (SpikeParagonDamageZone.AddObjectAtPosition @0x180d8dd10: one objectsToPlace list
                                 # for every band, the second draw unused, scale from the third; STAND-IN:
                                 # its rotation is the position's own, the clone's positions have none: 0.)
                                 "objects": [[prefab_name(g) for g in (deref(b["f"].get(k if b["type"] == "SpiritOfTheForestModel" else "objectsToPlace")) or []) if isinstance(g, str)]
                                             for k in ("objectsToPlaceClose", "objectsToPlaceMiddle", "objectsToPlaceFar")],
                                 "rot": [b["f"].get("rotationMin", 0.0), b["f"].get("rotationMax", 0.0)],
                                 "obj_scale": [b["f"].get("scaleMin", 1.0), b["f"].get("scaleMax", 1.0)],
                                 "pos_rot": b["type"] == "SpikeParagonDamageZoneModel",
                                 # (Each zone's mutator id: DamageOverTimeZone.InitialiseZone (@0x180d1aca0)
                                 # takes mutatorId, or the model's name when that is "": 0-x-2's
                                 # "DamageOverTimeZoneModel_Medium", not kept on a MOAB pop.)
                                 "zones": [(lambda z, d: {"damage": d.get("damage", 0.0), "interval": d.get("interval", 1.0),
                                                       "immune": d.get("immuneBloonProperties", 0),
                                                       "tags": [t for t in (deref(d.get("bloonTagsList")) or []) if isinstance(t, str)],
                                                       "mult": d.get("multiplier", 0.0), "add": d.get("additive", 0.0),
                                                       "tag_mods": [tag_mod(m) for m in items(d.get("damageModifierModels"))
                                                                    if m and m["type"] == "DamageModifierForTagModel" and m["f"].get("tag")],
                                                       # (DamageOverTime.OnDestroy @0x180fe5480: with damageOnDestroy the
                                                       # behaviour's removal (BloonExit) ticks once more at once.)
                                                       "on_destroy": bool(d.get("damageOnDestroy", False)),
                                                       "id": z.get("mutatorId") or z.get("_name", "")})(
                                               (deref(b["f"].get(k)) or {}).get("f", {}),
                                               ((deref((deref(b["f"].get(k)) or {}).get("f", {}).get("behaviorModel")) or {}).get("f") or {}))
                                           for k in ("damageOverTimeZoneModelClose", "damageOverTimeZoneModelMiddle", "damageOverTimeZoneModelFar", "damageOverTimeZoneModel")
                                           if deref(b["f"].get(k))]}
                                # SpikeParagonDamageZoneModel (Spike Paragon's carpet): the same growing
                                # rings and positions (SpikeParagonDamageZone.GeneratePositions / Update /
                                # AddObjectAtPosition, @0x180d8e2e0 / @0x180d8f700 / @0x180d8dd10), one
                                # zone whose range is currentGeneratedRadius (GetRange @0x180cb58b0).
                                for b in items(tobj["f"]["behaviors"]) if b and b["type"] in ("SpiritOfTheForestModel", "SpikeParagonDamageZoneModel")), None),
                # CollectCashZoneModel (Banana Farm x-x-5, Banana Farmer): CollectCashZone.Process
                # (@0x180d09440) pulls cash in (lerp) within the attract radius (the tower's range
                # when useTowerRange) and collects it within collectRange.
                "collect_zone": next(({"attract": b["f"].get("attractRange", 0.0), "collect": b["f"].get("collectRange", 0.0),
                                       "lerp": b["f"].get("lerpMultiplier", 0.0), "use_range": bool(b["f"].get("useTowerRange")),
                                       "camo": bool(b["f"].get("onlyAttractsCamo")), "wait": int(b["f"].get("minEmitWaitTimeFrames", 0)),
                                       "filter": b["f"].get("towerFilter") or "",
                                       # CollectCashZone.PlayAnimation (58.2 @0x1810343a0): animateTower /
                                       # rotate (both Banana Farmers; not Banana Farm x-x-5).
                                       "animate": bool(b["f"].get("animateTower")), "rotate": bool(b["f"].get("rotate"))}
                                      for b in items(tobj["f"]["behaviors"]) if b and b["type"] == "CollectCashZoneModel"), None),
                # Its further CollectCashZones, in behaviour order (Banana Farmer Pro 0-1-0+: the camo one).
                "collect_zone_more": [{"attract": b["f"].get("attractRange", 0.0), "collect": b["f"].get("collectRange", 0.0),
                                       "lerp": b["f"].get("lerpMultiplier", 0.0), "use_range": bool(b["f"].get("useTowerRange")),
                                       "camo": bool(b["f"].get("onlyAttractsCamo")), "wait": int(b["f"].get("minEmitWaitTimeFrames", 0)),
                                       "filter": b["f"].get("towerFilter") or "",
                                       "animate": bool(b["f"].get("animateTower")), "rotate": bool(b["f"].get("rotate"))}
                                      for b in items(tobj["f"]["behaviors"]) if b and b["type"] == "CollectCashZoneModel"][1:],
                # BloonscrapperModel (58.0's Bloonscrapper): capacity, suction, shredding, scrap and its
                # deposit, the eject WindModel and the shred hit projectile (Bloonscrapper.Process
                # @0x181025e50, AddToScrapper @0x181024cc0, HasRoom @0x181025650, AddScrap @0x181024b60).
                "scrapper": next(({"capacity": b["f"].get("maxCapacity", 0), "suction_speed": b["f"].get("suctionSpeed", 0.0),
                                   "shred_hits": b["f"].get("shredBloonHits", 0), "moab_damage_inc": b["f"].get("moabDamageIncrease", 0.0),
                                   "max_moab_damage": b["f"].get("maxMoabDamage", 0.0), "scrap_mode": bool(b["f"].get("isScrapMode")),
                                   "moab_dist_mult": b["f"].get("moabDistanceMultiplier", 0.0), "deposit": b["f"].get("depositAmount", 0.0),
                                   "scrap_per_deposit": b["f"].get("scrapPerDeposit", 0.0), "overfill": b["f"].get("overfillPercentage", 0.0),
                                   "charging": bool(b["f"].get("isCharging")), "moab_limit": b["f"].get("moabLimit", 0),
                                   "moabs_block": bool(b["f"].get("moabsBlockBloons")), "max_shred_frames": b["f"].get("maxShredTimeFrames", 0),
                                   "max_shred_time": b["f"].get("maxShredTime", 0.0), "shred_rate": b["f"].get("shredRate", 0.0),
                                   "shred_rate_frames": b["f"].get("shredRateFrames", 0), "overfill_decay": b["f"].get("overfillDecayPerFrame", 0.0),
                                   "cash_mult": b["f"].get("cashMultiplier", 1.0), "mutation_id": b["f"].get("MutationId") or "",
                                   # 58.1: scrap x scrapToCashValue paid at the round's end (OnRoundComplete @0x18102feb0).
                                   "round_cash": bool(b["f"].get("scrapToCashOnRoundEnd")),
                                   "round_cash_value": b["f"].get("scrapToCashValue", 0.0),
                                   "eject_wind": (lambda w: w and {"min": w["f"].get("distanceMin", 0.0), "max": w["f"].get("distanceMax", 0.0),
                                                                   "speed_mult": w["f"].get("speedMultiplier", 1.0), "chance": w["f"].get("chance", 0.0),
                                                                   "moabs": bool(w["f"].get("affectMoab")),
                                                                   "tag_scale": w["f"].get("distanceScaleForTags", 0.0),
                                                                   "tags": [t for t in str(w["f"].get("distanceScaleForTagsTags") or "").split(",") if t],
                                                                   "tag_inclusive": bool(w["f"].get("tagInclusive"))})(deref(b["f"].get("ejectWindModel"))),
                                   "shred_hit": (lambda q: q and projectile(q))(deref(b["f"].get("shredHitProjectileModel"))),
                                   # BloonscrapperDisplayBehaviorModel's suction offset (x, y, height): the bloons'
                                   # suction centre (BloonscrapperDisplayBehavior.get_SuctionCentre @0x181024890).
                                   "suction": next(([d["f"].get("?None@2", 0.0), d["f"].get("?None@3", 0.0), d["f"].get("bloonSuctionOffset", 0.0)]
                                                    for d in items(tobj["f"]["behaviors"]) if d and d["type"] == "BloonscrapperDisplayBehaviorModel"), None)}
                                  for b in items(tobj["f"]["behaviors"]) if b and b["type"] == "BloonscrapperModel"), None),
                # HoverMovementModel (the Bloonscrapper's flight; HoverMovement @ research/dumps/decomp/HoverMovement).
                "hover": next(({k: b["f"].get(k) for k in ("minSpeed", "maxSpeed", "decelerateAngle", "minTurnSpeed", "maxTurnSpeed",
                                                         "acceleration", "deceleration", "maxTiltAngle", "stayInTowerRange",
                                                         "chargeSpeedMultiplier", "chargeSuctionRateMultiplier", "chargeRadius",
                                                         "speedBoostPerRedPopped", "speedBoostPerRainbowPopped", "speedBoostPerBfbPopped",
                                                         "speedBoostMax", "terrainSpeedModifier", "chargeCooldown",
                                                         "chargeRefreshAfterLeak", "maxChargeDuration", "speedBoostDuration")}
                               | {"before": sum(1 for x in items(tobj["f"]["behaviors"])[:k] if x and x["type"] in ("AttackModel", "AttackAirUnitModel")),
                                  "display": prefab_name(a["f"].get("display")),
                                  "patrol": patrol_of(items, tobj)}
                               # (It sits in the tower's AirUnitModel; `before`: the tower's attacks
                               # listed ahead of that AirUnit, which act before it moves each tick.)
                               for k, a in enumerate(items(tobj["f"]["behaviors"])) if a and a["type"] == "AirUnitModel"
                               for b in items(a["f"].get("behaviors")) if b and b["type"] == "HoverMovementModel"), None),
                # ActivateAbilityAfterIntervalModel (Carpet of Spikes): the tower's ability goes
                # off by itself every `interval` seconds.
                "auto_ability": next((b["f"].get("interval", 0.0) for b in items(tobj["f"]["behaviors"])
                                      if b and b["type"] == "ActivateAbilityAfterIntervalModel"), None),
                # AddBehaviorToBloonInZoneModel with an IgnoreDmgImmunityModel (Striker Jones's Black
                # Resistance, zoneRadius 9999999): every bloon gets IgnoreDmgImmunity; its PreCollision
                # (VERIFIED-DECOMP @0x180ff8120): once per projectile, chance >= 1 or syncedRandom
                # NextDouble <= chance -> a mutator removing removeBloonProperties for good.
                "ignore_zone": next(([x["f"].get("removeBloonProperties", 0), x["f"].get("chance", 0.0)]
                                     for b in items(tobj["f"]["behaviors"]) if b and b["type"] == "AddBehaviorToBloonInZoneModel"
                                     for x in items(b["f"].get("behaviors")) if x and x["type"] == "IgnoreDmgImmunityModel"), None),
                # AddBehaviorToBloonInZoneModel with a GrowBlockModel (Grow Blocker, Druid Paragon):
                # regrow bloons in the zone don't regrow (zoneRadius; 0 = bound to the range).
                # HexManagerModel (Ezili's MOAB Hex): its HexModel's [damagePercentOfMax, interval].
                "hex": next(([deref(b["f"].get("hex"))["f"].get("damagePercentOfMax", 0.0), deref(b["f"].get("hex"))["f"].get("interval", 1.0)]
                             for b in items(tobj["f"]["behaviors"]) if b and b["type"] == "HexManagerModel" and deref(b["f"].get("hex"))), None),
                "grow_block": next(((0.0 if b["f"].get("bindRadiusToTowerRange") else b["f"].get("zoneRadius", 0.0))
                                    for b in items(tobj["f"]["behaviors"]) if b and b["type"] == "AddBehaviorToBloonInZoneModel"
                                    and any(x and x["type"] == "GrowBlockModel" for x in items(b["f"].get("behaviors")))), None),
                # FreezeNearbyWaterModel (Ice Monkey Arctic Wind): water in range freezes so land
                # towers can stand on it (radius 0: the tower's range).
                "freeze_water": next((b["f"].get("radius", 0.0) for b in items(tobj["f"]["behaviors"])
                                      if b and b["type"] == "FreezeNearbyWaterModel"), None),
                # FreezeNearbyWater.CreateMutator (VERIFIED-DECOMP @0x180d24dd0): towers in the zone
                # show freezeAsset (DisplayModel, ShowDisplayForTerrainModel water) under them (visual).
                "freeze_fx": next((prefab_name(b["f"].get("freezeAsset")) for b in items(tobj["f"]["behaviors"])
                                   if b and b["type"] == "FreezeNearbyWaterModel"), None),
                # BonusLivesPerRoundModel: livesRestored each round end while lives are under
                # maxLivesAboveStartingLives x the starting lives.
                "bonus_lives": next(([b["f"].get("livesRestored", 0), b["f"].get("maxLivesAboveStartingLives", 1.0)]
                                     for b in items(tobj["f"]["behaviors"]) if b and b["type"] == "BonusLivesPerRoundModel"
                                     and "amount" not in b["f"]), None),
                # The other BonusLivesPerRoundModel (Monkey Knowledge Healthy Bananas, mk_mutate.py):
                # BonusLivesPerRound.OnRoundEnd (VERIFIED-DECOMP) AddHealth(amount), a "+n" text.
                "round_lives": sum(b["f"].get("amount", 0) for b in items(tobj["f"]["behaviors"])
                                   if b and b["type"] == "BonusLivesPerRoundModel" and "amount" in b["f"]),
                "round_cash": sum(b["f"].get("cashPerRound", 0.0) for b in items(tobj["f"]["behaviors"])
                                  if b and b["type"] == "PerRoundCashBonusTowerModel"),
                # SkimBloons.OnBloonCreate (VERIFIED-DISASM @0x180d8c320): AddCash(skimAmount) and
                # tower cashEarned += it for each bloon the Spawner makes (Benjamin).
                "skim": sum(b["f"].get("skimAmount", 0.0) for b in items(tobj["f"]["behaviors"])
                            if b and b["type"] == "SkimBloonsModel"),
                "round_cash_shared": sum(b["f"].get("cashPerRound", 0.0) for b in items(tobj["f"]["behaviors"])
                                          if b and b["type"] == "PerRoundCashBonusTowerModel" and b["f"].get("distributeCash", False)),
                # Buccaneer economy: MerchantShipModel marks a merchant ship, TradeEmpireBuffModel
                # raises the taken ships' round cash and damage (Game::trade_empire_mutators), CashbackZoneModel raises sell value in
                # range, FlagshipAttackSpeedIncreaseModel speeds up attacks.
                "merchant": any(b and b["type"] == "MerchantShipModel" for b in items(tobj["f"]["behaviors"])),
                "trade_empire": next(({"per_ship": b["f"].get("cashPerRoundPerMechantship", 0.0),
                                       "per_favoured": b["f"].get("cashPerRoundPerFavouredTrades", 0.0),
                                       "cap": b["f"].get("maxMerchantmanCapBonus", 0),
                                       "damage": b["f"].get("damageBuff", 0), "ceramic": b["f"].get("ceramicDamageBuff", 0),
                                       "moab": b["f"].get("moabDamageBuff", 0),
                                       "id": b["f"].get("mutatorId") or "",
                                       "icon": (b["f"].get("buffIconName") or None)
                                               if (b["f"].get("buffIconName") or b["f"].get("buffLocsName")) else None,
                                       "buff_name": b["f"].get("buffLocsName") or "",
                                       "buff_max": b["f"].get("maxStackSize") or 0}
                                      for b in items(tobj["f"]["behaviors"]) if b and b["type"] == "TradeEmpireBuffModel"), None),
                # BuffIconPerTowerInRangeModel (Druid Jungle's Bounty): one icon counting the towers
                # (baseId in towerIdFilter) in its Zoned<Tower>, range rangeOverride if > 0.
                # BananaFarmerCamoBananasModel (Banana Farmer Pro 0-1-0+): the first camoBananaFarmCount
                # Banana Farms in its range get camoBananaWeaponModel on their first AttackModel
                # (CamoBananaMutator.Mutate @0x18155acf0; TowerFilter @0x18100fe00).
                # MonkeyBankerModel (Banana Farmer Pro 0-0-2+; MonkeyBanker @0x18106c900..): banks in range
                # earn more (BankIncomeMutator, base + stacking, both bankIncomeMultiplierBase), full
                # ones are collected; isBananaFinancier deposits bankInstaDeposit* on a loan.
                "banker": next(({"mult": b["f"].get("bankIncomeMultiplierBase", 0.0), "per_stack": b["f"].get("bankIncomeMultiplierPerStack", 0.0), "max_stacks": int(b["f"].get("bankIncomeMaxStacks", 0)),
                                 "financier": bool(b["f"].get("isBananaFinancier")), "deposit": b["f"].get("bankInstaDepositAmount", 0.0),
                                 "deposit_stack": b["f"].get("bankInstaDepositStackAmount", 0.0), "deposit_max": b["f"].get("bankInstaDepositMaxStackAmount", 0.0)}
                                for b in items(tobj["f"]["behaviors"]) if b and b["type"] == "MonkeyBankerModel"), None),
                # BananaFarmerRegrowBananasModel (Banana Farmer Pro 0-2-0+): a linked Banana Farm (player
                # input) regrows every regrowPerBanana-th banana (every one when isBananaIntelligenceBureau,
                # whose range also gives every Banana Farm the weak one); the skin's model.
                "regrow": next(({"per_banana": int(b["f"].get("regrowPerBanana", 0)), "bureau": bool(b["f"].get("isBananaIntelligenceBureau")),
                                 "skin": projectile(deref(b["f"]["regrowBananaSkinModel"]))}
                                for b in items(tobj["f"]["behaviors"]) if b and b["type"] == "BananaFarmerRegrowBananasModel"), None),
                # TechBotTriggerToggleModel (Tech Bot Prime 0-3-0): the TSM's Auto / Manual buttons.
                "tech_toggle": any(b and b["type"] == "TechBotTriggerToggleModel" for b in items(tobj["f"]["behaviors"])),
                # TechAmbushBotSpawnerModel (0-0-1+): towerLimit AmbushBots, each with an Ambush Tech zone.
                "ambush_spawner": next(({"limit": int(b["f"].get("towerLimit", 0)), "bot": sub_tower(deref(b["f"]["tower"]), None),
                                         "radius": next((ab_b["f"].get("radius", 0.0) for ab in items(deref(b["f"]["tower"])["f"]["behaviors"]) if ab and ab["type"] == "AbilityModel"
                                                         for ab_b in items(ab["f"]["behaviors"]) if ab_b and ab_b["type"] == "AmbushTechModel"), 0.0)}
                                        for b in items(tobj["f"]["behaviors"]) if b and b["type"] == "TechAmbushBotSpawnerModel" and deref(b["f"].get("tower"))), None),
                "camo_bananas": next(({"count": int(b["f"].get("camoBananaFarmCount", 0)),
                                       "weapon": parse_attack({"i": -1, "type": "AttackModel", "f": {"weapons": [deref(b["f"]["camoBananaWeaponModel"])],
                                                                                                    "behaviors": [], "range": 0.0}})["weapons"][0]}
                                      for b in items(tobj["f"]["behaviors"]) if b and b["type"] == "BananaFarmerCamoBananasModel"
                                      and deref(b["f"].get("camoBananaWeaponModel")) and b["f"].get("camoBananaFarmCount", 0) >= 1), None),
                "tower_count_icon": next(({"icon": b["f"].get("buffLocsName") or "", "buff_name": b["f"].get("buffLocsFullName") or "",
                                           "range": b["f"].get("rangeOverride", 0.0),
                                           "filter": [x for x in (deref(b["f"].get("towerIdFilter")) or []) if isinstance(x, str)]}
                                          for b in items(tobj["f"]["behaviors"]) if b and b["type"] == "BuffIconPerTowerInRangeModel"), None),
                # DiscountZoneModel (TowerManager.GetZoneDiscount @0x180c2bd90 reads every field).
                "discount_zones": [{"mult": b["f"].get("discountMultiplier", 0.0), "stack_limit": b["f"].get("stackLimit", 0),
                                    "group": b["f"].get("stackName") or "", "affect_self": bool(b["f"].get("affectSelf")),
                                    "tier_cap": b["f"].get("tierCap", 0), "tier_min": b["f"].get("tierMin", 0),
                                    "bases": [s for s in (deref(b["f"].get("towerBaseIdList")) or []) if isinstance(s, str)],
                                    "upgrade_id": b["f"].get("upgradeId") or "", "global": bool(b["f"].get("isGlobal")),
                                    "own_only": bool(b["f"].get("dontAffectOthersInCoop")),
                                    "icon": (b["f"].get("buffIconName") or None)
                                            if (b["f"].get("buffIconName") or b["f"].get("buffLocsName")) else None,
                                    "buff_name": b["f"].get("buffLocsName") or "", "buff_max": b["f"].get("maxStackSize") or 0}
                                   for b in items(tobj["f"]["behaviors"]) if b and b["type"] == "DiscountZoneModel"],
                # TowerModel.sellbackModifierAdd (Banana Farm x-x-2+ 0.1) and ignoreMaxSellPercent,
                # read by TowerManager.TransformSellAmount / Tower.get_SaleValue (@0x180c2d860 /
                # @0x180c1b520).
                "sellback": tobj["f"].get("sellbackModifierAdd", 0.0) or 0.0,
                "ignore_max_sell": bool(tobj["f"].get("ignoreMaxSellPercent")),
                # TowerModel.blockSelling (+0x133): InGame.SellTower (VERIFIED-DECOMP 58.2 @0x180ddea10),
                # the sell button's path, returns before UnityToSimulation.SellTower (Game::sell_ui).
                "block_selling": bool(tobj["f"].get("blockSelling")),
                # TowerModel.doesntRotate (+0xe0): Tower.RotateTower (VERIFIED-DECOMP 58.2 @0x180d13750)
                # skips the turn unless forced; only Tower.RotateAroundPivot (a turning map area)
                # calls it unforced (logic_turn_area).
                "doesnt_rotate": bool(tobj["f"].get("doesntRotate")),
                # MonkeyTemple.StartSacrifice (VERIFIED-DECOMP @0x180d43510) never sacrifices a
                # tower whose model is a power (powerName), a paragon, ignoreTowerForSelection, a
                # Geraldo item (geraldoItemName), a sub-tower named *Phoenix* or with an AirUnit, or
                # baseId "TranceTotem". (Heroes, pets, the redeploying / suspended: the clone's own.)
                "no_sacrifice": bool(tobj["f"].get("powerName") or tobj["f"].get("geraldoItemName")
                                     or tobj["f"].get("isParagon") or tobj["f"].get("ignoreTowerForSelection")
                                     or tobj["f"].get("baseId") == "TranceTotem"
                                     or (tobj["f"].get("isSubTower")
                                         and ("Phoenix" in (tobj["f"].get("_name") or "")
                                              or any(b and b["type"] == "AirUnitModel" for b in items(tobj["f"]["behaviors"]))))),
                "cashback": next(({"mult": b["f"].get("cashbackZoneMultiplier", 0.0), "max": b["f"].get("cashbackMaxPercent", 0.95),
                                   "stacks": b["f"].get("maxStacks", 1),
                                   # groupName (TransformSellAmount sums per group) and baseIdsArray
                                   # (empty: every tower).
                                   "group": b["f"].get("groupName") or "",
                                   "bases": [x for x in (deref(b["f"].get("baseIdsArray")) or []) if isinstance(x, str) and x],
                                   # its BuffIndicatorModel (TowerBehaviorBuffModel.GetBuffIndicatorModel:
                                   # none when both names are empty)
                                   "icon": (b["f"].get("buffIconName") or None)
                                           if (b["f"].get("buffIconName") or b["f"].get("buffLocsName")) else None,
                                   "buff_name": b["f"].get("buffLocsName") or "",
                                   "buff_max": b["f"].get("maxStackSize") or 0}
                                  for b in items(tobj["f"]["behaviors"]) if b and b["type"] == "CashbackZoneModel"), None),
                # Its further CashbackZones (Banana Farmer Pro: AdaptiveWorkersMajor and Minor), each
                # its own entry in the Simulation's CashbackZone list.
                "cashback_more": [x for x in ({"mult": b["f"].get("cashbackZoneMultiplier", 0.0), "max": b["f"].get("cashbackMaxPercent", 0.95),
                                   "stacks": b["f"].get("maxStacks", 1),
                                   # groupName (TransformSellAmount sums per group) and baseIdsArray
                                   # (empty: every tower).
                                   "group": b["f"].get("groupName") or "",
                                   "bases": [x for x in (deref(b["f"].get("baseIdsArray")) or []) if isinstance(x, str) and x],
                                   # its BuffIndicatorModel (TowerBehaviorBuffModel.GetBuffIndicatorModel:
                                   # none when both names are empty)
                                   "icon": (b["f"].get("buffIconName") or None)
                                           if (b["f"].get("buffIconName") or b["f"].get("buffLocsName")) else None,
                                   "buff_name": b["f"].get("buffLocsName") or "",
                                   "buff_max": b["f"].get("maxStackSize") or 0}
                                  for b in items(tobj["f"]["behaviors"]) if b and b["type"] == "CashbackZoneModel")][1:],
                "flagship": next((b["f"].get("attackSpeedIncrease", 1.0) for b in items(tobj["f"]["behaviors"])
                                  if b and b["type"] == "FlagshipAttackSpeedIncreaseModel"), None),
                # AddMakeshiftAreaModel (Carrier Flagship): deck areas, in the tower's local
                # (x right, y forward) units, that become placeable land at height z.
                "decks": [{"points": [[q[0], q[1]] for q in (deref(b["f"].get("points")) or []) if isinstance(q, list)],
                           "height": next((q[2] for q in (deref(b["f"].get("points")) or []) if isinstance(q, list) and len(q) > 2), 0.0),
                           "exclude": [x for x in (deref(b["f"].get("filterOutSpecificTowers")) or []) if isinstance(x, str)],
                           # newAreaType: the Area it creates is placeable for towers whose areaTypes
                           # list it (Map.IsPlaceableInAreaType): Pontoon 2 (land on water), Portable Lake 1.
                           "area": b["f"].get("newAreaType", 0),
                           # The AreaModel's name (CreatePlaceableAreaModel: the model's _name), matched by
                           # MakeshiftArea*Support.restrictToAreas (EndsWith); filterInTowerSizes
                           # (Map.CanHaveTowerSize: TowerModel.GetTowerSize by radius).
                           "name": b["f"].get("_name") or "",
                           "sizes": [x for x in items(b["f"].get("filterInTowerSizes")) if isinstance(x, str)]}
                          for b in items(tobj["f"]["behaviors"]) if b and b["type"] == "AddMakeshiftAreaModel"],
                # Portable Lake Pro's MakeshiftArea*Support (towers placed on an area the tower made,
                # MakeshiftAreaSupport.IsTowerInArea): restrictToAreas, mutatorId, the
                # FilterTowerByPlaceableAreaModel filters (areaTypes, exclusive); range (rangeMultiplier),
                # footprint (sizeMultiplier), acid (maxAmmo, the check's maxCount / mutationId).
                "area_supports": [dict({"kind": {"MakeshiftAreaRangeSupportModel": "range", "MakeshiftAreaFootprintSupportModel": "footprint",
                                                  "MakeshiftAreaAcidicMixtureSupportModel": "acid"}[b["type"]],
                                         "restrict": b["f"].get("restrictToAreas") or "", "id": b["f"].get("mutatorId") or "",
                                         "filters": [{"types": [x for x in items(fl["f"].get("areaTypes")) if isinstance(x, int)], "exclusive": bool(fl["f"].get("exclusive"))}
                                                     for fl in items(b["f"].get("filters")) if fl and fl["type"] == "FilterTowerByPlaceableAreaModel"],
                                         "mult": b["f"].get("rangeMultiplier", b["f"].get("sizeMultiplier", 0.0)),
                                         "max_ammo": int(b["f"].get("maxAmmo", 0))},
                                        **({"count": int(deref(b["f"]["acidicMixtureCheckModel"])["f"].get("maxCount", 0)),
                                            "check_id": deref(b["f"]["acidicMixtureCheckModel"])["f"].get("mutationId") or ""}
                                           if deref(b["f"].get("acidicMixtureCheckModel")) else {}))
                                   for b in items(tobj["f"]["behaviors"]) if b and b["type"] in ("MakeshiftAreaRangeSupportModel", "MakeshiftAreaFootprintSupportModel", "MakeshiftAreaAcidicMixtureSupportModel")],
                # CashPerTowerInMakeshiftAreaModel.cashAmount: per tower placed on its areas at round end.
                "area_cash": next((float(b["f"].get("cashAmount", 0)) for b in items(tobj["f"]["behaviors"])
                                   if b and b["type"] == "CashPerTowerInMakeshiftAreaModel"), None),
                # PreEmptiveStrikeLauncherModel (Sub x-5-x): a strike at each MOAB-class bloon.
                "preempt": next((projectile(deref(b["f"]["projectileModel"])) for b in items(tobj["f"]["behaviors"])
                                 if b and b["type"] == "PreEmptiveStrikeLauncherModel" and deref(b["f"].get("projectileModel"))), None),
                "preempt_offset": next(([b["f"].get("throwOffsetX", 0.0), b["f"].get("throwOffsetY", 0.0), b["f"].get("throwOffsetZ", 0.0)]
                                        for b in items(tobj["f"]["behaviors"]) if b and b["type"] == "PreEmptiveStrikeLauncherModel"), [0.0, 0.0, 0.0]),
                # throwOffsetSecond: Launch (@0x180d5e190) uses it on even launches (currentOffsetIndex)
                # when it isn't zero (the Sub Paragon's).
                "preempt_offset2": next(([b["f"].get("throwOffsetSecondX", 0.0), b["f"].get("throwOffsetSecondY", 0.0), b["f"].get("throwOffsetSecondZ", 0.0)]
                                        for b in items(tobj["f"]["behaviors"]) if b and b["type"] == "PreEmptiveStrikeLauncherModel"), [0.0, 0.0, 0.0]),
                # animationState / animationStateSecond: Launch's SetAnimation on the Sub's weapon
                # (second on odd launches when it is set; none when the first is 0). Display only.
                "preempt_anim": next(([b["f"].get("animationState", 0), b["f"].get("animationStateSecond", 0)]
                                      for b in items(tobj["f"]["behaviors"]) if b and b["type"] == "PreEmptiveStrikeLauncherModel"), [0, 0]),
                # ejectEffectModel: Launch's effect at the launch point (visual).
                "preempt_fx": next((blazing_one(b["f"].get("ejectEffectModel")) for b in items(tobj["f"]["behaviors"])
                                    if b and b["type"] == "PreEmptiveStrikeLauncherModel"), None),
                # RotateToDefaultPositionTowerModel (Buccaneer 4xx / 5xx): on reaching that tier the
                # tower turns to `rotation` (OnUpgraded @0x180d86c70).
                "default_rot": [[b["f"].get("rotation", 0.0), float(b["f"].get("onlyOnReachingTier", 0))]
                                for b in items(tobj["f"]["behaviors"]) if b and b["type"] == "RotateToDefaultPositionTowerModel"],
                # PlacementAreaTypeRangeBuffModel (Mermonkey): range x this when placed on water.
                # ChurchillBaseRotationModel (Apex Plasma Master): the base turns to the turret.
                "base_rotation": any(b and b["type"] == "ChurchillBaseRotationModel" for b in items(tobj["f"]["behaviors"])),
                "water_range": next((b["f"].get("rangeMultiplier", 1.0) for b in items(tobj["f"]["behaviors"])
                                     if b and b["type"] == "PlacementAreaTypeRangeBuffModel"), 1.0),
                "set": f.get("towerSet", 0),
                # PrinceOfDarknessZombieBuffModel: every undead bloon (from any Necromancer) gets
                # +damageIncrease damage and travels distanceMultiplier as far.
                "zombie_buff": next(([b["f"].get("damageIncrease", 0.0), b["f"].get("distanceMultiplier", 1.0)]
                                     for b in items(f["behaviors"]) if b and b["type"] == "PrinceOfDarknessZombieBuffModel"), None),
                # MonkeyCityModel (Village x-x-4+): MonkeyCity.OnRoundPassed adds one free towerId
                # to the TowerInventory each round end from roundsTillMultiplier round ends on.
                # AddFreeTowerAfterRoundsModel (Super Monkey Beacon 0-3-0): OnRoundPassed (VERIFIED-DECOMP
                # @0x181009170, BridgeMessaging OnRoundEnd) adds one towerId each `rounds` round ends.
                "free_tower": next(({"tower": b["f"].get("towerId"), "mult": b["f"].get("multiplier", 0.0),
                                     "rounds": b["f"].get("roundsTillMultiplier", 0)}
                                    for b in items(f["behaviors"]) if b and b["type"] == "MonkeyCityModel"),
                                   next(({"tower": b["f"].get("towerId"), "mult": 1.0, "rounds": b["f"].get("rounds", 0), "reset": True}
                                         for b in items(f["behaviors"]) if b and b["type"] == "AddFreeTowerAfterRoundsModel"), None)),
                # ComancheDefenceModel (Heli x-x-4 / x-x-5): mini Comanches (towerModel) called in.
                "comanche": next(({"cooldown": b["f"].get("cooldownFrames", 0), "duration": b["f"].get("durationFrames", 0),
                                   "per_round": b["f"].get("maxActivationsPerRound", 0), "count": b["f"].get("reinforcementCount", 0),
                                   "immediate": bool(b["f"].get("immediate")), "tower": sub_tower(deref(b["f"].get("towerModel")), None)}
                                  for b in items(f["behaviors"]) if b and b["type"] == "ComancheDefenceModel"
                                  and sub_tower(deref(b["f"].get("towerModel")), None)), None),
                # MoabShoveZoneModel (Heli x-x-3+): MOAB-class bloons within `range` of the Heli move
                # at most this fraction of their speed (negative: pushed back). FilterOutTagModel
                # leaves ZOMGs out ("zomg": null), FilterInvisibleModel camo ones.
                "moab_shove": next(({"range": b["f"].get("range", 0.0), "moab": b["f"].get("moabPushSpeedScaleCap", 1.0),
                                     "bfb": b["f"].get("bfbPushSpeedScaleCap", 0.0),
                                     "zomg": None if any(x and x["type"] == "FilterOutTagModel" and x["f"].get("tag") == "Zomg"
                                                         for x in items(b["f"].get("filters"))) else b["f"].get("zomgPushSpeedScaleCap", 1.0),
                                     # MoabShoveMutator.Mutate (@0x18121ff50): Zomg and Ddt by baseId take
                                     # zomgPushSpeedScaleCap whatever the filters.
                                     "zomg_cap": b["f"].get("zomgPushSpeedScaleCap", 1.0),
                                     "camo": not any(x and x["type"] == "FilterInvisibleModel" and x["f"].get("isActive", False)
                                                     for x in items(b["f"].get("filters")))}
                                    for b in items(f["behaviors"]) if b and b["type"] == "MoabShoveZoneModel"), None),
                # SwitchTargetSupplierOnUpgradeModel: buying this tier sets the target mode.
                "switch_target": next((b["f"].get("targetSupplierName") for b in items(f["behaviors"])
                                       if b and b["type"] == "SwitchTargetSupplierOnUpgradeModel"), None),
                # TowerModel.towerSelectionMenuThemeId: the upgrade panel's theme (Camo, MonkeySub...).
                "tsm_theme": f.get("towerSelectionMenuThemeId") or "Default",
                # TowerModel.portrait: the upgrade panel's portrait (TSMThemeDefault.TowerInfoChanged).
                "portrait": sprite_ref(f.get("portrait")),
                # TowerModel.instaIcon: the Insta Monkey collection's icon (InstaTowerDisplay.Init
                # @0x180bdea20 loads GetTower(id, a, b, c).instaIcon).
                "insta_icon": sprite_ref(f.get("instaIcon")),
                "sounds": {"place": behavior_sounds(items(f["behaviors"]), "CreateSoundOnTowerPlaceModel", ["sound1", "sound2"]),
                           "upgrade": behavior_sounds(items(f["behaviors"]), "CreateSoundOnUpgradeModel", ["sound"]),
                           "sell": behavior_sounds(items(f["behaviors"]), "CreateSoundOnSellModel", ["sound"]),
                           # Hero voice lines: CreateSoundOnTowerPlace.heroSound*, CreateSoundOnUpgrade
                           # sound1-8 (PlayHeroUpgradeSound: Random.Range(0, 8)), CreateSoundOnSelected,
                           # CreateSoundOnBloonLeak, CreateSoundOnBloonDestroyed (Moabs) and
                           # CreateSoundOnBloonEnterTrack (a warning per MOAB class).
                           # CreateSoundOnAttached (the tier's own upgrade fanfare: Sun God, Tech
                           # Terror, Dark Knight) and CreateSoundOnEndOfRound (Rare Quincy figure).
                           "attached": behavior_sounds(items(f["behaviors"]), "CreateSoundOnAttachedModel", ["sound"]),
                           "round_end": behavior_sounds(items(f["behaviors"]), "CreateSoundOnEndOfRoundModel", ["sound"]),
                           "hero_place": behavior_sounds(items(f["behaviors"]), "CreateSoundOnTowerPlaceModel", ["heroSound1", "heroSound2"]),
                           "hero_upgrade": [next(iter(sounds(b, [k])), "") for b in items(f["behaviors"])
                                            if b and b["type"] == "CreateSoundOnUpgradeModel" for k in [f"sound{i}" for i in range(1, 9)]],
                           "select": behavior_sounds(items(f["behaviors"]), "CreateSoundOnSelectedModel", [f"sound{i}" for i in range(1, 7)]),
                           "select_alt": behavior_sounds(items(f["behaviors"]), "CreateSoundOnSelectedModel", ["altSound1", "altSound2"]),
                           "leak": behavior_sounds(items(f["behaviors"]), "CreateSoundOnBloonLeakModel", ["sound1", "sound2"]),
                           "moab_pop": behavior_sounds(items(f["behaviors"]), "CreateSoundOnBloonDestroyedModel", ["sound1", "sound2"]),
                           "enter": {k[:-5]: v[0] for b in items(f["behaviors"]) if b and b["type"] == "CreateSoundOnBloonEnterTrackModel"
                                     for k in ("moabSound", "bfbSound", "zomgSound", "ddtSound", "badSound") for v in [sounds(b, [k])] if v}}}

    sub_cache, sub_busy = {}, set()

    def drone_spec(dsf, tobj):
        """DroneSupportModel (Etienne's drones) and its drone's DroneIdleModel / PursuitSettingCustomModel:
        DroneSupport.SpawnDrones (VERIFIED-DECOMP @0x180d1f750) places each at spawnMarkerStarts[count %
        n] turned by Etienne's rotation, a custom move to spawnMarkerEnds; DroneIdle (Process @0x180d1dfd0,
        IdleMove @0x180d1d670) repositions it; PursuitSettingCustom keeps it in Etienne's range."""
        fr = lambda v: int(round((v or 0.0) * 60))
        xs = [v for v in (deref(dsf.get("spawnMarkerStartsX")) or []) if isinstance(v, (int, float))]
        ys = [v for v in (deref(dsf.get("spawnMarkerStartsY")) or []) if isinstance(v, (int, float))]
        ex = [v for v in (deref(dsf.get("spawnMarkerEndsX")) or []) if isinstance(v, (int, float))]
        ey = [v for v in (deref(dsf.get("spawnMarkerEndsY")) or []) if isinstance(v, (int, float))]
        out = {"starts": [[a, b] for a, b in zip(xs, ys)], "ends": [[a, b] for a, b in zip(ex, ey)],
               "delay_frames": fr(dsf.get("spawnDelay")), "ignore_frames": fr(dsf.get("ignoreTargetingTime")),
               "out_frames": 0, "idle_min": 0, "idle_max": 0, "pursuit_distance": 0.0, "in_parent": False, "parent_close": False}
        for b in items((tobj or {"f": {}})["f"].get("behaviors")):
            if b and b["type"] == "DroneIdleModel":
                out.update({"out_frames": fr(b["f"].get("outOfRangeRepositionTime")), "idle_min": fr(b["f"].get("idleRepositionTimeMin")),
                            "idle_max": fr(b["f"].get("idleRepositionTimeMax"))})
            if b and b["type"] in ("AttackAirUnitModel", "AttackModel"):
                for x in items(b["f"].get("behaviors")):
                    if x and x["type"] == "PursuitSettingCustomModel":
                        out.update({"pursuit_distance": x["f"].get("pursuitDistance", 0.0), "in_parent": bool(x["f"].get("mustBeInRangeOfParent")),
                                    "parent_close": bool(x["f"].get("useParentForClose"))})
        return out

    def sub_tower(tobj, display):
        """A sub-tower spawned by a projectile: its tier data, lifespan and display prefab."""
        if not tobj or tobj.get("type") != "TowerModel":
            return None
        key = (tobj["i"], display)
        if key in sub_cache:
            return sub_cache[key]
        if tobj["i"] in sub_busy:
            return None
        sub_busy.add(tobj["i"])
        f = tobj["f"]
        bs = [b for b in items(f["behaviors"]) if b]
        expire = next((b["f"].get("lifespan", 0.0) for b in bs if b["type"] == "TowerExpireModel"), 0.0)
        round_end = any(b["f"].get("expireOnRoundComplete") for b in bs if b["type"] == "TowerExpireModel")
        foot = next((b["f"] for b in bs if b["type"] == "CircleFootprintModel"), {})
        for b in bs:
            if b["type"] == "LinkProjectileRadiusToTowerRangeModel" and isinstance(b["f"].get("projectileModel"), dict):
                radius_link[b["f"]["projectileModel"]["$ref"]] = f.get("range", 0.0) + b["f"].get("projectileRadiusOffset", 0.0)
        # CreateProjectileOnTowerDestroyModel (VERIFIED-DISASM OnExpire @0xd15050, CreateProjectile
        # @0xd14910): on expiry (all conditions true) the emission fires projectileModel at the
        # tower; useTowerRotation gives each the tower's rotation.
        on_destroy = [{"projectile": projectile(deref(b["f"]["projectileModel"]), 1),
                       "emission": emission(deref(b["f"].get("emissionModel"))),
                       "use_rot": bool(b["f"].get("useTowerRotation"))}
                      for b in bs if b["type"] == "CreateProjectileOnTowerDestroyModel" and deref(b["f"].get("projectileModel"))
                      and not items(b["f"].get("conditions"))]
        # The tower display is the stand (SentryGunLegs); the attack's DisplayModel the turret.
        turret = next((x["f"].get("display") for b in bs if b["type"] == "AttackModel"
                       for x in items(b["f"].get("behaviors")) if x and x.get("type") == "DisplayModel"), None)
        rounds = next((b["f"].get("rounds", 0) for b in bs if b["type"] == "TowerExpireModel"), 0)
        spec = {"name": f["_name"], "tier": tier(tobj), "lifespan": expire, "round_end": round_end, "rounds": rounds, "radius": foot.get("radius", f.get("radius", 0.0)),
                # Map.OverlapsOtherEntity: the TowerModel's radius and footprint.
                "place_radius": f.get("radius", 0.0), "foot": footprint(f),
                "areas": [a for a in (deref(f.get("areaTypes")) or []) if isinstance(a, int)],
                "base": prefab_name(f.get("display")), "model": prefab_name(turret or display),
                "credit_parent": any(b["type"] == "CreditPopsToParentTowerModel" for b in bs),
                # ParagonSacrificeBonusModel.bonus (+0x28; Geraldo's Paragon Power Totem: 2000):
                # ParagonTower.StartSacrifice (VERIFIED-DISASM @0x180d54a50) takes every tower with
                # it into the next Paragon bought, adding this uncapped (CombineInvestments).
                "paragon_bonus": next((b["f"].get("bonus", 0.0) for b in bs if b["type"] == "ParagonSacrificeBonusModel"), 0.0),
                "id": f.get("baseId") or f["_name"],
                "with_parent": any(b["type"] == "TowerExpireOnParentDestroyedModel" for b in bs),
                # A TowerExpire behaviour at all (TechBotLink.IsBanned @0x181196440 skips such towers).
                "expires": any(b["type"] == "TowerExpireModel" for b in bs),
                # BeastHandlerPetModel.canMove (+0x34: its TSM move button) and rotateWhenMoved (+0x35:
                # BeastHandlerLeash.ApplyCustomInputData @0x180cfa7d0 turns it to the new point).
                "can_move": any(b["type"] == "BeastHandlerPetModel" and b["f"].get("canMove") for b in bs),
                "rotate_moved": any(b["type"] == "BeastHandlerPetModel" and b["f"].get("rotateWhenMoved") for b in bs),
                # BeastHandlerPetModel's merge numbers (ContributionMutator.Mutate @0x181208b50).
                "power": next((pet_power(b["f"]) for b in bs if b["type"] == "BeastHandlerPetModel"), None),
                "on_destroy": on_destroy,
                # TowerModel.ignoreTowerForSelection: Phoenixes can't be clicked; Sentries can.
                "selectable": not f.get("ignoreTowerForSelection", False),
                # TowerModel.dontAddMutatorsFromParent: AddMutatorIncludeSubTowers skips it.
                "no_parent_mutators": bool(f.get("dontAddMutatorsFromParent")),
                # TowerModel.isSubTower (+0x100): TowerBehaviorBuff queries skip it.
                "is_sub": bool(f.get("isSubTower")),
                # CreateEffectOnPlaceModel / CreateEffectOnExpireModel (mini Sun Avatar): (effect, scale).
                "place_fx": next(([prefab_name((deref(b["f"].get("effectModel")) or {}).get("f", {}).get("assetId")),
                                   (deref(b["f"].get("effectModel")) or {}).get("f", {}).get("scale", 0.0)]
                                  for b in bs if b["type"] == "CreateEffectOnPlaceModel"), None),
                "expire_fx": next(([prefab_name((deref(b["f"].get("effectModel")) or {}).get("f", {}).get("assetId")),
                                    (deref(b["f"].get("effectModel")) or {}).get("f", {}).get("scale", 0.0)]
                                   for b in bs if b["type"].endswith("CreateEffectOnExpireModel")), None),
                # CreateEffectOnAirUnitDestroyModel (drones, the Gyrfalcon): an effect where its air unit
                # goes. Display only.
                "air_destroy_fx": next((prefab_name((deref(b["f"].get("effectModel")) or {"f": {}})["f"].get("assetId"))
                                        for b in bs if b["type"] == "CreateEffectOnAirUnitDestroyModel"), None),
                # OrbitingTowerModel (Adora's Ball of Light, Dark Phoenix): circles its parent.
                "orbit_tower": next(({"radius": b["f"].get("radius", 0.0), "rate": b["f"].get("rotationDegreesPerFrame", 0.0), "offset": b["f"].get("offset", 0.0)}
                                     for b in bs if b["type"] == "OrbitingTowerModel"), None),
                # PathMovementFromScreenCenterModel (Phoenix): circles the screen centre at `speed`,
                # radius from its attack's PathMovementFromScreenCenterPatternModel.
                "circle": next(({"speed": b["f"].get("speed", 0.0),
                                 "radius": next((x["f"].get("radius", 0.0) for a in bs if a["type"] == "AttackModel"
                                                 for x in items(a["f"].get("behaviors"))
                                                 if x and x["type"] == "PathMovementFromScreenCenterPatternModel"), 0.0)}
                                for b in bs if b["type"] == "PathMovementFromScreenCenterModel"), None)}
        sub_busy.discard(tobj["i"])
        sub_cache[key] = spec
        return spec

    present_towers = {r["f"]["_name"] for r in objs.values() if r["type"] == "TowerModel"}

    def tower(name):
        t = next(r for r in objs.values() if r["type"] == "TowerModel" and r["f"]["_name"] == name)
        f = t["f"]
        weapon = next((w for b in items(f["behaviors"]) if b and b["type"] == "AttackModel"
                       for w in items(b["f"]["weapons"]) if w), None)
        # Support towers (Village) have no weapon: a stand-in so the shop entry still loads.
        weapon = weapon or {"f": {"rate": 0.0}, "i": None}
        proj = deref(weapon["f"].get("projectile")) or {"f": {"pierce": 0.0, "radius": 0.0, "behaviors": None}, "i": None}
        pb = {b["type"]: b["f"] for b in items(proj["f"]["behaviors"]) if b}
        return {
            "name": name, "cost": f["cost"], "range": f["range"], "radius": f["radius"], "foot": footprint(f),
            "global": f.get("isGlobalRange", False),
            "areas": [a for a in (deref(f.get("areaTypes")) or []) if isinstance(a, int)],
            "icon": f["icon"].split("[")[-1].rstrip("]") if "[" in f["icon"] else name + "Icon",
            "rate": weapon["f"]["rate"],
            "projectile": {
                "pierce": proj["f"]["pierce"], "radius": proj["f"]["radius"],
                "damage": pb.get("DamageModel", {}).get("damage"),
                "speed": pb.get("TravelStraitModel", {}).get("speed"),
                "lifespan": pb.get("TravelStraitModel", {}).get("lifespan"),
            },
            "sources": {"tower": t["i"], "weapon": weapon["i"], "projectile": proj["i"]},
            # CreateEffectOnPlaceModel: the effect played where it's placed (PlacementEffect,
            # HeroPlacementEffect...) and its EffectModel.scale.
            "place_fx": next(([prefab_name(e["f"].get("assetId")), e["f"].get("scale", 0.0)]
                              for b in items(f["behaviors"]) if b and b["type"] == "CreateEffectOnPlaceModel"
                              for e in [deref(b["f"].get("effectModel"))] if e), None),
        }

    def hero_unlock(name, tiers):
        """A hero is placed at level 1 and raised to its level in one Hero.UpgradeToLevel (the
        recorder's herolevel line, SimRecorder): what the level-1 model has is made first, what the
        jump adds after it, in behaviour order; so the game's weapon list goes level-1 attacks /
        abilities, then the others (recordings corvus_l03_r20: Haunt (level 1) before Soul Harvest;
        obyn_l20_r80: Brambles and Wall of Trees before the Totem attack, all added by the jump).
        `unlock`: 1 for those in the level-1 model, else 2 (3 with EmpoweredHeroes, below)."""
        if name not in HERO_IDS:
            return tiers
        # (Monkey Knowledge's EmpoweredHeroes, HeroXpInjection.OnTowerCreated @0x180e71a90: a placed
        # hero is raised by `levels` at once, so the model it starts from is that level's; recording
        # psi_l10_mk, Psychic Blast (level 3) listed before the second attack.)
        gm = next((o for o in objs.values() if o["type"] == "GameModel"), None)
        inj = next((x.get("levels", 0) for x in ((gm or {"f": {}})["f"].get("mkSim") or []) if x.get("type") == "HeroXpInjectionModModel"), 0)
        # So with it there are three groups: the level-1 model's, what the injection's jump adds,
        # what the recorder's jump adds (recording corvus_l20_mk: Haunt (level 1), Soul Harvest
        # (level 3, the injection), then Ancestral Might / Dark Ritual / Malevolence).
        lowest = tiers.get("100") or tiers[min(tiers, key=lambda k: int(k))]
        start = tiers.get(str((1 + int(inj or 0)) * 100)) or lowest
        groups = [lowest, start] if inj else [lowest]
        def unlock(key, field):
            for i, g in enumerate(groups):
                if key in {x.get(field) for x in g.get("attacks" if field == "model_name" else "abilities", []) or []}:
                    return i + 1
            return len(groups) + 1
        for t in tiers.values():
            for a in t.get("attacks", []):
                a["unlock"] = unlock(a.get("model_name"), "model_name")
            for b in t.get("abilities", []) or []:
                b["unlock"] = unlock(b.get("name"), "name")
        return tiers

    def tower_tiers(name):
        # Only "<name>" and "<name>-xyz": other models share the baseId (TransformedMonkey).
        sep = " " if name in HERO_IDS else "-"
        models = [r for r in objs.values() if r["type"] == "TowerModel" and r["f"]["baseId"] == name
                  and (r["f"]["_name"] == name or r["f"]["_name"].startswith(name + sep))
                  and "Paragon" not in r["f"]["_name"]]
        names = {u["f"]["upgrade"] for r in models for u in items(r["f"].get("upgrades")) if u}
        hero = None
        if name in HERO_IDS:
            # HeroModel (xpScale) and the level UpgradeModels' xpCost: Hero.CheckForLevelUp levels up
            # while xp >= next.xpCost, subtracting it (research: Hero.AddXp / CheckForLevelUp).
            base = next(r for r in models if r["f"]["_name"] == name)
            hm = next((b["f"] for b in items(base["f"]["behaviors"]) if b and b["type"] == "HeroModel"), {})
            ups = sorted((r["f"] for r in objs.values() if r["type"] == "UpgradeModel" and r["f"]["_name"] in names),
                         key=lambda u: u["tier"])
            hero = {"xp_scale": hm.get("xpScale", 1.0), "cost_per_xp": hm.get("costPerXpToLevel", 1.0),
                    "levels": [{"level": u["tier"] + 1, "name": u["_name"], "xp": u["xpCost"]} for u in ups]}
            # TransformTowerXpModel behaviours (Monkey Knowledge's TowerXpModModel: Monkey Education,
            # Self Taught Heroes), in behaviour order: Tower.TransformXp (@0x180c17c40) runs each,
            # xp x multiplier + xp (TransformTowerXp.TransformXp @0x180dbd130).
            xt = [b["f"].get("multiplier", 0.0) for b in items(base["f"]["behaviors"]) if b and b["type"] == "TransformTowerXpModel"]
            if xt:
                hero["xp_transform"] = xt
        # The Paragon (TowerModel isParagon) and its UpgradeModel "<name> Paragon".
        pt = next((r for r in objs.values() if r["type"] == "TowerModel" and r["f"]["baseId"] == name and r["f"].get("isParagon")), None)
        pu = next((r["f"] for r in objs.values() if r["type"] == "UpgradeModel" and r["f"]["_name"] == name + " Paragon"), None)
        # ParagonTowerModel.displayDegreePaths: the attack display drawn on the tower display
        # (Lvl1..Lvl5 by display degree; the first is used).
        ptm = next((b["f"] for b in items(pt["f"]["behaviors"]) if b and b["type"] == "ParagonTowerModel"), {}) if pt else {}
        dpaths = [(x["f"].get("assetPath") if isinstance(x, dict) and "f" in x else None) for x in items(ptm.get("displayDegreePaths"))]
        top = prefab_name(dpaths[0]) if dpaths and dpaths[0] and ptm.get("changeAttackDisplay") else None
        tops = [prefab_name(g) for g in dpaths if g] if ptm.get("changeAttackDisplay") else []
        # Without changeAttackDisplay the degree displays are the tower's own.
        bases = [prefab_name(g) for g in dpaths if g] if not ptm.get("changeAttackDisplay") else []
        paragon = ({"tier": tier(pt), "cost": pu["cost"], "name": pu["_name"], "display": prefab_name(pt["f"].get("display")), "top": top,
                    "tops": tops, "bases": bases, "levels": len(dpaths),
                    # ParagonAssetSwapModel: [displayToSwap, newDisplay, displayDegree, applyToAllAbove]
                    # (prefab names); ParagonAssetSwapPerDegreeModel: a display's name per display
                    # degree (the first is the one swapped). Display only.
                    "swaps": [[prefab_name(b["f"].get("displayToSwap")), prefab_name(b["f"].get("newDisplay")),
                               b["f"].get("displayDegree", 0), bool(b["f"].get("applyToAllAbove"))]
                              for b in items(pt["f"]["behaviors"]) if b and b["type"] == "ParagonAssetSwapModel"
                              and prefab_name(b["f"].get("displayToSwap")) and prefab_name(b["f"].get("newDisplay"))] if pt else [],
                    "per_degree": [[prefab_name(g) or "" for g in (deref(b["f"].get("displayDegrees")) or []) if isinstance(g, str)]
                                   for b in items(pt["f"]["behaviors"]) if b and b["type"] == "ParagonAssetSwapPerDegreeModel"] if pt else [],
                    "base_display": pt["f"].get("display"),
                    # TowerModel.portrait: the upgrade panel's portrait (file names vary:
                    # "ParagonMagusPerfectus", "Paragon - MasterBuilder", "SpikeFactoryParagon").
                    "portrait": sprite_ref(pt["f"].get("portrait")),
                    # UpgradeModel.icon: its icon in the upgrade panel.
                    "icon": sprite_ref(pu.get("icon")),
                    # ParagonTowerModel.endAnimationState: ParagonTower.Finish sets the tower's and its
                    # attack displays' animation state to it when the sacrifice ends (-1: none).
                    "end_anim": ptm.get("endAnimationState", -1),
                    # The purchase's effects (ParagonTower.StartSacrifice / Process /
                    # MakeNewInvestmentEffect / Finish): one investment effect per sacrificed tower
                    # (the Tier5 one for tier-5 towers), flown to the Paragon and shrunk, the
                    # Paragon's own effect during the sacrifice and at its end, and the degree text.
                    "sacrifice": {
                        **{k: (lambda em: [prefab_name(em["f"].get("assetId")), em["f"].get("scale", 1.0) or 1.0]
                                       if em and prefab_name(em["f"].get("assetId")) else None)(deref(ptm.get(f)))
                           for k, f in (("invest", "investmentEffectModel"), ("invest_t5", "investmentEffectTier5Model"),
                                        ("during", "effectDuringModel"), ("end", "endEffectModel"))},
                        **{k: ptm.get(k) for k in ("effectMinScale", "effectMaxScale", "investStartScale", "investEndScale",
                                                   "effectsStartMovingAt", "effectsDontStartMovingAt",
                                                   "investmentEffectHeight", "investmentEffectDestYOffset",
                                                   "degreeTextEffectId", "degreeTextEffectLifespan",
                                                   "effectScaleDownTime", "investmentEffectExponent")},
                        # CreateDegreeText's effect (degreeTextEffectId, a PrefabReference: the
                        # degree in its text node) and degreeTextEffectLifespan.
                        "degree_text": [n, ptm.get("degreeTextEffectLifespan", 0.0)] if (n := prefab_name(ptm.get("degreeTextEffectId"))) else None,
                        # Every numeric field as serialized (their names don't all match the
                        # runtime layout: the 1.5 s move time is stored as effectsStartMovingAtFrame).
                        "raw": {k: v for k, v in ptm.items() if isinstance(v, (int, float)) and not isinstance(v, bool)},
                    },
                    # ParagonTowerModel.inactiveDurationFrames: attacks paused while the sacrifice plays.
                    "inactive_frames": int(round(ptm.get("inactiveDuration", 0.0) * 60))}
                   if pt and pu else None)
        return {
            "hero": hero,
            "paragon": paragon,
            "tiers": hero_unlock(name, {"".join(str(x) for x in items(r["f"]["tiers"])): tier(r) for r in models}),
            # mk_cost: Monkey Knowledge's UpgradeCostModModel steps [percentageReduced, amountReduced]
            # (mk_mutate.py): on the unscaled cost, cost - (int)(cost x p) - a each, and the cut taken off
            # the difficulty-scaled price (the game's mk dump, Hard: Artillery Battery 6500 -> 7020 - 600,
            # Flying Fortress 90000 -> 97200 - 9000).
            "upgrades": sorted([{"name": r["f"]["_name"], "cost": r["f"]["cost"], "path": r["f"]["path"], "tier": r["f"]["tier"],
                                 **({"mk_cost": r["f"]["mkCost"]} if r["f"].get("mkCost") else {})}
                                for r in objs.values() if r["type"] in ("UpgradeModel", "PowerProUpgradeModel") and r["f"]["_name"] in names],
                               key=lambda u: (u["path"], u["tier"])),
        }

    gm = objs[root_idx]
    assert gm["type"] == "GameModel", gm["type"]
    # ParagonDegreeDataModel (GameModel.paragonDegreeDataModel): power thresholds per degree and
    # the per-degree stat steps (research: ParagonTower.GetTowerInvestment / CombineInvestments /
    # GetDegreeFromInvestment / GetDegreeMutator, PowerDegreeMutator.MutateTower).
    # GameModel.buffIndicatorModels: BuffIndicatorUi.Awake (@0x180a412f0) makes one icon per entry
    # under buffsUi in this order (allBuffIcons, keyed by BuffIndicatorModel.FullName = iconName +
    # buffName, @0x181118700); UpdatePlacedTowerBuffs (@0x180a43b60) only shows the ones a tower's
    # activeBuffs name, so they sit in this order and one with no entry isn't shown.
    buff_order = [str(deref(b["f"].get("iconName")) or "") + str(deref(b["f"].get("buffName")) or "")
                  for b in items(gm["f"].get("buffIndicatorModels")) if b]
    pdm = deref(gm["f"].get("paragonDegreeDataModel"))
    paragon_degree = None
    if pdm:
        pf = pdm["f"]
        paragon_degree = {k: pf.get(k) for k in ("attackCooldownReductionX", "piercePercentPerDegree", "pierceIncreasePerDegree",
                                               "damagePercentPerDegree", "damageIncreasePerDegree", "damageIncreaseForDegrees",
                                               "degreeCount", "maxPowerFromPops", "maxPowerFromMoneySpent", "maxPowerFromNonTier5Count",
                                               "maxPowerFromTier5Count", "popsOverX", "moneySpentOverX", "nonTier5TowersMultByX",
                                               "tier5TowersMultByX", "cashEarnedContributionModifier")}
        paragon_degree["requirements"] = [v for v in items(pf.get("powerDegreeRequirements")) if isinstance(v, (int, float))]             or [v for v in (deref(pf.get("powerDegreeRequirements")) or []) if isinstance(v, (int, float))]
    medium = {m["class"]: m for m in json.load(open(os.path.join(root, "data", "modes.json")))["Medium"]}
    round_set = json.load(open(os.path.join(root, "data", "round_sets.json")))["DefaultRoundSet"]
    rounds = round_set["rounds"]
    displays = json.load(open(os.path.join(root, "bloon_displays", "displays.json")))
    for bid, b in bloons.items():
        layers = displays.get(bid)
        if layers:
            b["display"] = [{"png": "bloon_displays/" + l["png"], "w": l["w"], "h": l["h"],
                             "offset": l["offset"], "trim": l.get("trim", [0.0, 0.0])} for l in layers]
    game_map = json.load(open(os.path.join(root, "maps", map_key, "map.json")))

    # Tower shop (ShopTowerDetailsModel order; towerCount 0 = not in the standard shop), with the
    # default hero (HeroDetailsModel towerIndex 0) first like the in-game shop.
    def shop_entry(tid, hero):
        t = next(r for r in objs.values() if r["type"] == "TowerModel" and r["f"]["_name"] == tid)
        icon = t["f"].get("icon") or ""
        return {"id": tid, "cost": t["f"]["cost"], "set": t["f"].get("towerSet", 1), "hero": hero,
                "icon": icon.split("[")[-1].rstrip("]") if "[" in icon else None}
    heroes = sorted((r["f"] for r in objs.values() if r["type"] == "HeroDetailsModel"), key=lambda f: f["towerIndex"])
    shop = [shop_entry(heroes[0]["towerId"], True)] if heroes else []
    shop += [shop_entry(f["towerId"], False) for f in sorted(
        (r["f"] for r in objs.values() if r["type"] == "ShopTowerDetailsModel" and r["f"]["towerCount"] != 0),
        key=lambda f: f["towerIndex"])]
    # Difficulties (data/modes.json: each mode's ModModels). "Clicks" is CHIMPS. Defaults where a
    # mode has no such mod: $650, 150 lives, 70% sell, x1 cost and speed, rounds 1..all, $100 +
    # round per round (CHIMPS: no round bonus).
    modes = {}
    all_modes = json.load(open(os.path.join(root, "data", "modes.json")))
    # The mode-select screen's choices per difficulty (ModeSelectScreen); a game's mods are the
    # difficulty's, then the sub-mode's on top.
    choices = {"Easy": ["PrimaryOnly", "Deflation", "Sandbox"],
               "Medium": ["MilitaryOnly", "Apopalypse", "Reverse", "Sandbox"],
               "Hard": ["MagicOnly", "DoubleMoabHealth", "HalfCash", "AlternateBloonsRounds", "Impoppable", "Clicks", "Sandbox"]}
    combos = [(d, None) for d in choices] + [(d, sub) for d, subs in choices.items() for sub in subs]
    for diff, sub in combos:
        if sub is None:
            mname, mods, sources = diff, all_modes[diff], [all_modes[diff]]
        else:
            # Impoppable / CHIMPS keep their names; other sub-modes are "<Difficulty> <Mode>".
            mname = sub if sub in ("Impoppable", "Clicks") else f"{diff} {sub}"
            extra = all_modes[sub]
            # HYPOTHESIS H-MODE-2: the difficulty's mods apply first and the mode's on top.
            # GlobalCostModModel.Mutate adds (mult - 1) x cost, so cost multipliers add up
            # (Hard 1.08 + Impoppable 1.12 -> 1.2); LockTowerSet mods add up; other mods replace.
            stack = {"GlobalCostModModel", "LockTowerSetModModel", "LockTowerModModel"}
            sources = [all_modes[diff], extra]
            keep = {y["class"] for y in extra} - stack
            mods = [x for x in all_modes[diff] if x["class"] not in keep] + extra
        cost_mult = 1.0 + sum(x["multiplier"] - 1.0 for src in sources for x in src if x["class"] == "GlobalCostModModel")
        m = {x["class"]: x for x in mods}
        g = lambda c, k, d: m.get(c, {}).get(k, d)
        # StartingCashModModel: changeBase replaces the cash (0 keeps it), then x multiplier (0:
        # unchanged) + addition, in mod order (Half Cash: 650 -> 325).
        cash = 650.0
        for x in mods:
            if x["class"] == "StartingCashModModel":
                cash = x["changeBase"] or cash
                cash = cash * (x["multiplier"] or 1.0) + x.get("addition", 0.0)
        lives = 150.0
        for x in mods:
            if x["class"] == "StartingHealthModModel":
                lives = x["addition"] if not x["multiplier"] else lives * x["multiplier"] + x["addition"]
        all_cash = 1.0
        for x in mods:
            if x["class"] == "ModifyAllCashModModel":
                all_cash *= x["multiplier"]
        moab_hp = 1.0
        for x in mods:
            if x["class"] == "BloonHealthModel" and x.get("bloonTag") == "Moabs":
                moab_hp *= x["healthMod"]
        modes["CHIMPS" if mname == "Clicks" else mname] = {
            "difficulty": diff, "sub": sub,
            "locked_sets": [x["towerSetToLock"] for x in mods if x["class"] == "LockTowerSetModModel"],
            "cash_mult": all_cash, "moab_health": moab_hp,
            "round_set": g("RoundSetModModel", "roundsetName", None),
            "reverse": "ReverseModel" in m, "sandbox": sub == "Sandbox", "apopalypse": sub == "Apopalypse",
            "deflation": "DeflationModel" in m,
            "cash": cash,
            # GameModel.CalcStartingCash (VERIFIED-DECOMP): (last changeBase or the base) + every
            # addition, then x each multiplier (not 0 / 1): Monkey Knowledge's MoreCash addition is
            # scaled by these (Half Cash: (650 + 200) x 0.5).
            "cash_start_mult": float(__import__("math").prod(x["multiplier"] for x in mods if x["class"] == "StartingCashModModel" and x["multiplier"] not in (0.0, 1.0))),
            # RemoveManaShieldModModel (Impoppable): no Monkey Knowledge shield.
            "no_mana_shield": "RemoveManaShieldModModel" in m,
            "lives": g("MaxHealthModModel", "set", None) or lives,
            "sell": g("SellMultiplierModModel", "addition", 0.7),
            "cost_mult": cost_mult,
            "speed_mult": g("GlobalSpeedModModel", "multiplier", 1.0), "speed_add": g("GlobalSpeedModModel", "addition", 0.0),
            "start_round": g("StartingRoundModModel", "round", 1), "end_round": g("EndRoundModModel", "round", len(rounds)),
            # (CHIMPS keeps Hard's BonusCashPerRoundModModel: ChimpsModModel.Mutate strips tower
            # income only; recording village_003 pays $130 after round 30.)
            "bonus": [g("BonusCashPerRoundModModel", "baseCash", 100.0), g("BonusCashPerRoundModModel", "roundMultiple", 1.0)],
            "locked": [x["towerToLock"] for x in mods if x["class"] == "LockTowerModModel"],
            "no_sell": "DisableSellTowerModModel" in m,
            # SetHealthForBloonModModel (Easy: round 40's MOAB at 2/3 health).
            "health": [{"round": x["round"], "bloon": x["bloonId"], "mult": x["healthMultiplier"]}
                       for x in mods if x["class"] == "SetHealthForBloonModModel"],
        }
    def geraldo_items():
        """GeraldoItemModel (Geraldo's shop): stock, unlock level, price, and what using the
        item does: place a tower (towerId, swapped for GeraldoUpgradeTowerModel's at a level),
        put a projectile on the track (GeraldoCreateProjectileModel, with level upgrades), or a
        tower / player effect (the *BehaviorModel parameters)."""
        towers_by_name = {r["f"]["_name"]: r for r in objs.values() if r["type"] == "TowerModel"}
        out = []
        for r in objs.values():
            if r["type"] != "GeraldoItemModel":
                continue
            f = r["f"]
            item = {"name": f["_name"], "loc": f.get("locsId") or f["_name"], "cost": f.get("cost", 0),
                    "start": f.get("startingQuantity", 0), "max": f.get("maxQuantity", 0),
                    "every": f.get("roundsToReplenish", 1), "amount": f.get("amountToReplenish", 1),
                    "unlock": f.get("levelUnlockedAt", 0), "only_if_none": bool(f.get("onlyReplenishIfNonePlaced")),
                    "banned": [x.strip() for x in (f.get("bannedForModes") or "").split(",") if x.strip()],
                    "block_if_placed": f.get("blockPurchaseIfTowerPlaced") or "",
                    "kind": "self", "towers": [], "projectiles": [], "params": {}}
            if f.get("towerId") and f["towerId"] in towers_by_name:
                item["kind"] = "tower"
                sp = sub_tower(towers_by_name[f["towerId"]], None)
                if sp:
                    item["towers"].append([0, sp])
            for b in items(f.get("behaviorModels")):
                if not b:
                    continue
                bf = b["f"]
                if b["type"] == "GeraldoUpgradeTowerModel" and bf.get("towerId") in towers_by_name:
                    sp = sub_tower(towers_by_name[bf["towerId"]], None)
                    if sp:
                        item["towers"].append([bf.get("level", 0), sp])
                elif b["type"] == "GeraldoCreateProjectileModel" and deref(bf.get("projectileModel")):
                    item["kind"] = "track"
                    item["projectiles"].append([0, projectile(deref(bf["projectileModel"]))])
                    levels = [v for v in (deref(bf.get("projectileModelUpgradeAtLevels")) or []) if isinstance(v, int)]
                    for lv, pm in zip(levels, items(bf.get("projectileModelUpgrades"))):
                        if pm:
                            item["projectiles"].append([lv, projectile(pm)])
                    item["params"]["random_rotation"] = bool(bf.get("randomRotation"))
                elif b["type"] in ("JarOfPicklesBehaviorModel", "SharpeningStoneBehaviorModel", "SeeInvisibilityPotionBehaviorModel",
                                   "FertilizerBehaviorModel", "BottleHotSauceBehaviorModel", "PetRabbitBehaviorModel",
                                   "GeraldoChangeTowerBehaviorModel"):
                    item["kind"] = {"JarOfPicklesBehaviorModel": "pickles", "SharpeningStoneBehaviorModel": "stone",
                                    "SeeInvisibilityPotionBehaviorModel": "potion", "FertilizerBehaviorModel": "fertilizer",
                                    "BottleHotSauceBehaviorModel": "sauce", "PetRabbitBehaviorModel": "rabbit",
                                    "GeraldoChangeTowerBehaviorModel": "cape"}[b["type"]]
                    item["params"] = {k: v for k, v in bf.items() if isinstance(v, (int, float, str, bool)) and k not in ("_name", "runtimeTypeIndex", "isTower")}
                    # The effects the item shows (particle effect names, exported by extract_all.py):
                    # buffDisplayPath on the buffed tower, effectAtTowerId once where it is used.
                    for key, out_key in (("buffDisplayPath", "buff_fx"), ("effectAtTowerId", "effect_fx")):
                        if prefab_name(bf.get(key)):
                            item["params"][out_key] = prefab_name(bf.get(key))
                    # BottleHotSauceBehavior.Activate: a fire creature orbiting the tower
                    # (HotSauceCreatureTower, its V2 from level v2At).
                    if b["type"] == "BottleHotSauceBehaviorModel":
                        for lv, nm in ((0, "HotSauceCreatureTower"), (bf.get("v2At", 0), "HotSauceCreatureTowerV2")):
                            sp = sub_tower(towers_by_name.get(nm), None)
                            if sp:
                                item["towers"].append([lv, sp])
                    # PetRabbitBehavior: a pet rabbit (petRabbitBaseTowerModel); its
                    # PetRabbitMergeModel turns mergeAmountRequired of them into a Wererabbit.
                    if b["type"] == "PetRabbitBehaviorModel" and deref(bf.get("petRabbitBaseTowerModel")):
                        base = deref(bf["petRabbitBaseTowerModel"])
                        sp = sub_tower(base, None)
                        # The rabbit itself is its PetModelSynced's display.
                        pet = next((prefab_name(m["f"].get("display")) for m in items(base["f"].get("behaviors"))
                                    if m and m["type"] == "PetModelSynced"), None)
                        if sp:
                            item["towers"].append([0, dict(sp, base=pet) if pet and not sp.get("base") else sp])
                        for m in items(base["f"].get("behaviors")):
                            if m and m["type"] == "PetRabbitMergeModel":
                                wsp = sub_tower(towers_by_name.get(m["f"].get("wererabbitTowerId")), None)
                                if wsp:
                                    item["merge"] = [m["f"].get("mergeAmountRequired", 4), wsp]
                elif b["type"] == "RejuvPotionBehaviorModel":
                    item["kind"] = "rejuv"
                    item["params"] = {"lives": bf.get("livesGained", 0)}
            # GeraldoShopInventory.GetModifiedCost (@0x180f7e770): an item whose name contains
            # "RareQuincyActionFigure" costs x IncreaseTowerWorthOverRoundsModel.GetWorthMultiplier
            # (round, the round its stock started), the model on RareQuincyActionFigureTower
            # (GeraldoShopInventory.Init's actionFigureWorthModel):
            # [bracket1/2/3PercentPerRound, bracket2Round, bracket3Round].
            if "RareQuincyActionFigure" in f["_name"]:
                fig = towers_by_name.get("RareQuincyActionFigureTower")
                for m in items(fig["f"].get("behaviors")) if fig else []:
                    if m and m["type"] == "IncreaseTowerWorthOverRoundsModel":
                        mf = m["f"]
                        item["worth"] = [mf.get("bracket1PercentPerRound", 0.0), mf.get("bracket2PercentPerRound", 0.0),
                                         mf.get("bracket3PercentPerRound", 0.0), mf.get("bracket2Round", 0),
                                         mf.get("bracket3Round", 0)]
            out.append(item)
        return out

    def power_projectiles():
        """The projectile a Power puts on the map, by Power id (as game/powers.json): the projectileModel
        of CashDropModel (a collectable with CashModel) and of the track Powers (RoadSpikesModel,
        GlueTrapModel, MoabMineModel, CamoTrapModel)."""
        game = next(o for o in objs.values() if o["type"] == "GameModel")
        res = {}
        for pw in items(game["f"].get("powers")):
            if not pw:
                continue
            pf = pw["f"]
            pid = pf.get("powerId") if pw["type"] == "PowerProModel" else pf["_name"]
            for b in items(pf.get("behaviors")):
                if b and b["type"] in ("CashDropModel", "RoadSpikesModel", "GlueTrapModel", "MoabMineModel", "CamoTrapModel"):
                    res[pid] = projectile(deref(b["f"]["projectileModel"]))
        return res

    # (Not a tower model: Unity.Towers.* authoring components on a map scene, each get_Def building
    # the model; map_projectiles() below.)
    bool_str = lambda v: v if isinstance(v, bool) or isinstance(v, int) else str(v).strip().lower() == "true"

    def scene_model(c, by, comps, depth=0):
        """An authoring component's model (get_Def), as a {"type", "f"} dict projectile() and
        emission() read. Unknown sim behaviours raise (the projectile is then not exported)."""
        k, f = c["type"].rsplit(".", 1)[-1], c["fields"]
        ref = lambda v: by.get((v or {}).get("comp"))
        if k == "Projectile":
            # Projectile.get_Def (VERIFIED-DECOMP @0x181740250): filters and behaviors are the
            # GetComponents<Filter> / <ProjectileBehavior> of its own GameObject (a sub-projectile's
            # sit on a child object: Tinkerton's missile Explosion), each one's get_Def.
            # (In m_Component order, GetComponents' order: mechanics.json nodes' "order". Ravine's
            # sword and Tinkerton's missile list TravelStrait before TrackTarget, so the first move
            # is straight; recording map_tinkerton_missile_tw rt 420.)
            on = [x for x in comps if x["go"] == c["go"] and x is not c]
            if on and any("_rank" not in x for x in on + [c]):
                raise ValueError("no component order (mechanics.json predates nodes' \"order\")")
            on.sort(key=lambda x: x.get("_rank", 0))
            beh, flt = [], []
            for x in on:
                kx = x["type"].rsplit(".", 1)[-1]
                if kx in SCENE_FILTERS:
                    flt.append(scene_model(x, by, comps, depth))
                elif kx in SCENE_BEHAVIORS:
                    m = scene_model(x, by, comps, depth)
                    if m is not None:
                        beh.append(m)
                elif kx not in SCENE_NOT_BEHAVIORS:
                    raise ValueError(f"unhandled scene projectile component {kx}")
            return {"type": "ProjectileModel", "i": None,
                    "f": {"id": f.get("id") or "", "pierce": f.get("pierce", 0.0), "maxPierce": f.get("maxPierce", 0.0),
                          "radius": f.get("radius", 0.0), "vsBlockerRadius": f.get("vsBlockerRadius", 0.0),
                          "ignoreBlockers": bool(f.get("ignoreBlockers")),
                          "usePointCollisionWithBloons": bool(f.get("usePointCollisionWithBloons")),
                          "canCollisionBeBlockedByMapLos": bool(f.get("canCollisionBeBlockedByMapLos")),
                          "dontUseCollisionChecker": bool(f.get("dontUseCollisionChecker")),
                          "checkCollisionInterval": f.get("checkCollisionInterval", 0.0),
                          "ignoreInvulnerable": bool(f.get("ignoreInvulnerable")),
                          "ignorePierceExhaustion": bool(f.get("ignorePierceExhaustion")),
                          "cantCreateSubProjectiles": bool(f.get("cantCreateSubProjectiles")),
                          "behaviors": beh, "filters": flt}}
        if k == "ProjectileFilter":
            # ProjectileFilter.get_Def (VERIFIED-DECOMP @0x181759a20): its GameObject's Filters.
            return {"type": "ProjectileFilterModel",
                    "f": {"filters": [scene_model(x, by, comps, depth) for x in comps
                                      if x["go"] == c["go"] and x["type"].rsplit(".", 1)[-1] in SCENE_FILTERS]}}
        if k == "FilterMoab":
            return {"type": "FilterMoabModel", "f": {"flip": bool(f.get("flip"))}}
        if k == "FilterAllExceptTarget":
            return {"type": "FilterAllExceptTargetModel", "f": {"cantBePaused": bool(f.get("cantBePaused"))}}
        if k == "FilterInvisible":
            # FilterInvisible.get_Def (VERIFIED-DECOMP @0x18171af10): isActive / ignoreBroadPhase
            # parsed as bools ("!" in isActive: removed and negated).
            s = str(f.get("isActive", "true"))
            act = bool_str(s.replace("!", "")) != ("!" in s)
            return {"type": "FilterInvisibleModel", "f": {"isActive": act, "ignoreBroadPhase": bool_str(f.get("ignoreBroadPhase", "false"))}}
        if k == "Damage":
            # Damage.get_Def (VERIFIED-DECOMP @0x1817381b0): immuneBloonProperties =
            # GetDamagesTypeConvertedToImmuneBloonProperties(damageType, ...) (the table of
            # BloonPropertyHelper.GetImmunitiesFromDamageType, galvanize_chain's above).
            # (A comma list ORed; ignoreImmunityForBloonTypes would take bloon types' bits off.)
            dts = [t.strip() for t in (f.get("damageType") or "Normal").split(",") if t.strip()]
            if any(t not in DAMAGE_TYPE_IMMUNE for t in dts) or str(f.get("ignoreImmunityForBloonTypes") or "false").lower() not in ("false", ""):
                raise ValueError(f"unhandled damageType {dts}")
            imm = 0
            for t in dts:
                imm |= DAMAGE_TYPE_IMMUNE[t]
            return {"type": "DamageModel", "f": {"damage": f.get("damage", 0.0), "maxDamage": f.get("maxDamage", 0.0),
                                                 "distributeToChildren": bool_str(f.get("distributeToChildren", "false")),
                                                 "overrideDistributeBlocker": bool_str(f.get("overrideDistributeBlocker", "false")),
                                                 "createPopEffect": bool(f.get("createPopEffect")),
                                                 "immuneBloonProperties": imm, "immuneBloonPropertiesOriginal": imm,
                                                 "ignoreImmunityDestroy": bool(f.get("ignoreImmunityDestroy")),
                                                 "ignoreDamageMultipliers": bool(f.get("ignoreDamageMultipliers"))}}
        if k == "Age":
            # Age.get_Def (VERIFIED-DECOMP @0x18172c430): AgeModel(lifespan, rounds, useRoundTime).
            return {"type": "AgeModel", "f": {"lifespan": f.get("lifespan", 0.0), "rounds": f.get("rounds", 0),
                                              "useRoundTime": bool(f.get("useRoundTime"))}}
        if k == "Slow":
            # Slow.get_Def (VERIFIED-DECOMP @0x18175dad0).
            return {"type": "SlowModel", "f": {"multiplier": f.get("multiplier", 0.0), "lifespan": f.get("lifespan", 0.0),
                                               "mutationId": f.get("mutationId") or "", "layers": f.get("layers", 0),
                                               "overlayType": f.get("overlayType") or "", "isUnique": bool(f.get("isUnique")),
                                               "dontRefreshDuration": bool(f.get("dontRefreshDuration")),
                                               "cascadeMutators": bool(f.get("cascadeMutators")),
                                               "removeMutatorIfNotMatching": bool(f.get("removeMutatorIfNotMatching")),
                                               "chance": f.get("chance", 0.0), "glueLevel": f.get("glueLevelOverride", 0),
                                               "matchLayersWithDamage": bool(f.get("matchLayersWithDamage")),
                                               "dontRemoveOnBloonDegrade": bool(f.get("dontRemoveOnBloonDegrade")),
                                               "checkFilterBeforeApplying": bool(f.get("checkFilterBeforeApplying")),
                                               "applyAfterDamage": bool(f.get("applyAfterDamage"))}}
        if k == "SlowModifierForTag":
            # SlowModifierForTag.get_Def (VERIFIED-DECOMP @0x18175d4b0).
            return {"type": "SlowModifierForTagModel", "f": {"tag": f.get("tagValue") or "", "slowId": f.get("slowId") or "",
                                                             "slowMultiplier": f.get("multiplier", 0.0),
                                                             "resetToUnmodified": bool(f.get("resetToUnmodified")),
                                                             "preventMutation": bool(f.get("preventMutation")),
                                                             "lifespanOverride": f.get("lifespanOverride", 0.0),
                                                             "makeNotTag": bool(f.get("makeNotTag"))}}
        if k == "DamageModifierForBloonType":
            # DamageModifierForBloonType.get_Def (VERIFIED-DECOMP @0x181736d40).
            return {"type": "DamageModifierForBloonTypeModel", "f": {"bloonId": f.get("bloonType") or "",
                                                                     "damageMultiplier": f.get("multiplier", 0.0),
                                                                     "damageAdditive": f.get("additive", 0.0),
                                                                     "includeChildren": bool_str(f.get("includeChildTypes", "false"))}}
        if k == "DamageModifierForRound":
            # DamageModifierForRound.GetDamageAdditive (VERIFIED-DECOMP @0x180fda120):
            # min(GetCurrentRound, roundCap) x damagePerRound; roundCap 0 (Ancient Portal's bomb)
            # adds nothing from round 1 on.
            if f.get("roundCap", 0) > 0:
                raise ValueError("DamageModifierForRound with a roundCap")
            return None
        if k == "TravelStrait":
            # TravelStrait.get_Def (VERIFIED-DECOMP @0x18175f530): lifespan = range / speed.
            return {"type": "TravelStraitModel", "f": {"speed": f.get("speed", 0.0), "lifespan": f.get("range", 0.0) / f.get("speed", 1.0)}}
        if k == "TrackTarget":
            # TrackTarget.get_Def (VERIFIED-DECOMP @0x18175ebb0).
            return {"type": "TrackTargetModel", "f": {"distance": f.get("distance", 0.0), "trackNewTargets": bool(f.get("trackNewTargets")),
                                                      "constantlyAquireNewTarget": bool(f.get("constantlyAquireNewTarget")),
                                                      "maxSeekAngle": f.get("maxSeekAngle", 0.0), "ignoreSeekAngle": bool(f.get("ignoreSeekAngle")),
                                                      "turnRate": f.get("turnRate", 0.0), "overrideRotation": bool(f.get("overrideRotation")),
                                                      "useLifetimeAsDistance": bool(f.get("useLifetimeAsDistance")),
                                                      "expireOnContactTarget": bool(f.get("expireOnContactTarget"))}}
        if k == "ClearHitBloons":
            # ClearHitBloons.get_Def (VERIFIED-DECOMP @0x18172f8c0).
            return {"type": "ClearHitBloonsModel", "f": {"interval": f.get("interval", 0.0)}}
        if k == "RefreshPierce":
            # RefreshPierce.get_Def (VERIFIED-DECOMP @0x18175a9b0).
            return {"type": "RefreshPierceModel", "f": {"interval": f.get("refreshInterval", 0.0), "isBuffedByRate": bool(f.get("isBuffedByRate"))}}
        if k == "CreateProjectileOnContact":
            # CreateProjectileOnContact.get_Def (VERIFIED-DECOMP @0x181732220).
            p, e = ref(f.get("projectile")), ref(f.get("emission"))
            if p is None or e is None or depth >= 3:
                raise ValueError("CreateProjectileOnContact without its projectile / emission")
            return {"type": "CreateProjectileOnContactModel",
                    "f": {"projectile": scene_model(p, by, comps, depth + 1), "emission": scene_model(e, by, comps, depth + 1),
                          "passOnCollidedWith": bool(f.get("passOnCollidedWith")), "dontCreateAtBloon": bool(f.get("dontCreateAtBloon")),
                          "passOnDirectionToContact": bool(f.get("passOnDirectionToContact"))}}
        if k == "CreateEffectOnContact":
            # (Visual: its Effect's prefab.)
            e = ref(f.get("effect"))
            ef = (e or {}).get("fields") or {}
            return {"type": "CreateEffectOnContactModel",
                    "f": {"effectModel": {"type": "EffectModel", "f": {"assetId": (ef.get("optionalDisplayPrefabRef") or {}).get("guidRef") or "",
                                                                       "scale": ef.get("scale", 0.0), "lifespan": ef.get("lifespan", -1.0)}}}}
        if k == "CreateSoundOnProjectileCollision":
            return None  # (Audio: not exported for map projectiles.)
        if k == "SingleEmission":
            return {"type": "SingleEmissionModel", "f": {"behaviors": []}}
        raise ValueError(f"unhandled scene model {k}")

    def data_model(shared, ref, depth=0):
        """A projectile authored as an asset (Assets.Scripts.Data.Behaviors.*, mechanics.json
        "shared"; TrickyTracks' train) as a {"type", "f"} model dict, through each one's get_Def.
        Unknown behaviours raise (the projectile is then not exported)."""
        o = shared.get(f"{(ref or {}).get('file')}:{(ref or {}).get('id')}")
        if o is None or depth > 3:
            raise ValueError(f"no shared asset {ref}")
        k, f = o["type"].rsplit(".", 1)[-1], o["fields"]
        if k == "Projectile":
            # Data.Behaviors.Projectiles.Projectile.get_Def (VERIFIED-DECOMP @0x18169f3a0): its
            # behaviors / filters lists in order, each one's get_Def; displayBehavior is the display.
            return {"type": "ProjectileModel", "i": None,
                    "f": {"id": f.get("id") or "", "pierce": f.get("pierce", 0.0), "maxPierce": f.get("maxPierce", 0.0),
                          "radius": f.get("radius", 0.0), "vsBlockerRadius": f.get("vsBlockerRadius", 0.0),
                          "ignoreBlockers": bool(f.get("ignoreBlockers")),
                          "usePointCollisionWithBloons": bool(f.get("usePointCollisionWithBloons")),
                          "canCollisionBeBlockedByMapLos": bool(f.get("canCollisionBeBlockedByMapLos")),
                          "dontUseCollisionChecker": bool(f.get("dontUseCollisionChecker")),
                          "checkCollisionInterval": f.get("checkCollisionInterval", 0.0),
                          "ignoreInvulnerable": bool(f.get("ignoreInvulnerable")),
                          "ignorePierceExhaustion": bool(f.get("ignorePierceExhaustion")),
                          "cantCreateSubProjectiles": bool(f.get("cantCreateSubProjectiles")),
                          "behaviors": [b for b in (data_model(shared, r, depth + 1) for r in f.get("behaviors") or [] if r) if b is not None],
                          "filters": [data_model(shared, r, depth + 1) for r in f.get("filters") or [] if r]}}
        if k == "FollowPathProjectile":
            # FollowPathProjectile.get_Def (VERIFIED-DECOMP @0x181697bb0): FollowPathModel(path's
            # points or none, speed, easePath's or none, destroyAtEndOfPath). The train's has no
            # path: TrickyTracksTrainController.CreateTrain sets it (FollowPath.SetPath).
            if f.get("path") or f.get("easePath"):
                raise ValueError("FollowPathProjectile with a path asset")
            return {"type": "FollowPathModel", "f": {"path": [], "easePath": None, "speed": f.get("speed", 0.0),
                                                     "destroyAtEndOfPath": bool(f.get("destroyAtEndOfPath"))}}
        fields = dict(f)
        if k == "Damage":
            # Data.Behaviors.Projectiles.Damage.get_Def (VERIFIED-DECOMP @0x1816942a0): as the
            # scene's, its ignoreImmunityDestroyer the model's ignoreImmunityDestroy.
            fields["ignoreImmunityDestroy"] = fields.pop("ignoreImmunityDestroyer", 0)
        elif k not in ("Age", "Slow", "RefreshPierce", "DamageModifierForBloonType"):
            raise ValueError(f"unhandled shared projectile behaviour {k}")
        # Age (@0x18168d8d0), Slow (@0x1816a3590), RefreshPierce (@0x1816a12b0) and
        # DamageModifierForBloonType (@0x1816932e0) get_Def (VERIFIED-DECOMP): the scene
        # components' fields and models.
        return scene_model({"type": o["type"], "fields": fields, "go": None}, {}, [])

    def map_projectiles():
        """EmitProjectileActions' projectile and emission (game.json "map_projectiles"["<map>:<action
        id>"], map.json logic "Emit" actions): EmitProjectileAction.get_Def (VERIFIED-DECOMP
        @0x181823e20) makes them with the authoring components' get_Def (scene_model)."""
        res = {}
        for mech in sorted(glob.glob(os.path.join(root, "maps", "*", "mechanics.json"))):
            key = os.path.basename(os.path.dirname(mech))
            try:
                m = json.load(open(mech, encoding="utf-8"))
                comps, nodes = m["components"], m.get("nodes", {})
            except (OSError, ValueError, KeyError):
                continue
            by = {c["id"]: c for c in comps}
            for n in nodes.values():
                for i, cid in enumerate(n.get("order", [])):
                    if cid in by:
                        by[cid]["_rank"] = i
            for c in comps:
                if c["type"].rsplit(".", 1)[-1] == "TrickyTracksTrainController":
                    # TrickyTracksTrainController.CreateTrain (VERIFIED-DECOMP @0x1812b6450) makes
                    # its trainProjectileModel itself (no emission; the clone emits it with a
                    # SingleEmission at the track's start, map_gizmos.rs).
                    r = c["fields"].get("projectile") or {}
                    try:
                        p = data_model(m.get("shared") or {}, r)
                        res[f"{key}:{c['id']}"] = {"projectile": projectile(p),
                                                   "emission": emission({"type": "SingleEmissionModel", "f": {"behaviors": []}})}
                    except Exception as ex:
                        print("map projectile", key, c["id"], "not exported:", type(ex).__name__, ex, flush=True)
                    continue
                if c["type"].rsplit(".", 1)[-1] != "EmitProjectileAction":
                    continue
                p, e = by.get((c["fields"].get("projectile") or {}).get("comp")), by.get((c["fields"].get("emission") or {}).get("comp"))
                if p is None or e is None:
                    continue
                try:
                    res[f"{key}:{c['id']}"] = {"projectile": projectile(scene_model(p, by, comps)), "emission": emission(scene_model(e, by, comps))}
                except Exception as ex:  # (listed, not exported: the action then emits nothing)
                    print("map projectile", key, c["id"], "not exported:", type(ex).__name__, ex, flush=True)
        return res

    def power_towers():
        """The tower a Power places, by Power id: its TowerModel through tower() / tower_tiers(), as
        a shop tower's (tier 000). Kept apart from "towers" so it's never in the shop. "unmodelled":
        its TowerModel behaviours the clone doesn't simulate for a Power tower yet (the game only
        loads one with none)."""
        modelled = {"AttackModel", "DisplayModel", "CreateEffectOnPlaceModel", "CreateEffectOnSellModel",
                    "CreateSoundOnTowerPlaceModel", "CreateSoundOnSellModel", "PlayAnimationIndexModel",
                    "CircleFootprintModel", "RectangleFootprintModel",
                    # Banana Farmer: CollectCashZoneModel as Banana Farm x-x-5's (tier collect_zone);
                    # ShowCashIconInsteadModel changes only its display.
                    "CollectCashZoneModel", "ShowCashIconInsteadModel"}
        game = next(o for o in objs.values() if o["type"] == "GameModel")
        res = {}
        for pw in items(game["f"].get("powers")):
            if not pw or pw["f"].get("availableInMode"):
                continue
            pf = pw["f"]
            pid = pf.get("powerId") if pw["type"] == "PowerProModel" else pf["_name"]
            t = deref(pf.get("tower"))
            if not (isinstance(t, dict) and "f" in t):
                continue
            name = t["f"]["_name"]
            # EnergisingTotemBehaviorModel: rounds (its support's range lasts that many round ends)
            # and monkeyMoneyCost (the TSM recharge).
            totem = next(({"rounds": b["f"].get("rounds", 0), "mm_cost": b["f"].get("monkeyMoneyCost", 0)}
                          for b in items(t["f"]["behaviors"]) if b and b["type"] == "EnergisingTotemBehaviorModel"), None)
            bs = [b for b in items(t["f"]["behaviors"]) if b]
            # A Pro Power's upgraded models ("<name>-xyz"): their behaviours count too.
            tier_models = [r for r in objs.values() if r["type"] == "TowerModel" and r["f"].get("baseId") == t["f"].get("baseId")
                           and r["f"]["_name"].startswith(name + "-")]
            all_bs = [b for m in [t] + tier_models for b in items(m["f"]["behaviors"]) if b]
            # A Power tower's own TowerExpireModel (lifespan, rounds, expireOnRoundComplete) and its
            # CreateEffectOnExpireModel; GainShieldOnAttackModel (shieldAmount, maxShield,
            # bonusInitialShield); ActivateAbilityAfterIntervalModel (its ability's displayName,
            # intervalFrames).
            expire = next(({"lifespan": b["f"].get("lifespan", 0.0), "rounds": b["f"].get("rounds", 0),
                            "round_end": bool(b["f"].get("expireOnRoundComplete")),
                            "fx": next((blazing_one(x["f"].get("effectModel")) for x in bs if x["type"].endswith("CreateEffectOnExpireModel")), None)}
                           for b in bs if b["type"] == "TowerExpireModel"), None)
            shield = next(([b["f"].get("shieldAmount", 0.0), b["f"].get("maxShield", 0.0), b["f"].get("bonusInitialShield", 0.0)]
                           for b in bs if b["type"] == "GainShieldOnAttackModel"), None)
            interval = next(({"ability": (deref(b["f"].get("abilityModel")) or {"f": {}})["f"].get("displayName", ""),
                              "frames": int(b["f"].get("interval", 0.0) * 60)} for b in bs if b["type"] == "ActivateAbilityAfterIntervalModel"), None)
            try:
                res[pid] = {"name": name, "tower": tower(name), "tiers": tower_tiers(t["f"]["baseId"]), "totem": totem,
                            "expire": expire, "shield_on_attack": shield, "interval_ability": interval,
                            "unmodelled": sorted(({b["type"] for b in all_bs} - modelled)
                                                 # An ability's own behaviours, as "AbilityModel:<type>" (the
                                                 # clone checks them against what its abilities do).
                                                 | {"AbilityModel:" + x["type"] for b in all_bs
                                                    if b["type"] == "AbilityModel"
                                                    for x in items(b["f"].get("behaviors")) if x})}
            except Exception as e:  # a model the converters can't read yet: listed, not exported
                print("power tower", pid, name, "not exported:", type(e).__name__, e, flush=True)
        return res

    out = {
        "geraldo": geraldo_items(),
        "power_projectiles": power_projectiles(),
        "map_projectiles": map_projectiles(),
        "power_towers": power_towers(),
        "modes": modes,
        "start": {"mode": "Medium", "cash": medium["StartingCashModModel"]["changeBase"],
                  "lives": medium["StartingHealthModModel"]["addition"], "mods": list(medium.values())},
        "bloons": bloons,
        # (A tower the installed build doesn't have is left out: Bloonscrapper is 58.0's, a 57.4 install lacks it.)
        "towers": {name: tower(name) for name in PLAYABLE + EXTRA_TOWERS if name in present_towers},
        "tower_tiers": {name: tower_tiers(name) for name in PLAYABLE + EXTRA_TOWERS if name in present_towers},
        "rounds": [r["bloonGroups"] for r in rounds],
        # RoundSetModModel sets (Alternate Bloons Rounds; Mastery / Endurance / Accelerated for mods).
        "round_sets": {k: [r["bloonGroups"] for r in v["rounds"]] for k, v in
                       json.load(open(os.path.join(root, "data", "round_sets.json"))).items() if k in ROUND_SETS_EXPORTED},
        "end_round": medium.get("EndRoundModModel", {}).get("round", len(rounds)),
        "freeplay": freeplay_groups(),
        # GameModel.incomeSet (DefaultIncomeSet; export_rounds.py): GetIncomeMultiplierForRound.
        "income_set": (lambda st: {"thresholds": [[t["threshold"], t["multiplier"]] for t in st["thresholds"]["items"]],
                                   "final_mult": st["finalMultiplier"]})(
            json.load(open(os.path.join(root, "data", "income_sets.json")))["DefaultIncomeSet"]),
        # GameData.bloonMutatorData (export_rounds.py): BadImmunity.FilterMutation's lists.
        "bloon_mutator_data": (json.load(open(md)) if os.path.exists(md := os.path.join(root, "data", "bloon_mutator_data.json")) else {}),
        "shop": shop,
        # Every hero's shop entry (HeroDetailsModel order): the player picks which one the
        # shop's hero slot holds.
        "heroes": [shop_entry(f["towerId"], True) for f in heroes if f["towerId"] in HEROES]
                  + [shop_entry(h, True) for h in EXTRA_HEROES if h in present_towers],  # (a mod's hero copies)
        "round_scale": round_set.get("scale", 0.0),
        "paragon_degree": paragon_degree,
        "buff_order": buff_order,
        "map": game_map,
        "notes": [
            "Emission spacing inside a bloon group is a HYPOTHESIS (evenly spaced over duration).",
            "Path curve sampling is an APPROXIMATION (H-PATH-2).",
        ],
    }
    os.makedirs(os.path.join(root, "game"), exist_ok=True)
    # Some hero projectiles divide by a zero speed (NaN lifespan); JSON has no NaN / Infinity.
    def finite(v):
        if isinstance(v, float) and not math.isfinite(v):
            return 0.0
        if isinstance(v, dict):
            return {k: finite(x) for k, x in v.items()}
        if isinstance(v, list):
            return [finite(x) for x in v]
        return v

    # Kept from the previous game.json: what tools/mod/import_paths.py adds from the real game's
    # map dump (CollisionGrid.orderedNeighborOffsets), and export_overlays.py's overlay table.
    out["effect_type_bonus"] = type_bonus
    # Monkey Knowledge that works on the game, not a model (mk_mutate.py's GameModel.mkSim): each
    # mutator's fields, for the sim (ComeOnEverybody, PreGamePrep, StartingCash...).
    gmo = next((o for o in objs.values() if o["type"] == "GameModel"), None)
    def mk_field(v):
        o = deref(v) if isinstance(v, dict) and "$ref" in v else None
        if o is None:
            return None if isinstance(v, dict) else v
        return projectile(o) if isinstance(o, dict) and o.get("type") == "ProjectileModel" else None
    out["mk_sim"] = [{k: mk_field(v) for k, v in x.items()} for x in ((gmo or {"f": {}})["f"].get("mkSim") or [])]
    gp = os.path.join(root, "game", os.environ.get("RRBTD6_GAME_JSON") or "game.json")
    # (A new variant file keeps them from game.json.)
    src = gp if os.path.exists(gp) else os.path.join(root, "game", "game.json")
    if os.path.exists(src):
        prev = json.load(open(src, encoding="utf-8"))
        for k in ("grid_offsets", "overlays"):
            if k in prev and k not in out:
                out[k] = prev[k]
    json.dump(finite(out), open(gp, "w"), indent=1, allow_nan=False)
    print("bloons", len(bloons), "rounds", len(out["rounds"]), "start", out["start"])
    print("DartMonkey", json.dumps(out["towers"]["DartMonkey"]))
    for b in ("Red", "Blue", "Green", "Yellow", "Pink", "Black", "White", "Zebra", "Lead", "Rainbow",
              "Ceramic", "Moab"):
        print(b, json.dumps(bloons.get(b)))


if __name__ == "__main__":
    main()
