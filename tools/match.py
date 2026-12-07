"""Quick engine match: new vs old, openings from the lichess table, each played with both colors.

usage: match.py NEW_EXE OLD_EXE OPENINGS_TSV PAIRS BASE_SECONDS INC_SECONDS WORKERS
  e.g. match.py new.exe old.exe ../src/book/openings.tsv 200 2 0.02 4  (400 games at 2s+0.02s)

Environment:
  NEW_OPTS="Threads=2,Hash=64"  UCI options for the new engine only (integer values)
  SEED=2                        another random set of openings (default 1)

Needs python-chess (pip install chess). Prints the score and an Elo estimate with a
95 % interval every 50 games.
"""
import math
import os
import random
import sys
import time
import concurrent.futures as cf

import chess
import chess.engine

new_exe, old_exe, book = sys.argv[1], sys.argv[2], sys.argv[3]
pairs, base, inc, workers = int(sys.argv[4]), float(sys.argv[5]), float(sys.argv[6]), int(sys.argv[7])

rows = [r.rstrip("\n").split("\t")[2].split() for r in open(book, encoding="utf-8")]
rows = sorted({tuple(r[:8]) for r in rows if len(r) >= 8})
random.seed(int(os.environ.get("SEED", "1")))
openings = random.sample(rows, pairs)


def play(opening, new_white):
    """Returns the score of the new engine (1, 0.5, 0)."""
    white = chess.engine.SimpleEngine.popen_uci(new_exe if new_white else old_exe)
    black = chess.engine.SimpleEngine.popen_uci(old_exe if new_white else new_exe)
    engines = {chess.WHITE: white, chess.BLACK: black}
    for engine in engines.values():
        if "OwnBook" in engine.options:
            engine.configure({"OwnBook": False})
    # NEW_OPTS="Threads=2,Hash=64": UCI options of the new engine only.
    new_engine = white if new_white else black
    for opt in filter(None, os.environ.get("NEW_OPTS", "").split(",")):
        name, value = opt.split("=")
        new_engine.configure({name: int(value)})
    board = chess.Board()
    for mv in opening:
        board.push_uci(mv)
    clock = {chess.WHITE: base, chess.BLACK: base}
    result = None
    try:
        while not board.is_game_over(claim_draw=True) and board.ply() < 400:
            side = board.turn
            limit = chess.engine.Limit(white_clock=clock[chess.WHITE], black_clock=clock[chess.BLACK],
                                       white_inc=inc, black_inc=inc)
            start = time.perf_counter()
            played = engines[side].play(board, limit)
            clock[side] -= time.perf_counter() - start
            if clock[side] < 0:
                result = "0-1" if side == chess.WHITE else "1-0"
                break
            clock[side] += inc
            board.push(played.move)
        if result is None:
            result = board.result(claim_draw=True)
            if result == "*":
                result = "1/2-1/2"
    finally:
        white.quit()
        black.quit()
    if result == "1/2-1/2":
        return 0.5
    new_won = (result == "1-0") == new_white
    return 1.0 if new_won else 0.0


def elo(score):
    score = min(max(score, 1e-6), 1 - 1e-6)
    return -400 * math.log10(1 / score - 1)


results = []
with cf.ThreadPoolExecutor(workers) as pool:
    jobs = [pool.submit(play, op, color) for op in openings for color in (True, False)]
    for i, job in enumerate(cf.as_completed(jobs), 1):
        results.append(job.result())
        if i % 50 == 0 or i == len(jobs):
            n = len(results)
            w = results.count(1.0)
            d = results.count(0.5)
            l = results.count(0.0)
            mean = sum(results) / n
            var = sum((r - mean) ** 2 for r in results) / n
            err = 1.96 * math.sqrt(var / n)
            print(f"{n} games  +{w} ={d} -{l}  score {mean:.3f}  "
                  f"elo {elo(mean):+.0f} [{elo(mean - err):+.0f}, {elo(mean + err):+.0f}]", flush=True)
