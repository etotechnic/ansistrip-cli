# ansistrip-cli

`ansistrip-cli` removes ANSI escape sequences from captured terminal output and
counts what it removed. It reads one line at a time through a `BufReader`, so a
large log streams past without being loaded into memory.

```
$ cargo run --quiet -- sample.log
```

Given `sample.log` (escape bytes written here as `\x1b`):

```
\x1b[32mINFO\x1b[0m  worker started
\x1b[33mWARN\x1b[0m  retry 1 of 3
```

stdout carries the cleaned text:

```
INFO  worker started
WARN  retry 1 of 3
```

stderr carries the summary:

```
source: sample.log
bytes in: 61
bytes out: 27
sequences: 4
removed: 34 bytes (55.7%)
```

## How it works

The scanner is a five state machine over raw bytes: plain text, `ESC`, CSI
(`ESC [ ... final`), OSC (`ESC ] ... BEL` or `ESC \\`), and the one byte
lookahead that separates an OSC terminator from another payload byte.

State survives buffer boundaries, so a sequence split across two `read_until`
calls is still removed exactly once. The scanner never validates UTF-8: visible
bytes are copied verbatim and decoding is left to whatever reads stdout.

## Options

| flag | effect |
| --- | --- |
| `-q`, `--quiet` | suppress the stderr summary |
| `-c`, `--count` | print only the number of sequences removed |
| `-h`, `--help` | print usage and exit |

A path of `-` reads stdin. Exit codes are `0` for success, `1` for an I/O
failure, and `2` for bad usage.

```
$ cargo run --quiet -- --count sample.log
4
```

## Output notes

The summary lists input bytes, output bytes, complete sequences, and the share
of the stream that was removed. Sequences still open at end of file are counted
as `unterminated`; that line is omitted when the count is zero.

## Project layout

```
src/main.rs    argument parsing and the streaming loop
src/scan.rs    the byte level scanner and its unit tests
src/report.rs  summary formatting
```

## Development and tests

```
$ cargo test
$ cargo check --all-targets
```

Tests sit beside the code they exercise: chunk splits, OSC titles, plain text,
and unterminated tails.

## Limitations

Two byte escapes such as `ESC (B` are removed without interpreting the
intermediate byte. C1 control sequences (`0x9b`) are passed through untouched,
because captures from `script` and `tmux` use the seven bit `ESC` form. A
sequence that spans a newline consumes that newline with the rest of the
sequence.

## License

MIT. See `LICENSE`.
