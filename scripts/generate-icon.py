"""Render the project waveform as the native application icon."""
from pathlib import Path
from PIL import Image, ImageDraw

folder = Path(__file__).resolve().parents[1] / "apps/desktop/src-tauri/icons"
folder.mkdir(parents=True, exist_ok=True)
large = Image.new("RGBA", (512, 512))
draw = ImageDraw.Draw(large)
draw.rounded_rectangle((12, 12, 500, 500), 116, fill="#24203c", outline="#7662c7", width=6)
line = [(x*4, y*4) for x,y in [(25,67),(37,67),(46,46),(59,88),(72,34),(83,67),(103,67)]]
draw.line(line, fill="#b09af9", width=28, joint="curve")
for x,y in line:
    draw.ellipse((x-14, y-14, x+14, y+14), fill="#b09af9")
large.resize((128,128), Image.Resampling.LANCZOS).save(folder / "128x128.png")
large.resize((32,32), Image.Resampling.LANCZOS).save(folder / "32x32.png")
large.save(folder / "icon.ico", sizes=[(16, 16),(24,24),(32,32),(48,48),(64,64),(128,128),(256,256)])
