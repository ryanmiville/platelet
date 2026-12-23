#!/usr/bin/env python3
"""Takes the pictures out of a Mac run's log (.github/mac/pictures.sh printed them).

    gh api repos/<owner>/<repo>/actions/jobs/<job>/logs > log.txt
    .github/mac/pictures.py log.txt <folder>
"""
import base64
import pathlib
import sys

log, folder = sys.argv[1], pathlib.Path(sys.argv[2])
name, text = None, []
for line in open(log, encoding="utf-8", errors="replace"):
    said = line.rstrip("\n").split(" ", 1)[-1]  # after the time
    if said.startswith("picture ") and said.endswith(".png"):
        name, text = said[len("picture "):], []
    elif said == "end of picture" and name:
        # The name is from the log: only ever a file under the folder.
        out = folder / pathlib.Path(*[p for p in pathlib.PurePath(name).parts if p not in ("..", "/")])
        out.parent.mkdir(parents=True, exist_ok=True)
        out.with_suffix(".jpg").write_bytes(base64.b64decode("".join(text)))
        print(out.with_suffix(".jpg"))
        name = None
    elif name:
        text.append(said)
