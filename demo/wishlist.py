# /// script
# requires-python = ">=3.10"
# dependencies = ["pillow>=10", "numpy>=1.26"]
# ///
"""uv run demo/wishlist.py [--speed 1.2] [--pause 1.6] [--mute] [--play]"""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import random
import subprocess
import tempfile
import wave

import numpy as np
from PIL import Image, ImageFilter

ROOT = Path(__file__).resolve().parents[1]
FPS = 30
RATE = 48000
CAPTURE_PAUSE = 1.15
TITLE = "Platelet"
LAST = "Collaborate with my agents"
NOTE = f"""# Build my own notes app

- [ ] One hotkey away
- [ ] Fuzzy search
- [ ] Vim motions
- [ ] Live Markdown preview
- [ ] Mermaid diagrams
- [ ] {LAST}

```mermaid
graph LR
    A[Write code] --> B[Rewrite in Rust]
```"""


def story(t, pause, reply_delay, false_start):
    # Durations hold AFTER the action. Only human input makes a sound.
    key = t.key
    t.beat("Summon and search")
    t.cue("keys", "j", .68)
    t.cue("search", "", .42)
    for n in range(1, 6):
        t.cue("search", "build"[:n], .13 if n < 5 else .56)
    t.cue("submit", "", .13)
    key("j", 1.22)

    t.beat("Hotkey and fuzzy search")
    for _ in range(2):
        key("j", .38)
        t.cue("task", "", .34)

    t.beat("Proper Vim motions")
    key("j", .38)
    key("fVi", .16)
    t.type("Proper ")
    key("<Esc>", .40)
    t.cue("task", "", .32)

    t.beat("Live preview")
    key("j0", .40)
    key("fMi", .16)
    t.type("**")
    key("<Esc>fMea", .16)
    t.type("**")
    key("<Esc>", .35)
    t.cue("task", "", .28)
    key("j0", .85)

    t.beat("One more rewrite")
    key("5j$", .75)
    key("o", .16)
    t.type("B --> C[Rewrite in Blood]")
    key("<Esc>", .43)
    key("6k0", 1.40)
    t.cue("task", "", .38)
    key("j", .48)

    t.beat("Claude joins")
    t.cue("read", "Claude", .72, silent=True)
    done = (NOTE.replace("[ ]", "[x]").replace("Vim motions", "Proper Vim motions")
            .replace("Markdown", "**Markdown**")
            .replace("Rust]", "Rust]\n    B --> C[Rewrite in Blood]"))
    t.edit(done, 1.44)

    t.beat("A new task")
    key("o", .13)
    task = "Train a model on my notes"
    t.type("- [ ] " + task)
    key("<Esc>", .68)
    t.beat("The undo battle")
    # Accelerate through five undos. Leave the last deletion hanging
    # for a moment before Claude breaks the rhythm.
    t.edit(done, .98)
    for undo, erase in [(.53, .70), (.34, .63), (.23, .58), (.19, .53), (.17, .89)]:
        key("u", undo)
        t.edit(done, erase)

    def message(line):
        return done.replace(LAST, LAST + "\n" + line)

    t.beat("I'm afraid…")
    t.edit(message("I'm afraid I can't let you do that, Ryan."), 2.55)
    key("d", .13)
    t.cue("keys", "d", CAPTURE_PAUSE, play=pause)
    t.beat("Try again")
    key("i", .42)
    # Type one letter, think better of it, and start over. Both cuts
    # use the same capture, skipping these two strokes in the shorter one.
    for stroke, hold in [("T", .84), ("<BS>", .98)]:
        t.cue("keys", stroke, hold, play=hold if false_start else 0)
    # Wait for a reaction after “Train”, then try to sneak the rest in.
    for char, hold in zip(task[:10], (.51, .25, .19, .14, 1.02, .16, .39, .13, .105, .135), strict=True):
        key(char, hold)
    t.beat("Interrupted")
    t.cue("edit", done, 1.55, silent=True, play=reply_delay)
    t.beat("Ryan.")
    # Ease the word in, then let it sit in silence before the cut.
    t.cue("edit", message("Ryan."), .70, silent=True, ramp=.98)
    t.cue("frame", "", 1.86, silent=True)


def backdrop():
    # A soft pool of light behind the actual 2x window, identical at both ends.
    img = Image.new("RGB", (120, 110))
    for x in range(img.width):
        for y in range(img.height):
            a = math.exp(-((x-18)**2 + (y-12)**2) / 5500)
            b = math.exp(-((x-116)**2 + (y-92)**2) / 3800)
            img.putpixel((x, y), (int(27+93*a+48*b), int(20+22*a+25*b), int(29+31*a+56*b)))
    return img.resize((1440, 1320), Image.Resampling.BICUBIC)


class Take:
    def __init__(self, folder, speed):
        self.dir, self.speed = folder, speed
        self.cues, self.clicks, self.frames = [], [], []
        self.offset = 0
        self.time = .45
        self.rng = random.Random(42)
        self.animated = False

    def beat(self, label):
        print(f"{(self.time+self.offset/FPS)/self.speed:5.2f}s  {label}", flush=True)

    def key(self, keys, hold):
        self.cue("keys", keys, hold)

    def type(self, text):
        for i, char in enumerate(text):
            self.key(char, .24 if i == len(text)-1 else self.rng.uniform(.07, .145))

    def edit(self, note, hold):
        self.cue("edit", note, hold, silent=True)

    def cue(self, action, text, hold, silent=False, play=None, ramp=None):
        start = round(self.time * FPS)
        if not silent and play != 0:
            # Counted motions arrive as one editor event. Lead into the change
            # with the prefix keys, then land the last stroke on its frame.
            if action == "keys":
                strokes = text.replace("<Esc>", "⎋").replace("<BS>", "⌫")
            elif action == "search":
                strokes = text[-1:] or "p"
            else:
                strokes = ["Enter"]
            for i, stroke in enumerate(reversed(strokes)):
                self.clicks.append((start + self.offset - 2*i, stroke))
        self.time += hold
        end = round(self.time * FPS)
        # Before Claude arrives, the window changes only on a keystroke.
        if action == "read":
            self.animated = True
        # Capture on the app clock. The edit can trim a pause, hold its
        # settled frame longer, or retime a single transition.
        duration = end - start
        shown = duration if play is None else round(play * FPS)
        if ramp is not None:
            shown = round(ramp * FPS)
        for f in range(start, end if self.animated else start+1):
            self.cues.append(dict(ms=round(1000*f/FPS), action=action if f == start else "frame",
                                  text=text if f == start else ""))
            elapsed = f-start+1
            if ramp is not None:
                elapsed = round(elapsed * shown / duration)
            if not self.animated or f == end-1:
                elapsed = shown
            last = start + self.offset + min(elapsed, shown)
            self.frames.append((f"{len(self.cues)-1}.png", round(last/self.speed)))
        self.offset += shown - duration

    def capture(self, home, app, script):
        env = dict(os.environ, PLATELET_HOME=str(home), BLOOD_VIM_CONFIG="/dev/null")
        env.pop("PLATELET_NOTES_DIR", None)

        def cli(*args):
            subprocess.run([app, *args], env=env, cwd=ROOT, check=True, stdout=subprocess.DEVNULL)

        (home / "window.json").write_text('{"w":600,"h":550,"x":null,"y":null}')
        (home / "replay.json").write_text(script)
        cli("theme", "dark")
        cli("set", "text-size", "x-large")
        cli("new", "--title", "Weekend", "Saturday\n\n- Coffee\n- Farmers market")
        cli("new", "--title", "Reading list", "The Design of Everyday Things")
        cli("new", "--title", TITLE, NOTE)
        cli("new", "--title", "Scratchpad", "# Today\n\n- [ ] Record a demo\n- [ ] Post it")
        cli("--snap", str(home / "shot"), "--scene", "replay", "--focus")

        back = backdrop()
        back.save(self.dir / "desktop.png")
        Image.new("RGB", back.size).save(self.dir / "black.png")
        base = back.copy()
        mask = Image.new("L", base.size)
        mask.paste(148, (120, 146, 1320, 1246))
        base.paste((0, 0, 0), mask=mask.filter(ImageFilter.GaussianBlur(48)))
        for i, (name, _) in enumerate(self.frames):
            shot = base.copy()
            with Image.open(home / f"shot{i}.png") as window:
                shot.paste(window, (120, 110), window)
            if i == 0:
                for j in range(1, 5):
                    Image.blend(back, shot, 1-(1-j/5)**3).save(self.dir / f"in{j}.png")
            shot.save(self.dir / name, compress_level=1)

    def sound(self):
        # kbsim uses a different press for each row and a shared letter release.
        samples = {}
        for path in (ROOT / "demo/cream").glob("*/*.mp3"):
            pcm = subprocess.check_output(["ffmpeg", "-v", "error", "-i", path,
                                           "-ar", str(RATE), "-ac", "1", "-f", "f32le", "-"])
            samples[path.parent.name, path.stem] = np.frombuffer(pcm, "<f4")

        rows = ("⎋", "1234567890-=$*", "qwertyuiop[]", "asdfghjkl;'", "zxcvbnm,./>")
        press = {key: f"GENERIC_R{i}" for i, row in enumerate(rows) for key in row}
        mix = np.zeros(self.frames[-1][1] * (RATE // FPS))
        rng = random.Random(11)
        for frame, key in sorted(self.clicks):
            start = round(frame/self.speed) * (RATE // FPS)
            category = {" ": "SPACE", "Enter": "ENTER", "⌫": "BACKSPACE"}.get(key, "GENERIC")
            down = samples["press", press[key.lower()] if category == "GENERIC" else category]
            up = samples["release", category]
            gain = rng.uniform(.86, 1.0) * {"SPACE": .46, "ENTER": .59, "BACKSPACE": .51, "GENERIC": 1}[category]
            # Key travel stays natural when retiming. Let release tails overlap.
            release = start + round(RATE * rng.uniform(.048, .085))
            mix[start:start+len(down)] += gain * down
            mix[release:release+len(up)] += gain * .72 * up
        with wave.open(str(self.dir / "keys.wav"), "wb") as wav:
            wav.setparams((1, 2, RATE, 0, "NONE", ""))
            wav.writeframes((mix * (18000/np.abs(mix).max())).astype("<i2").tobytes())

    def encode(self, out, mute):
        self.frames[:0] = [("desktop.png", round(.45*FPS/self.speed))] + [
            (f"in{i}.png", round((.45*FPS+i)/self.speed)) for i in range(1, 5)]
        self.frames.append(("black.png", self.frames[-1][1] + 12))
        # Quantize absolute times so rounding never accumulates across a take.
        with (self.dir / "cuts.txt").open("w") as cuts:
            prev = 0
            for name, end in self.frames:
                if end > prev:
                    print(f"file {name}\noption framerate {FPS}\nduration {(end-prev)/FPS:.8f}", file=cuts)
                prev = end
            print(f"file {name}\noption framerate {FPS}", file=cuts)
        audio = []
        if not mute:
            self.sound()
            audio = ["-i", "keys.wav", "-c:a", "aac", "-b:a", "192k"]
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "concat", "-safe", "0",
                        "-i", "cuts.txt", *audio, "-vf", f"fps={FPS},format=yuv420p",
                        "-c:v", "libx264", "-crf", "15", "-movflags", "+faststart",
                        "-t", str(prev/FPS), out], cwd=self.dir, check=True)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--speed", type=float, default=1)
    p.add_argument("--pause", type=float, default=CAPTURE_PAUSE, help="pause after dd before trying again")
    p.add_argument("--reply-delay", type=float, default=1.55, help="seconds from interruption to Ryan.")
    p.add_argument("--no-false-start", action="store_true", help="skip the initial T and Backspace")
    p.add_argument("--retime", action="store_true", help="reuse the last capture when changing speed, pause or sound")
    p.add_argument("--mute", action="store_true")
    p.add_argument("--play", action="store_true")
    p.add_argument("--out", type=Path, default=ROOT / "out/wishlist.mp4")
    args = p.parse_args()
    if not (.25 <= args.speed <= 3 and 0 <= args.pause <= 60):
        p.error("use speed 0.25–3 and pause 0–60")
    if not .6 <= args.reply_delay <= 10:
        p.error("use a reply delay of 0.6–10 seconds")
    out = args.out.resolve()
    out.parent.mkdir(parents=True, exist_ok=True)
    app = ROOT / "out/wishlist-app"
    frames = ROOT / "out/platelet-frames"
    frames.mkdir(parents=True, exist_ok=True)
    signature = frames / "capture.txt"
    take = Take(frames, args.speed)
    story(take, args.pause, args.reply_delay, not args.no_false_start)
    script = json.dumps(take.cues)
    digest = hashlib.sha256(script.encode()).hexdigest()
    if args.retime:
        if not signature.exists() or signature.read_text() != digest:
            p.error("missing capture or changed scene timing. Run once without --retime")
    else:
        subprocess.run(["scripts/deps.sh"], cwd=ROOT, check=True)
        subprocess.run(["blood", "build", "app", "--dev", "-o", app], cwd=ROOT, check=True)
        signature.unlink(missing_ok=True)
        with tempfile.TemporaryDirectory() as home:
            take.capture(Path(home), app, script)
        signature.write_text(digest)
    take.encode(out, args.mute)
    print(out)
    if args.play:
        subprocess.run(["ffplay", "-loglevel", "error", "-autoexit", out], check=True)


if __name__ == "__main__":
    main()
