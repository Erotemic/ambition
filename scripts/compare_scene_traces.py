"""Show a scene trace or compare the choices in two traces."""

import argparse
import csv
from itertools import zip_longest


def load(path):
    with open(path, encoding="utf-8") as file:
        return list(csv.DictReader(file, delimiter="\t", quoting=csv.QUOTE_NONE))


def choices(rows):
    return ((index, (row["scene"], row["text"])) for index, row in enumerate(rows)
            if row["kind"] == "choice")


def show(label, row):
    if row is None:
        print(f"{label}  (end)")
        return
    print(f'{label}  {row["tick"]:>7}  {row["room"]}  {row["scene"]}  {row["text"]}  {row["facts"]}')


def compare(left, right):
    start_a = start_b = 0
    for a, b in zip_longest(choices(left), choices(right)):
        if a and b and a[1] == b[1]:
            start_a, start_b = a[0] + 1, b[0] + 1
            continue
        print("First different choice")
        show("A", left[a[0]] if a else None)
        show("B", right[b[0]] if b else None)
        # One path can omit the choice completely. Start after the last common one.
        later = {}
        for row in right[b[0] + 1 if b else start_b:]:
            if row["kind"] == "start":
                later.setdefault(row["scene"], row)
        for row in left[a[0] + 1 if a else start_a:]:
            if row["kind"] == "start" and row["scene"] in later:
                print("Next shared scene")
                show("A", row)
                show("B", later[row["scene"]])
                return
        print("No later shared scene.")
        return
    print("The recorded choices agree.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("left")
    parser.add_argument("right", nargs="?")
    args = parser.parse_args()
    left = load(args.left)
    if args.right:
        compare(left, load(args.right))
    else:
        print("   tick  room                        event     speaker                  text")
        for row in left:
            speaker = row["name"] or row["speaker"]
            detail = row["text"] if row["text"] != "-" else row["scene"]
            if row["kind"] == "state":
                detail = row["facts"]
            elif row["kind"] == "travel":
                active = [part for part in row["cast"].split(" | ") if " ->" in part or "Vec2(" in part]
                detail = " | ".join(active) or "No active orders"
            print(f'{row["tick"]:>7}  {row["room"]:<26}  {row["kind"]:<8}  {speaker:<23}  {detail}')
