#!/usr/bin/env python3
"""Query the per-bank ROM map."""

import argparse
import json
from pathlib import Path


def parse_hex(value):
    return int(value.removeprefix("$"), 16)


def parse_range(value):
    start, end = value.split("-", 1)
    return parse_hex(start), parse_hex(end)


def main():
    # DRAFT:
    parser = argparse.ArgumentParser(description="List ROM allocations and their sizes in bytes.")
    # DRAFT:
    parser.add_argument("--bank", type=parse_hex, help="Hexadecimal bank, e.g. A0")
    bounds = parser.add_mutually_exclusive_group()
    # DRAFT:
    bounds.add_argument("--address", type=parse_hex, help="Hexadecimal SNES address")
    # DRAFT:
    bounds.add_argument("--range", type=parse_range, metavar="START-END", help="Inclusive hexadecimal SNES range")
    owner = parser.add_mutually_exclusive_group()
    # DRAFT:
    owner.add_argument("--writer", "--file", help="Exact ASM filename or Rust context name")
    # DRAFT:
    owner.add_argument("--free", action="store_true", help="Show only explicitly free ranges")
    # DRAFT:
    parser.add_argument("--min-size", type=lambda s: int(s, 0), default=0, help="Minimum bytes, e.g. 256 or 0x100")
    args = parser.parse_args()

    low, high = args.range or (0, 0xFFFFFF)
    if args.address is not None:
        low = high = args.address
    if low > high:
        # DRAFT:
        parser.error("Range start exceeds end")
    directory = Path(__file__).resolve().parents[1] / "patches" / "rom_map"
    for path in sorted(directory.glob("bank_*.json")):
        bank = int(path.stem.removeprefix("bank_"), 16)
        if args.bank is not None and bank != args.bank:
            continue
        if not (low >> 16) <= bank <= (high >> 16):
            continue
        for entry in json.loads(path.read_text()):
            start = parse_hex(entry["start"])
            end = parse_hex(entry["end"])
            size = end - start + 1
            if end < low or start > high or size < args.min_size:
                continue
            writers = entry["writers"]
            if args.free and writers:
                continue
            if args.writer is not None and args.writer not in writers:
                continue
            label = ", ".join(writers) or "[FREE]"
            if description := entry.get("description"):
                label += f" ({description})"
            print(f"{entry['start']}-{entry['end']}  ${size:04X}  {label}")


if __name__ == "__main__":
    main()
