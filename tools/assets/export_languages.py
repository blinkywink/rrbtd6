"""Export every language BTD6 ships: its text tables and its TextMeshPro fonts (docs/dev/research/languages.md).

Usage:
    python -I tools/assets/export_languages.py <game install> <local_extracted>

From localization_assets_all_*.bundle:
  text/<Table>.xml        Assets/Data/Localization/Locs/<Lang>/<Table>.xml (every table, Frontier ones too)
  fonts/lang/<Folder>/title|body/{atlas.png,font.json}
                          Assets/UI - New/Fonts/<Folder>/Btd6Font{Title,Body}SDF.asset (Latin, Russian, Turkish,
                          Japanese, Korean, ChineseSimplified, ChineseTraditional, Thai, Arabic, MonkeyCipher)
  fonts/lang/CurrencyExtras, fonts/lang/LatinInfinity
                          the fallback fonts (TMP_FontAsset.m_FallbackFontAssetTable)
  text/languages.json     the Language screen's list (LanguageSelectScreen.languageAsset, in its order) with each
                          language's table, font folder and fallback chains; and the glyphs each table needs
                          that its fonts lack (printed, and as "missing").
font.json is export_font.py's format plus "fallbacks": [fonts/lang folder names, in order].
Proprietary data: local use only.
"""
import glob
import json
import os
import sys

import UnityPy

GAME, OUT = sys.argv[1:3]
AA = os.path.join(GAME, "BloonsTD6_Data", "StreamingAssets", "aa", "StandaloneWindows64", "Full")
LOCS = "Assets/Data/Localization/Locs/"
FONTS = "Assets/UI - New/Fonts/"

# LanguageSelectScreen.languageAsset (LanguageAsset "LanguageAsset" in the LanguageSelectUI scene): the
# Language enum values in the screen's order, with their name sprites (atlas "Languages"). The enum is
# Unity's SystemLanguage order plus NK's own values (Portuguese_Brazil 43, MonkeyCipher 45, Spanish LATAM
# 46). Read from the scene when it can be; this copy is 58.2's, for a build whose scene can't be read.
SCREEN_ORDER = [(10, "LangEnglishTxt"), (15, "LangGermanTxt"), (14, "LangFrenchTxt"), (34, "LangSpanishTxt"),
                (46, "LangSpanishLATAMTxt"), (21, "LangItalianTxt"), (43, "LangPortugueseTxt"),
                (26, "LangNorwegianTxt"), (35, "LangSwedishTxt"), (13, "LangFinnishTxt"), (8, "LangDanishTxt"),
                (9, "LangDutchTxt"), (30, "LangRussianTxt"), (37, "LangTurkishTxt"), (23, "LangKoreanTxt"),
                (22, "LangJapaneseTxt"), (40, "LangChineseSimpleTxt"), (41, "LangChineseTraditionalTxt"),
                (27, "LangPolishTxt"), (36, "LangThaiTxt"), (1, "LangArabicTxt"), (45, "LangMonkeyCypherTxt")]
# enum value -> (enum name, Locs folder (None: the English table), font folder).
# The font folder is LocalizationManager.FontAssetName's LanguageResource path (serialized on Main, which
# the build strips); chosen here as the one folder whose fonts hold every glyph of the language's table
# (checked below: "missing" in languages.json).
LANGS = {
    1: ("Arabic", "Arabic", "Arabic"), 8: ("Danish", "Danish", "Latin"), 9: ("Dutch", "Dutch", "Latin"),
    10: ("English", "English", "Latin"), 13: ("Finnish", "Finnish", "Latin"), 14: ("French", "French", "Latin"),
    15: ("German", "German", "Latin"), 21: ("Italian", "Italian", "Latin"), 22: ("Japanese", "Japanese", "Japanese"),
    23: ("Korean", "Korean", "Korean"), 26: ("Norwegian", "Norwegian", "Latin"), 27: ("Polish", "Polish", "Latin"),
    30: ("Russian", "Russian", "Russian"), 34: ("Spanish", "Spanish", "Latin"), 35: ("Swedish", "Swedish", "Latin"),
    36: ("Thai", "Thai", "Thai"), 37: ("Turkish", "Turkish", "Turkish"),
    40: ("ChineseSimplified", "ChineseSimplified", "ChineseSimplified"),
    41: ("ChineseTraditional", "ChineseTraditional", "ChineseTraditional"),
    43: ("Portuguese_Brazil", "Portuguese (Brazil)", "Latin"),
    # LanguageEnumUtils: MonkeyCipher has no table of its own (LocalizationManager falls back to English).
    45: ("MonkeyCipher", None, "MonkeyCipher"),
    46: ("Spanish_LATAM", "Spanish (LATAM)", "Latin"),
}
RTL = {1}  # LanguageEnumUtils.IsRTLLanguage (@0x1834163a0): language == Arabic

bundles = glob.glob(os.path.join(AA, "localization_assets_all_*.bundle"))
env = UnityPy.load(*bundles)
containers = dict(env.container.items())  # (text assets: one object per path)

# Text tables.
os.makedirs(os.path.join(OUT, "text"), exist_ok=True)
tables = {}
for path, obj in containers.items():
    if not (path.startswith(LOCS) and path.endswith(".xml") and obj.type.name == "TextAsset"):
        continue
    script = obj.read().m_Script
    raw = script.encode("utf-8", "surrogateescape") if isinstance(script, str) else bytes(script)
    name = os.path.basename(path)
    with open(os.path.join(OUT, "text", name), "wb") as f:
        f.write(raw)
    tables[name[:-4]] = raw.decode("utf-8", "replace")
print(len(tables), "text tables")


def font_json(t, tex, fallbacks):
    aw, ah = t["m_AtlasWidth"], t["m_AtlasHeight"]
    by_index = {g["m_Index"]: g for g in t["m_GlyphTable"]}
    glyphs = {}
    for c in t["m_CharacterTable"]:
        g = by_index.get(c["m_GlyphIndex"])
        if g is None:
            continue
        r, m = g["m_GlyphRect"], g["m_Metrics"]
        glyphs[c["m_Unicode"]] = [r["m_X"], ah - r["m_Y"] - r["m_Height"], r["m_Width"], r["m_Height"],
                                  m["m_HorizontalBearingX"], m["m_HorizontalBearingY"], m["m_HorizontalAdvance"]]
    fi = t["m_FaceInfo"]
    return {"family": fi["m_FamilyName"], "point_size": fi["m_PointSize"], "line_height": fi["m_LineHeight"],
            "ascent": fi["m_AscentLine"], "descent": fi["m_DescentLine"], "padding": t["m_AtlasPadding"],
            "atlas": [aw, ah], "glyphs": glyphs, "fallbacks": fallbacks}


# Fonts: every TMP_FontAsset in the bundle, by path id, then named by folder.
assets = {}
for o in env.objects:
    if o.type.name != "MonoBehaviour":
        continue
    try:
        t = o.read_typetree()
    except Exception:
        continue
    if "m_FaceInfo" in t and "m_CharacterTable" in t:
        assets[o.path_id] = (o, t)
# (Font assets share their container path with their material: not `containers`, which keeps one.)
by_container = {obj.path_id: p for p, obj in env.container.items() if obj.type.name == "MonoBehaviour"}


def out_name(pid):
    """fonts/lang sub folder of a font asset: <Folder>/title|body, or the fallback font's own name."""
    o, t = assets[pid]
    p = by_container.get(pid, "")
    if p.startswith(FONTS) and p.count("/") == 4:
        folder = p.split("/")[3]
        kind = {"Btd6FontTitleSDF": "title", "Btd6FontBodySDF": "body"}.get(t["m_Name"])
        if kind:
            return f"{folder}/{kind}"
    return t["m_Name"].removesuffix("SDF")


glyph_sets = {}
for pid, (o, t) in assets.items():
    name = out_name(pid)
    fallbacks = [out_name(f["m_PathID"]) for f in t.get("m_FallbackFontAssetTable", []) if f["m_PathID"] in assets]
    d = os.path.join(OUT, "fonts", "lang", *name.split("/"))
    os.makedirs(d, exist_ok=True)
    tex = o.assets_file.objects[t["m_AtlasTextures"][0]["m_PathID"]].read()
    tex.image.convert("RGBA").save(os.path.join(d, "atlas.png"))
    meta = font_json(t, tex, fallbacks)
    with open(os.path.join(d, "font.json"), "w") as f:
        json.dump(meta, f)
    glyph_sets[name] = (set(meta["glyphs"]), fallbacks)
    print(name, meta["family"], len(meta["glyphs"]), "glyphs, atlas", *meta["atlas"], "fallbacks", fallbacks)


def covered(name, seen=()):
    """Every code point a font draws, through its fallback chain."""
    if name not in glyph_sets or name in seen:
        return set()
    chars, fallbacks = glyph_sets[name]
    out = set(chars)
    for f in fallbacks:
        out |= covered(f, (*seen, name))
    return out


def text_chars(xml):
    import re
    import html
    out = set()
    for body in re.findall(r"<T id=\"[^\"]*\">(.*?)</T>", xml, re.S):
        body = re.sub(r"<[^>]*>", "", html.unescape(body))  # TMP rich text tags are not drawn
        out |= {ord(c) for c in body if c not in "\n\r\t"}
    return out


languages = []
for value, sprite in SCREEN_ORDER:
    enum, table, folder = LANGS[value]
    chars = text_chars(tables.get(table or "English", ""))
    have = covered(f"{folder}/body")
    missing = sorted(chars - have)
    languages.append({"id": value, "name": enum, "table": table, "font": folder, "sprite": sprite,
                      "rtl": value in RTL, "missing": len(missing)})
    print(f"{enum:20} table {table or '-':20} font {folder:20} {len(chars):5} chars, {len(missing)} not in its body font"
          + (" " + " ".join(f"U+{c:04X}" for c in missing[:12]) if missing else ""))
with open(os.path.join(OUT, "text", "languages.json"), "w", encoding="utf-8") as f:
    json.dump({"languages": languages}, f, indent=1)
