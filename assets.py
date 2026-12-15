"""Optional icon rebuild using Pillow. All required build inputs are included."""
from pathlib import Path
from PIL import Image, ImageDraw

out=Path(__file__).resolve().parent/'src'
im=Image.new('RGBA',(256,256))
p=ImageDraw.Draw(im)
p.rounded_rectangle((3,3,252,252),radius=55,fill='#161c22')
for x in (32,97):
    p.polygon([(x,193),(x+54,63),(x+116,128),(x+95,151),(x+64,117),(x+33,193)],fill='#ffbc49' if x==32 else '#f4f7f9')
im.save(out/'Mark.ico',sizes=[(i,i) for i in (16,24,32,48,64,128,256)])
