# Contributing

Bug reports, translations of the interface and code are welcome. For something large, open an issue first so that we agree on the direction. Issues in English or Portuguese are both fine.

## Working on the code

[docs/architecture.md](docs/architecture.md) explains the parts. The build instructions are in the [README](README.md#build-from-source).

```sh
cargo run --release -- film.mkv
cargo fmt -p legendar
cargo clippy --release --all-targets -p legendar --no-deps -- -D warnings
cargo test --release
cargo test --release -- --ignored   # real models and mpv; downloads about 1.2 GB once
```

Always use `--release`: speech recognition is far too slow without optimizations.

- `assets/ui/` is compiled into the program, so rebuild after changing it. mpv runs Lua 5.1 or 5.2.
- `vendor/tinyasr` is an unmodified copy. Fixes belong [upstream](https://github.com/dkaraush/tinyasr).
- The player should stay simple. A new button needs a good reason; a new mpv option probably belongs in the user's `mpv.conf`.

## Adding a language to the interface

Copy the `en` block of `WORDS` in [`assets/ui/legendar.lua`](assets/ui/legendar.lua), translate it, and name the block with the language code (`de`, `fr`…). It is used when the system is in that language.

## Adding or updating models

Edit `scripts/update-models.py` and run it: it pins each file to a revision and records its checksum in `models.json`. In the pull request, say how you compared the new model with the old one, and check that its license allows redistribution and commercial use.

## Licensing

Contributions are accepted under the [Apache License 2.0](LICENSE).
