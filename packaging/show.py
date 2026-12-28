"""Prints the test pictures into the build's log, as text, for people who can only read the log.

    python packaging/show.py <folder>                    prints them
    python packaging/show.py <log file> <folder>         turns a log back into pictures
"""
import base64, pathlib, sys

MOST = 6_000_000


def show(folder):
    left = MOST
    # The names of the most telling ones start with the test that made them.
    for file in sorted(pathlib.Path(folder).glob("*.png"), key=lambda f: ("card" in f.name or "own" in f.name, f.stat().st_size)):
        text = base64.b64encode(file.read_bytes()).decode()
        if len(text) > left:
            continue
        left -= len(text)
        print(f"PICTURE {file.name.replace(' ', '_')} {text}")


def read(log, folder):
    out = pathlib.Path(folder)
    out.mkdir(parents=True, exist_ok=True)
    for line in pathlib.Path(log).read_text(encoding="utf-8", errors="replace").splitlines():
        _, found, rest = line.partition("PICTURE ")
        if found and rest.count(" ") == 1 and ".png " in rest:
            name, text = rest.split(" ")
            (out / pathlib.PurePath(name).name).write_bytes(base64.b64decode(text))
            print(name)


if len(sys.argv) == 2:
    show(sys.argv[1])
else:
    read(sys.argv[1], sys.argv[2])
