# Tuning and testing tools

A separate Cargo package that uses the engine as a library. Build in this folder:

```
cargo build --release
```

The engine's `.cargo/config.toml` applies here too (target x86-64-v3). Generated data
belongs in `tools/data/`, which git ignores.

## Tuning the evaluation weights (Texel tuning)

1. Generate self-play data with the current engine:

   ```
   target/release/datagen data/new.txt 40000 8 5000 ../src/book/openings.tsv
   ```

   Arguments: output file, games, threads, nodes per move, openings. 40000 games give about
   2.8 million quiet positions (`fen | result | search score`) in about 40 minutes on 8 threads.

2. Tune, starting from the weights in `src/evaluation/params.rs`:

   ```
   target/release/tune data/new.txt 1500 data/params.rs
   ```

   It minimizes the error of predicting 0.5 * game result + 0.5 * sigmoid(K * search score)
   with Adam. Weights used in fewer than 5000 positions keep their value, and the middlegame
   weights of the king distance terms stay at 0. Copy the result to `src/evaluation/params.rs`.

3. Always confirm the new weights in games (below). A lower tuning error alone did not
   reliably mean a stronger engine; data from the current engine mattered most.

New evaluation terms need an entry in `write_params` in `tune.rs`.

`evalbench DATA_FILE` measures the time of one static evaluation.

## Matches

`match.py` plays two engine executables against each other (needs `pip install chess`):

```
python match.py new.exe old.exe ../src/book/openings.tsv 200 2 0.02 4
```

200 opening pairs (400 games, each opening with both colors) at 2s + 0.02s, 4 games at a
time. The Elo interval of 400 games is about +-25. `NEW_OPTS="Threads=2"` sets UCI options
of the new engine, `SEED=2` picks other openings.
