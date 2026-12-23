# Platelet wishlist short

Run from the repository root with Blood 0.0.19, uv and FFmpeg. Add `--play` for ffplay.

```sh
uv run demo/wishlist.py --speed 1.12 --pause 1.4 --out out/platelet-quick.mp4
uv run demo/wishlist.py --retime --speed 1.12 --pause 1.4 --no-false-start --reply-delay 1.55 --out out/platelet-calm.mp4 --play
```

The first command builds Platelet, records into a temporary `PLATELET_HOME` with custom
mappings disabled, and writes `out/platelet-quick.mp4`. It never sends keys to the desktop.
The second reuses the rendered frames in `out/platelet-frames/` for a shorter ending. Each run replaces its output.

- `--pause` sets the seconds between deleting the refusal and starting to type again.
- `--no-false-start` skips typing and erasing the first “T” before the retry.
- `--reply-delay` controls the time from Claude deleting the unfinished line to
  the start of the “Ryan.” animation. That line fades in slowly and holds in silence.
- `--speed` scales the action and pauses together. The script prints cue times.
- `--mute` omits the NovelKeys Cream switches. Only human actions trigger them.
  [kbsim's Cream recordings](https://github.com/tplai/kbsim/tree/ba103f3b0afa9dab80447aa2e7e2ed80b6bd80e4/src/assets/audio/cream)
  by Thomas Lai are included under the [MIT license](cream/LICENSE.md).
- Edit `story()` in [wishlist.py](wishlist.py) for individual beats. Each duration holds
  after its action. Recapture without `--retime` after changing the story, app or backdrop.

The ending is scripted parody. The headless replay scene keeps the same editor and undo
history for the take. It feeds the scripted Claude reads and edits through Platelet's
editor events and advances the animation clock at 30 fps. No model is called.
The backdrop, entrance and cut to black are added in the video script.

For the separate Linux terminal tour see [record.sh](record.sh) and [tour.sh](tour.sh).
