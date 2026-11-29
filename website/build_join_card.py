"""Make the room link's preview image (public/join.png, 1200x630): the game's Pleeeease Monkey
co-op emote with "Pleeeease join me!", in the site's blue; and the join page's monkey
(public/join-monkey.png).

Usage (from the repository root):
    tools/.venv/Scripts/python.exe website/build_join_card.py

Reads local_extracted/ui/menu_icons/BeggingMonkeyIcon.png (the emote's 300px icon) and the site's
Luckiest Guy / Inter fonts from fonts-src/.
"""
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

W, H = 1200, 630
BLUE, WHITE, SHADE = (48, 128, 245), (255, 255, 255), (22, 74, 160)
root = Path(__file__).resolve().parent
fonts = root / "fonts-src"

card = Image.new("RGB", (W, H), BLUE)
draw = ImageDraw.Draw(card)

# The emote, large on the left.
monkey = Image.open(root.parent / "local_extracted/ui/menu_icons/BeggingMonkeyIcon.png").convert("RGBA")
side = 470
monkey = monkey.resize((side, side), Image.LANCZOS)
card.paste(monkey, (60, (H - side) // 2 + 10), monkey)

# The words on the right: a soft drop shadow under white, as the site's headings.
heading = ImageFont.truetype(str(fonts / "LuckiestGuy-Regular.ttf"), 104)
small = ImageFont.truetype(str(fonts / "Inter.ttf"), 34)
x = 560
lines = ["PLEEEEASE", "JOIN ME!"]
y = 170
for line in lines:
    draw.text((x + 5, y + 7), line, font=heading, fill=SHADE)
    draw.text((x, y), line, font=heading, fill=WHITE)
    y += 118
draw.text((x + 4, y + 30), "Click to join my co-op game.", font=small, fill=WHITE)

# The join page's own copy of the emote (its 300px icon as is).
Image.open(root.parent / "local_extracted/ui/menu_icons/BeggingMonkeyIcon.png").save(root / "public" / "join-monkey.png", optimize=True)

out = root / "public" / "join.png"
card.save(out, optimize=True)
print(f"wrote {out} ({out.stat().st_size // 1024} KB)")
