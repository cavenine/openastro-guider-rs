"""Join synthetic daemon observations and compare the pre-dispatch interval."""

import json
import sys
from pathlib import Path

from oracle import require_assertions


def main():
    require_assertions()
    work = Path(sys.argv[1])
    frames = {}
    moves = {}
    image_rows = {}
    move_rows = {}
    copies = []
    lastid = 0
    with (work / "trace").open("rb") as src:
        while line := src.readline():
            kind, number, *payload = line.decode("ascii").split()
            n = int(number)
            if kind == "F":
                image, width, height, ready, copied = map(int, payload)
                assert (
                    ready <= copied
                    and image > lastid
                    and n not in frames
                    and (width, height) == (640, 480)
                )
                lastid = image
                pixels = src.read(2 * width * height)
                assert len(pixels) == 2 * width * height and any(pixels)
                image_rows[n] = line + pixels
                frames[n] = (ready, copied)
                (work / f"{n}.u16").write_bytes(pixels)
                copies.append(copied - ready)
            else:
                assert kind == "M" and n not in moves
                move_rows[n] = line
                moves[n] = payload

    events = [json.loads(s) for s in (work / "events.jsonl").read_text().splitlines()]
    steps = [e for e in events if e["Event"] == "GuideStep"]
    assert len(steps) >= 6 and len(steps) == len(moves), (len(steps), frames.keys(), moves.keys())
    assert list(moves) == list(frames) == [s["Frame"] for s in steps], (frames.keys(), moves.keys())
    if (work / "live").exists():
        with (work / "live").open("rb") as stream:
            for n in frames:
                pair = image_rows[n] + move_rows[n]
                assert stream.read(len(pair)) == pair, f"SHADOW-007 stream differs at frame {n}"
            assert not stream.read(1)
        print("Restarted reader matched every byte of the shutdown trace")
    commands = []
    rows = []
    delays = []
    previous = 0
    for step in steps:
        n = step["Frame"]
        ready, copied = frames[n]
        start, x, y, ax, ay, rx, ry, sx, sy, dx, dy, mx, my, *values = moves[n]
        assert previous <= ready <= copied <= int(start)
        prior = int(start)
        for axis, index in [("RA", 0), ("DEC", 5)]:
            req, limited, before, after, status = map(int, values[index : index + 5])
            assert prior <= before <= after and status == 0, (n, axis, prior, before, after, status)
            if index == 0:
                delays.append(before - ready)
            prior = after
            duration = step.get(axis + "Duration", 0)
            assert abs(limited) == duration, (n, axis, limited, duration)
            if duration:
                direction = (3 if limited > 0 else 2) if axis == "RA" else (1 if limited > 0 else 0)
                assert step[axis + "Direction"] == ["North", "South", "East", "West"][direction]
                commands.append({"direction": direction, "duration": duration})
        previous = prior
        rows.append(
            ",".join(
                [
                    str(n),
                    x,
                    y,
                    ax,
                    ay,
                    rx,
                    ry,
                    values[0],
                    values[5],
                    values[1],
                    values[6],
                    sx,
                    sy,
                    dx,
                    dy,
                    mx,
                    my,
                ]
            )
        )
    pulses = json.loads((work / "pulses.json").read_text())["pulses"]
    assert len(commands) >= 3 and pulses[-len(commands) :] == commands, (
        commands,
        pulses[-len(commands) :],
    )
    (work / "moves.csv").write_text("\n".join(rows) + "\n")
    print(
        f"{len(frames)} images, {len(moves)} decisions, {len(commands)} pulses verified, max copy {max(copies)} ns, max ready to RA plan {max(delays)} ns"
    )

    (work / "timing.json").write_text(
        json.dumps(dict(copy_ns=copies, decision_ns=delays, commands=commands))
    )


if __name__ == "__main__":
    main()
