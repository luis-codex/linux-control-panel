# Contributing

Thanks for taking a look. Issues and pull requests are welcome in English or Spanish. Code comments,
the interface and the guide are in Spanish; names in the code are in English.

## Set up

```sh
git clone https://github.com/luis-codex/linux-control-panel
cd linux-control-panel
cargo run -- demo
```

The first build compiles GPUI and takes several minutes. `.cargo/config.toml` limits it to six jobs
because linking GPUI with one job per core runs out of memory on a 16 GB machine.

`demo` opens every piece with sample data. `cargo run -- --demo` puts the real bar on your screen,
also with sample data, so you can work on it without changing your network or your volume.

## Before you open a pull request

```sh
cargo fmt -- --check && cargo clippy --all-targets -- -D warnings && cargo test
```

CI runs the same three. If you changed something you can see or click, run the bench too. It needs
`sway`, `grim`, `slurp`, `wtype`, `wev`, `jq` and `libnotify`:

```sh
cargo build --bins --examples
scripts/shoot-sway.sh /tmp/bench
```

It uses its own compositor, its own D-Bus and sample data, so your session stays as it is.

## Where things go

| Layer | Rule |
| --- | --- |
| `src/domain` | Plain Rust. No GPUI, no files, no processes, no network. It defines a port (a trait) for each service and an in-memory double in `domain/memory` |
| `src/infra` | Implements the ports. Anything that comes from outside is validated here |
| `src/ui` | Draws and reacts. It knows the ports, never an adapter |
| `src/main.rs` | The only place that joins ports with adapters |

## Add a control

1. Define its port and its rules in `src/domain`, with tests.
2. Add its in-memory double in `src/domain/memory`. The demo and the interface tests need it.
3. Write the adapter in `src/infra`. If its tool is missing, return an error: the control will show
   as unavailable and the rest keeps working.
4. Connect both in `src/main.rs` and draw it in `src/ui`.

Keep one change per pull request and say how you checked it. A screenshot helps when it can be seen.
