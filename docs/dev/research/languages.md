# Languages (Settings > Language), BTD6 58.2

Status 2026-12-16: all 22 entries of the game's Language screen work (text + fonts); exporter
`tools/assets/export_languages.py` (extract step `languages`), runtime `renderer/src/lang.rs`,
our own texts `renderer/src/lang_ours.rs`.

## Where the game keeps them

- `localization_assets_all_*.bundle` holds everything:
  - Text tables: TextAssets `Assets/Data/Localization/Locs/<Lang>/<Lang>.xml` (+ `Frontier<Lang>.xml`
    for Frontier), `<T id="key">text</T>` like English. 21 tables (no MonkeyCipher one).
  - Fonts: `Assets/UI - New/Fonts/<Folder>/Btd6FontTitleSDF.asset` / `Btd6FontBodySDF.asset` (TMP
    font assets, all static atlases, mode 0) for the folders Latin, Russian, Turkish, Japanese,
    Korean, ChineseSimplified, ChineseTraditional, Thai, Arabic, MonkeyCipher, each with the same
    set of materials (`Btd6FontTitleSDFOutlineBlack.mat` ...). Plus `CurrencyExtrasSDF` (Arimo, 16
    glyphs) and `LatinInfinitySDF` (the title font's "∞"), reached only as fallbacks.
  - The CJK atlases hold only the characters the game's tables use (SC 2760, TC 2932, JP 1985,
    KR 1333 glyphs; 2048x2048 except KR 1024 and JP body 2048x1024). Text not from the game's
    tables can only use those characters (`lang_ours.rs` is checked against them by a test).
- Fallback chains (`m_FallbackFontAssetTable`): Latin/Turkish title -> LatinInfinity -> CurrencyExtras;
  MonkeyCipher title/body -> Latin title/body -> CurrencyExtras; Arabic none; every other -> CurrencyExtras.
- Families: Latin title Luckiest Guy / body Source Sans Pro; Turkish title "Bloons TD" / body Source
  Sans Pro; Russian Fira Sans; CJK Noto Sans CJK SC/TC/JP/KR; Thai Sarabun; Arabic IBM Plex Sans
  Arabic (padding 8); MonkeyCypherExtra (58 glyphs).

## The Language screen

- `LanguageSelectUI` scene (`Assets/UI - New/Scenes/LanguageSelectUI.unity`): `LanguageSelectScreen`
  (languageAsset, buttonPrefab `LanguageButtonPrefab`, container `LanguageButtons`, a GridLayoutGroup
  750x280 cells, spacing 30). `LanguageSelectButton` (languageCode, textImage, selectedImage,
  selectedSprite GreenBtnLong / deselectedSprite BlueBtnLong). Opened by `SettingsScreen.langBtn`.
- `LanguageAsset` (ScriptableObject in the scene's CAB, path id 6): `languages` keys in screen order
  with the name sprites (atlas `Languages`, `Lang<Name>Txt`):
  English 10, German 15, French 14, Spanish 34, Spanish LATAM 46, Italian 21, Portuguese (Brazil) 43,
  Norwegian 26, Swedish 35, Finnish 13, Danish 8, Dutch 9, Russian 30, Turkish 37, Korean 23,
  Japanese 22, Chinese Simplified 40, Chinese Traditional 41, Polish 27, Thai 36, Arabic 1,
  Monkey Cipher 45. (`NinjaKiwi.Localization.Language` = Unity's SystemLanguage values, NK's own
  from 43: Portuguese_Brazil 43, MonkeyCipher 45, Spanish LATAM 46; names in global-metadata.)

## Runtime rules (decompiles, 58.2)

- `LocalizationManager::GetText` @0x182e82840 (57.x decomp, same shape in 58.2): `textTable` (the
  active language) if it has the key, else `GetTextEnglish` (`defaultTable`). Fields:
  +0x20 textTable, +0x28 defaultTable, +0x30 textReplacer, +0x50 supportedLanguages, +0x58 ActiveLanguage.
- `LocalizationManager::TransformText` @0x183417e40: the installed `ITextReplacer` (Main's
  LocsTextReplacer: `{INPUT_TYPE}` ...), then the DebugLocalization wrap.
- `LocalizationManager::FontAssetName` @0x183416cf0: `supportedLanguages[lang]` (+0x18, its font
  folder path) + "/" + the asset name: a text's font is swapped by name to the language's folder
  (`UpdateTextObjectFontAsync` / `UpdateTextObjectFontMaterialAsync`: the same-named material too).
- `LanguageEnumUtils::IsRTLLanguage` @0x1834163a0: `language == 1` (Arabic only).
- `supportedLanguages` is serialized on `Main` (level0, typetree stripped): its folder per language
  is not read. INFERRED, checked by glyph coverage (export_languages.py prints it): every Latin-script
  language (incl. Polish) uses `Latin`; Russian, Turkish, Japanese, Korean, ChineseSimplified,
  ChineseTraditional, Thai, Arabic, MonkeyCipher their own folder. With that mapping every table's
  characters are in its fonts except a few invisible ones (U+200B, U+2011, U+2212 in Spanish) and
  Arabic tashkeel.
- MonkeyCipher: no table, so GetText falls back to English; drawn with the MonkeyCypherExtra font
  (falling back to Latin for what the cipher lacks).
- Arabic: tables are in logical order with base letters (U+0621..064A); the font holds the
  presentation forms (U+FE8x..FEFC, lam-alef ligatures). The build ships `ArabicSupport.ArabicFixer`
  / `ArabicTable` / `ReplacementImplRTL` (methods-58.2): HYPOTHESIS (not decompiled) that the RTL
  replacer runs ArabicFixer.Fix on GetText's result (shape, drop tashkeel, reverse; Latin/digit runs
  keep their order). `lang::shape_rtl` does that.

## Ours

- Export: `text/<Table>.xml` for every table, `fonts/lang/<Folder>/{title,body}` and
  `fonts/lang/{CurrencyExtras,LatinInfinity}` (atlas.png + font.json with `fallbacks`),
  `text/languages.json` (screen list + coverage). `ui/prefabs/LanguageSelectUI.json`,
  `LanguageSelectButton.json` and `ui/runtime/LanguageSelectUI.json` (core_menus 5).
- `lang::load_table` (from `menus::load_loc` on English.xml): English with the active table over it.
  `lang::font_dir`: `Fonts::load` / `SdfFont::load` read the active folder and its whole fallback
  chain into one glyph map (fallback glyphs keep their own atlas, padding and point-size scale).
  The SDF gradient scale follows the font's padding (material values are the Latin ones).
- Settings > Language opens LanguageSelectUI with the 22 buttons; picking another language saves
  settings.json `language` (the enum value) and switches live: `lang::switch` rebuilds the display
  index and the HUD's fonts are reloaded (new font identity: every text layout is redone).
- `lang::display` (applied in `Txt::shown` and `Fonts::draw` / `line_size` / `wrap`): a drawn text
  that is a value of English or of a language used this session (or an English `{n}` template
  filled in, its arguments translated too) is drawn in the active language. This covers texts the
  exporters baked as English (knowledge_items, powers, trophy_items, store_menu, season_goals ...:
  ~2100 baked prose strings matched in local_extracted 2026-12-17, ~40 not), code that builds or reads
  English (game.rs / menu_pages English.xml readers, hard-coded game strings) and screens opened
  before a switch. Ambiguous texts take the key named as the text, else the shortest key name.
  Display only: menu logic still reads the texts it loaded.
- Our own texts (Advanced options' sections, titles, descriptions, values; mod version lines) come
  from `lang_ours.rs` (machine translations, English fallback; Spanish LATAM uses Spanish).

## Gaps

- Baked texts that are not table values stay English: hero_levels ability names, store bundle
  descriptions (store data, not loc), season goal labels; a text with two adjacent placeholders or
  whose arguments are themselves formatted may miss its template.
- Language-specific materials are not exported: outline widths/colours are the Latin materials'.
- Arabic: no right alignment swap; wrapped multi-line Arabic is reversed per line after shaping,
  as ArabicFixer does (its known line-order issue). `CpuFont` (mod icons) stays Latin.
- `CpuFont` (mod icons) and fonts loaded outside the Hud (verify_text_layout_cache) keep the
  startup language's folder.
