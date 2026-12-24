# ambition_sfx_pack

One-shot tool that packs the output of `tools/ambition_sfx_renderer/`
into a single binary `.sfxbank` file consumed by the Rust-side
`ambition_sfx_bank` crate.

Stdlib-only Python; no install required.

## Usage

To update the bank that the game uses, run `./scripts/regen/sfx.sh`. It renders
the cues, runs this tool, and publishes the bank.

To pack a bank by hand for inspection:

```bash
python3 tools/ambition_sfx_pack/pack.py \
  --input tools/ambition_sfx_renderer/output --output /tmp/sfx.bank --dump
```

- `--input` and `--output` are required. The input must hold rendered cues.
- `--cue-list` limits the bank to a JSON list of cue IDs.
- `--dump` also writes `sfx.bank.txt` beside the bank for inspection.

## Format

See the docstring at the top of `pack.py` for the binary layout.
The Rust reader is `crates/ambition_sfx_bank/`.
