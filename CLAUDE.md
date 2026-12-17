# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

Nifri is a voice and screen computer-use agent ("talk, it clicks"), forked and renamed from the open-source `freefall` project. It is a monorepo with one **brain** (Python, plans) and one **client per OS** (captures the screen, reads accessibility, posts input). They talk over one WebSocket protocol.

```
src/nifri/        Python brain (the `nifri` CLI)
tests/            brain tests (pytest, ~220 files)
app/              macOS client: Swift package (NifriApp, NifriCore, NifriClient, nifri-client headless, FixtureApp)
clients/          Rust workspace: protocol, core, windows, linux, and brain/{gate,lines,pycompat} (Rust port of parts of the brain)
protocol/         nifri-protocol.v1.json, the wire contract (JSON Schema 2020-12)
docs/             the project's static website (GitHub Pages, install.sh)
scripts/          install.sh, DMG build, benchmarks, CI helpers (scripts/ci/)
```

Repository: https://github.com/iconedorsarl/nifri. Website: `docs/` on GitHub Pages (https://iconedorsarl.github.io/nifri/, French page in `docs/fr/`). Nifri ships for **Windows only** for now: pushing a `v<pyproject version>` tag runs `.github/workflows/release.yml`, which builds the MSI on CI and creates a draft release. The macOS and Linux clients stay in the tree and in CI, but are not released.

The Windows app is `clients/windows/src/bin/app.rs` + `src/gui/` (Win32, Direct2D, DirectWrite through the pinned `windows` crate: window, on-screen companion, consent and confirmation prompts) over `src/app_session.rs` (OS-neutral: session events into plain-language steps, tested). `nifri-app --fake` runs it on the fake backends; `--show-in-captures` lets screenshots see Nifri's windows (they are hidden from captures by default). The MSI puts `nifri-app.exe` next to `nifri-windows.exe` in `bin\`; the Start menu entry "Nifri" opens the app.

## Commands

The Makefile assumes a POSIX shell and `.venv/bin/python`. On Windows use the venv's `Scripts` path and run pytest/cargo directly:

```powershell
py -3.12 -m venv .venv
.\.venv\Scripts\python.exe -m pip install -e ".[dev]"
.\.venv\Scripts\python.exe -m pytest -p no:cacheprovider                                   # all brain tests
.\.venv\Scripts\python.exe -m pytest -p no:cacheprovider tests/test_providers.py::test_name  # one test
```

macOS/Linux equivalents: `make venv`, `make test-brain`, `make test` (Python + Swift).

Other targets (see `make help`):
- `make demo` — scripted dry run, no key (`nifri run --provider fake:demo --decider local --text "..."`)
- `make brain` — `nifri serve` on `ws://127.0.0.1:8765/v1/session`
- `make doctor` — permissions, keys, models in plain words
- `make test-clients` — every Rust client test (end-to-end against the real brain with the fake model; needs `NIFRI_PYTHON`)
- `make test-windows` / `make test-linux` — one Rust crate (`cargo test --locked --manifest-path clients/Cargo.toml -p nifri-windows [test_name]`)
- `make check-windows` / `make check-linux` — type-check the real OS backends from any OS (pinned toolchain 1.98.1 + rustup target)
- `make test-protocol` — the schema against the Python brain, Swift client and Rust clients
- `make test-gate-parity`, `make test-lines-parity` — Rust brain crates vs the Python gate/parser fixtures
- `app/scripts/test.sh [--filter SomeTests]` — Swift tests (macOS only; use this, not plain `swift test`)
- `make fmt` — ruff fix + format, cargo fmt
- `make ci` — the merge gate: ruff check/format, cargo fmt, protocol schema, pytest with coverage floor (macOS), clippy `-D warnings` (incl. Windows target), Swift, gitleaks, pip-audit, cargo-deny, workflow policy, leak and conflict scans

Ruff: line length 120, rules `E4,E7,E9,F,B,PLE`. mypy is report-only. Line endings are LF (`.gitattributes`); only `*.cmd`/`*.bat` are CRLF. Shell scripts must keep their executable bit (`git update-index --chmod=+x` when adding one from Windows).

## Architecture

**Request flow** (see the mermaid diagram in README "How it works"): screen frames (change-gated, timestamped) and voice (partial transcripts) → a fast **decider** answers bounded questions (is this speech for me, is the step done, is this risky, is the plan stale) → the **planner** model streams *one command per line* (`click`, `type`, `press`, `drag`, `scroll`, ...) → each complete line goes through the **safety gate** → the **executor** posts OS input (or prints it in dry-run) → fresh frames flow back.

Key modules in `src/nifri/`:
- `brain/loop.py` — the planner loop: streams the model, parses each finished line, pushes it onto a dispatch queue while the model keeps writing; one dispatcher runs safety → executor in order.
- `commands.py` — the command-line grammar the planner writes. `instant.py` — commands that run with no model ("scroll down", "open Safari", "again").
- `safety/gate.py` — allow / confirm / deny every command: hard deny rules, always-confirm rules (deletes, quit/close, send shortcuts, multi-line typing), decider risk score with a heuristic fallback, and a floor for risky target names ("Send", "Pay"). `safety/killswitch.py` is Esc-twice.
- `act/executor.py` — the only path from commands to OS input; backends in `act/` (`quartz.py`, `ax.py` macOS, `windows.py`).
- `providers/` — planner adapters selected by a `vendor:model` string (registry `VENDORS` in `providers/__init__.py`); `decide/` — decider backends; `live/` — always-on realtime "Live mode"; `server/` — `nifri serve` WebSocket brain (`session.py`: one app, one task store, at most one acting turn); `mcp/` — `nifri mcp`.
- `config.py` — config (`~/.config/nifri/config.toml`, `nifri.toml`) and `DEFAULT_KEY_ENVS`.

**Modes**: Dry-run (default; plan, post nothing), Background (act in the target app via accessibility, pointer never moves), Drive (real mouse/keyboard), Guide (explain/point/draw; clients refuse every acting command themselves).

**Protocol changes**: edit `protocol/nifri-protocol.v1.json` first, then the brain, Swift (`Protocol.swift`) and Rust clients, then `make test-protocol`. Unknown fields are rejected (`additionalProperties: false`), so a field added on one side only fails tests.

**Rust brain port**: safety fixes land in the Python gate first. After changing the Python gate, regenerate the parity fixture, run `make test-gate-parity`, and list cases where Python is now stricter in `clients/brain/gate/tests/pending_rust.json`.

## Rules (from CONTRIBUTING.md)

1. Tests stay offline: no network, no real screen capture or input. Use `providers/fake.py`, `decide/fake.py`, `httpx.MockTransport`, synthetic frames, loopback-only test servers.
2. Dry-run stays the default. Anything that injects input goes through `act/executor.py`, the safety gate and the kill switch.
3. No vendor SDKs: providers are thin httpx clients following `providers/base.py` (`create(model, config)`, set `self.timing`, never put keys in errors).
4. No remote telemetry; local JSONL only.
5. Exact version pins for every dependency (`==` in pyproject, `=x.y.z` in Cargo.toml, `--locked`), with a comment saying why. Lock files `scripts/brain-lock*.txt` hold hashes for the shipped brains.
6. Keep Win32 calls behind platform checks. A brain test that cannot pass on Windows yet is skipped by name in `tests/conftest.py` (`WINDOWS_KNOWN_FAILURES`) with its reason, never the whole job.
7. macOS Swift views use `@ViewState`, never bare `@State` (fails to build under Command Line Tools; checked by `make ci-swift-lint`).
8. `BENCHMARKS.md` is generated (`make bench-report`); never edit it by hand. Never lower `COV_FLOOR` in the Makefile.

Adding a provider: `providers/<vendor>.py` with `create(model, config)`, register in `providers/__init__.py` `VENDORS`, key env var in `config.py` `DEFAULT_KEY_ENVS`, mocked streaming test in `tests/test_providers.py`. Adding a decider: implement `decide/base.py`'s `Decider` in `decide/<name>.py`, register in `decide/__init__.py`.
