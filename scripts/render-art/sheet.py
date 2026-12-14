"""A contact sheet of the pictures, each on the dark and the light card ground."""
import sys, glob
from PIL import Image
out = sys.argv[1]; names = sys.argv[2:]
tiles = []
for n in names:
    for mode, bg in (("dark", (0x11,0x11,0x11)), ("light", (0xff,0xff,0xff))):
        im = Image.open(f"{out}/{n}-{mode}.png")
        im = im.resize((im.width*2, im.height*2), Image.LANCZOS)
        b = Image.new("RGBA", (im.width+40, im.height+40), bg+(255,))
        b.alpha_composite(im, (20, 20)); tiles.append(b)
W = max(t.width for t in tiles)*2; H = sum(t.height for t in tiles[::2])
s = Image.new("RGBA", (W, H)); y = 0
for i in range(0, len(tiles), 2):
    s.paste(tiles[i], (0, y)); s.paste(tiles[i+1], (W//2, y)); y += tiles[i].height
import os, tempfile
dest = os.path.join(tempfile.gettempdir(), "kodact-art-sheet.png")
s.save(dest)
print(dest)
