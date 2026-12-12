#!/usr/bin/env python3
"""Builds src/book/masters.tsv, the opening book from master games (feature `masters-book`).

The source is the lichess Masters database (over-the-board games of players rated 2200+
FIDE), read through the lichess opening explorer API: https://explorer.lichess.ovh/masters

The script walks the tree of positions from the start position, one request at a time:
- A position is looked up if the move to it was played in at least EXPAND_MIN master games
  (SHALLOW_MIN in the first SHALLOW_PLIES plies, so rare first moves such as 1.g4 still get
  an answer), up to MAX_PLY plies. Positions reached by another move order are looked up once.
- A move is in the book if the masters played it in at least 1/50 of the games of its
  position (the engine plays no rarer moves, see MIN_SHARE in src/book.rs), or if the
  position after it is looked up.

Output: one line per row, `<weight>\t<moves in UCI>`. The weights of all rows through a
move add up to how often the masters play that move in that position (scaled down along
the line, so transpositions do not count twice).

Needs python-chess. Usage: python tools/masters_book.py src/book/masters.tsv
"""

import json
import sys
import time
import urllib.error
import urllib.request
from collections import deque

import chess

API = "https://explorer.lichess.ovh/masters"
MAX_PLY = 20
EXPAND_MIN = 500
SHALLOW_PLIES = 2
SHALLOW_MIN = 100
MIN_SHARE = 50


def query(moves):
    """Move statistics of the position after `moves` (UCI), retried after rate limiting."""
    url = f"{API}?topGames=0&moves=20&play={','.join(moves)}"
    request = urllib.request.Request(url, headers={"User-Agent": "chess-engine-book-builder"})
    for attempt in range(10):
        try:
            with urllib.request.urlopen(request, timeout=30) as response:
                return json.load(response)
        except urllib.error.HTTPError as e:
            # The API asks to wait a full minute after a 429.
            time.sleep(60 if e.code == 429 else 5 * (attempt + 1))
        except (urllib.error.URLError, TimeoutError):
            time.sleep(5 * (attempt + 1))
    raise RuntimeError(f"no answer for {url}")


def games(stats):
    return stats["white"] + stats["draws"] + stats["black"]


def main():
    out = sys.argv[1]
    rows = []  # (weight, moves)
    looked_up = {chess.Board().epd()}
    # (moves, board, weight this line carries)
    queue = deque([([], chess.Board(), None)])
    requests = 0
    while queue:
        moves, board, weight = queue.popleft()
        data = query(moves)
        requests += 1
        total = games(data)
        if weight is None:
            weight = total
        # Scale from game counts of this position to the weight of this line.
        scale = weight / total
        ply = len(moves)
        kept = 0
        for stats in data["moves"]:
            count = games(stats)
            move = board.parse_uci(stats["uci"])  # also turns castling e1h1 into e1g1
            child = board.copy()
            child.push(move)
            line = moves + [move.uci()]
            minimum = SHALLOW_MIN if ply < SHALLOW_PLIES else EXPAND_MIN
            expand = count >= minimum and ply + 1 < MAX_PLY and child.epd() not in looked_up
            if not expand and count * MIN_SHARE < total:
                continue
            kept += count
            child_weight = count * scale
            if expand:
                looked_up.add(child.epd())
                queue.append((line, child, child_weight))
            else:
                rows.append((max(1, round(child_weight)), line))
        own = round((total - kept) * scale)
        if moves and own > 0:
            rows.append((own, moves))
        if requests % 100 == 0:
            print(f"{requests} positions, ply {ply}, {len(queue)} queued, {len(rows)} rows",
                  file=sys.stderr, flush=True)
    rows.sort(key=lambda row: row[1])
    with open(out, "w", newline="\n") as f:
        for weight, line in rows:
            f.write(f"{weight}\t{' '.join(line)}\n")
    print(f"done: {requests} positions looked up, {len(rows)} rows", file=sys.stderr)


if __name__ == "__main__":
    main()
