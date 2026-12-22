"""Writes the co-op page for players (website/public/coop/index.html): how to play RustTD6 with
friends. The text is here; the head, header and footer come from the home page (site_shell).

    python website/build_coop.py

How co-op works underneath is in coop/README.md; the mod side of co-op is the docs' /docs/coop/.
Keep this page to what a player sees and does.
"""
import html
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)  # the script's folder, also under python -I
import site_shell  # noqa: E402

INTRO = ("Up to four players can play one match together in private co-op. Each of you plays on your own "
         "computer, with your own towers and your own cash.")

# Each section: a heading and its cards, as (title, text) pairs; a title may be empty. Text is HTML.
SECTIONS = [
    ("Before you start", [
        ("Everyone needs RustTD6 and BTD6",
         'Each player needs <a href="/#download">RustTD6</a> and their own copy of BTD6, set up as on the home page.'),
        ("The same versions, the same kind of system",
         "Everyone needs the same RustTD6 version, the same BTD6 version and the same kind of system: all on "
         "Windows, all on a Mac or all on Linux. RustTD6 updates itself when you open it, and Steam keeps BTD6 up to date."),
        ("Nothing to set up on your network",
         "No port forwarding or router settings. RustTD6 connects you to each other directly, or through a relay "
         "when it can't, and the connection is encrypted."),
    ]),
    ("Host a game", [
        ("1. Create a room", "Open Co-op from the main menu and create a match."),
        ("2. Choose the game", "Pick the map and the settings. You can change them until the match starts; "
                               "a change asks everyone to get ready again."),
        ("3. Invite your friends", "Copy the room's link and send it to them. They can also type its code, "
                                   "which looks like K7QP-M3XD."),
        ("4. Start", "When everyone is ready, press Start."),
    ]),
    ("Join a game", [
        ("1. Open the link", "Open the link your friend sent. It opens RustTD6 straight into the room. If it doesn't, "
                             "open Co-op, choose to join a match and type the code."),
        ("2. Get ready", "If the room has mods, RustTD6 asks you to download them first. Then press Ready."),
        ("", "A code works until the match starts or the room closes, and for 6 hours at most. "
             "If it has stopped working, ask the host for a new one."),
    ]),
    ("Mods in co-op", [
        ("", "The host can bring mods into the room. Everyone else downloads them when they join, and "
             "they stay switched off in your own games. Making a mod that works in co-op is covered in the "
             '<a href="/docs/coop/">Mod API docs</a>.'),
    ]),
    ("During a match", [
        ("If your connection drops", "RustTD6 reconnects by itself. The match goes on meanwhile, and your towers and cash stay yours."),
        ("If your game closes", "Open RustTD6 again. It offers to take you back into the match."),
        ("If the host leaves", "Another player becomes the host and the match goes on."),
        ("If you leave on purpose", "Your towers and cash go to the players who stay."),
    ]),
    ("If you can't join", [
        ("", "The Co-op screen says what is different: the RustTD6 version, the BTD6 version, the kind of system, "
             "the game data, or a code that is wrong or has expired. The <a href=\"/#faq\">FAQ</a> says what to do "
             'for each, and <a href="https://discord.gg/GBah4crmpC" target="_blank" rel="noopener">Discord</a> '
             "can help if you're still stuck."),
    ]),
]


def build():
    out = ['  <section id="coop" class="block">', "    <h1>Play with friends</h1>",
           f'    <p class="intro">{html.escape(INTRO)}</p>']
    for heading, cards in SECTIONS:
        out.append(f'    <h2 class="sub">{html.escape(heading)}</h2>')
        out.append('    <ul class="news">')
        for title, text in cards:
            strong = f"<strong>{html.escape(title)}</strong>" if title else ""
            out.append(f"      <li>{strong}<p>{text}</p></li>")
        out.append("    </ul>")
    out.append("  </section>")
    return "\n".join(out)


def main():
    site_shell.write("/coop/", "Play with friends | RustTD6",
                     "How to play RustTD6 with friends in private co-op: hosting, joining, mods and what to do if you can't join.",
                     build())


if __name__ == "__main__":
    main()
