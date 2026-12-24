#!/usr/bin/env python3
"""Makes libs/control/icon.blood, the icon MCP clients show, from packaging/Platelet.icon.

Only a Mac's actool draws that icon as macOS does; this draws the same layers on the same tile with a
headless Chromium, named by $CHROMIUM if it isn't on the PATH as `chromium`.
"""
import base64
import json
import os
import pathlib
import subprocess
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
ICON = ROOT / "packaging/Platelet.icon"
SIZE = 128


def colour(value):
    """Icon Composer's `srgb:r,g,b,a`, as CSS."""
    r, g, b, a = (float(x) for x in value.removeprefix("srgb:").split(","))
    return f"rgb({r * 100}% {g * 100}% {b * 100}% / {a})"


top, bottom = json.loads((ICON / "icon.json").read_text())["fill-specializations"][0]["value"]["linear-gradient"]
paper = base64.b64encode((ICON / "Assets/Paper.svg").read_bytes()).decode()
page = f"""<!doctype html><style>
html, body {{ margin: 0; background: transparent }}
div {{ width: {SIZE}px; height: {SIZE}px; border-radius: 22.5%; background: linear-gradient({colour(top)}, {colour(bottom)}) }}
img {{ width: 100%; height: 100%; filter: drop-shadow(0 1.5px 2px rgb(0 0 0 / 0.3)) }}
</style><div><img src="data:image/svg+xml;base64,{paper}"></div>"""

with tempfile.TemporaryDirectory() as scratch:
    at = pathlib.Path(scratch)
    (at / "icon.html").write_text(page)
    subprocess.run([
        os.environ.get("CHROMIUM", "chromium"), "--headless", "--no-sandbox", "--hide-scrollbars",
        f"--window-size={SIZE},{SIZE}", "--default-background-color=00000000",
        f"--screenshot={at / 'icon.png'}", (at / "icon.html").as_uri(),
    ], check=True, capture_output=True)
    png = (at / "icon.png").read_bytes()

(ROOT / "libs/control/icon.blood").write_text(f"""/// Platelet's icon, for the apps that show one beside an MCP server. Made by scripts/mcp-icon.py from
/// packaging/Platelet.icon.
namespace control

const ICON_SIZE: str = "{SIZE}x{SIZE}"
/// A PNG, in base64: the one format every client that shows icons must read.
const ICON_PNG: str = "{base64.b64encode(png).decode()}"
""")
