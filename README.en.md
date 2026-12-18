<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/nifri-logo-dark.png">
    <source media="(prefers-color-scheme: light)" srcset="assets/nifri-logo-light.png">
    <img src="assets/nifri-logo-light.png" alt="Nifri" width="320">
  </picture>
</h1>

Version française : [README.md](README.md)

<p align="center">
  <a href="https://github.com/iconedorsarl/nifri/actions/workflows/ci.yml"><img src="https://github.com/iconedorsarl/nifri/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="License: MIT"></a>
  <img src="https://img.shields.io/badge/Windows-x64-0078D4" alt="Windows x64">
</p>

<p align="center"><b>The open-source alternative to OpenAI Skydive. Talk, it clicks.</b></p>

<p align="center">
  <img src="assets/nifri-hook-talk-small.gif" alt="A real run on Windows: the Nifri window opens, the Nifri companion thinks, flies to a shopping list window, types &quot;Milk, eggs, bread, coffee&quot; and shows Done." width="600">
</p>

Nifri is a screen agent for Windows. You type what you want done, and Nifri looks at the screen and clicks and types in your apps for you. It works with the model you choose: OpenAI, Anthropic, Google Gemini, OpenRouter, DeepSeek, or a model running on your own PC. It asks before anything you cannot undo, and Esc twice stops it.

Nifri ships for Windows only for now. The macOS and Linux clients are in this repository but are not released ([Other platforms](#other-platforms)).

## Install

1. Download `Nifri-windows-x64.msi` from the [releases page](https://github.com/iconedorsarl/nifri/releases) (64-bit Windows).
2. Run it. The installer is **not code-signed yet**, so Windows SmartScreen warns that it is from an unknown publisher. Click **More info**, then **Run anyway**. If you would rather not, [build it from source](#build-from-source-on-windows).
3. Open **Nifri** from the Start menu.

The MSI installs to `C:\Program Files\Nifri`: the app (`bin\nifri-app.exe`), a command-line client (`bin\nifri-windows.exe`) and the brain, which plans the steps (Python, bundled; nothing else to install). The app starts the brain by itself for each task and stops it when the task ends. A second Start menu entry, **Nifri (terminal)**, asks for tasks in a console and runs them as dry runs. Uninstall from Settings > Apps.

## First run

Nifri needs a model. Until you set one up, use the offline demo model, `fake:demo`. It is scripted, needs no key and no network, and nothing leaves your PC.

Create `%USERPROFILE%\.config\nifri\config.toml` with one line:

```toml
provider = "fake:demo"
```

Or set the user environment variable `NIFRI_PROVIDER` to `fake:demo`. Then open Nifri, keep **Dry-run**, type anything and press Enter. Nifri plans a few steps and shows where it would click, and clicks nothing.

**Add a real model.** Put the model in `config.toml` and its key in a user environment variable. For example, for the default model through OpenRouter:

```toml
provider = "openrouter:anthropic/claude-haiku-5.5"
```

```powershell
setx OPENROUTER_API_KEY "sk-or-..."
```

Close Nifri and open it again so its brain sees the new variable. Other keys: `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `GEMINI_API_KEY`, `DEEPSEEK_API_KEY` ([Models](#models)). Nifri reads keys from the environment when it calls the provider and never writes them to files or logs. If the key is missing, the first step in the Nifri window says which variable to set.

## The app

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/nifri-readme-hero-dark.png">
    <source media="(prefers-color-scheme: light)" srcset="assets/nifri-readme-hero-light.png">
    <img src="assets/nifri-readme-hero-light.png" alt="Nifri on Windows. Left, a Shopping list window with the Nifri companion paused on its text field and a label: Type &quot;Milk / Eggs / Bread / Coffee&quot;? Right, the Nifri window in Background mode, working in the app powershell, lists its steps and asks: Type &quot;Milk / Eggs / Bread / Coffee&quot;? with the buttons No and Yes, do it.">
  </picture>
</p>

- **Ask.** While Nifri runs, **Ctrl+Space** brings its window forward from any app. Type what you want ("Add milk, eggs, bread and coffee to my shopping list") and press Enter. The Windows app takes typed requests only; it has no voice input yet.
- **Follow.** The **Now** card lists each step in plain words while it happens, and ends with Done or what went wrong.
- **The companion.** The Nifri mark flies to where Nifri is about to act, with a label: Thinking, Working, Waiting for you, Done or Error.
- **Answer.** Before your screen is first shared with a hosted model, Nifri asks (**Share** / **Not now**). Before a risky step it asks again (**Yes, do it** / **No**) with a countdown. See [Safety](#safety).
- **Stop.** Press **Esc twice**, or the stop button in the field.
- **Language.** The app is in French by default. For English, run `nifri-app.exe --lang en` or set the environment variable `NIFRI_LANG=en`; the brain the app starts then answers in the same language.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/nifri-app-window-dark.png">
    <source media="(prefers-color-scheme: light)" srcset="assets/nifri-app-window-light.png">
    <img src="assets/nifri-app-window-light.png" alt="The Nifri window after a finished task in Background mode: the request &quot;Add milk, eggs, bread and coffee to my shopping list&quot;, then the steps Asked, Nothing goes to a hosted service, You agreed to share your screen for this task, I'll add it to your list, Click at 320, 160, Type &quot;Milk, eggs, bread, coffee&quot;, and Done." width="290">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/nifri-app-confirm-dark.png">
    <source media="(prefers-color-scheme: light)" srcset="assets/nifri-app-confirm-light.png">
    <img src="assets/nifri-app-confirm-light.png" alt="The Nifri window waiting for an answer: a confirmation box asks Type &quot;Milk / Eggs / Bread / Coffee&quot;?, says it cannot be undone and how many seconds Nifri waits, with the buttons No and Yes, do it." width="290">
  </picture>
</p>

### Modes

Pick a mode under the text field. Dry-run is the default.

<p align="center">
  <img src="assets/nifri-feature-modes-en.png" alt="Three modes. Dry-run shows what it would do and clicks nothing. Background works inside the target app and your pointer never moves. Guide points and explains, and Nifri does not click. Esc twice stops everything in any mode.">
</p>

| Mode | What it does | Your pointer |
|---|---|---|
| Dry-run | Plans the steps and shows the companion where it would act. Clicks and types nothing. | untouched |
| Background | Works inside the app you pick in the **App** list, through UI Automation (press, focus, set text) or input sent to that app's window only. Only that app's windows are captured and sent to the model. | never moves |
| Guide | Points at the right spot with a label and can circle, highlight or draw an arrow. Never clicks or types: the client refuses every acting command in this mode. | never moves |

Drive mode (your real mouse and keyboard) exists in the brain but is not offered on Windows: the app and the command-line client both refuse it.

<p align="center">
  <img src="assets/nifri-app-states-light.png" alt="The Nifri companion in three states: Thinking, paused in amber while it waits for an answer to a confirmation, and Working.">
</p>

## Safety

- **Dry-run by default.** Nothing is clicked or typed until you pick Background.
- **Asks before sharing your screen.** The first time a task would send screen frames to a hosted service, Nifri names the service and asks. "Not now" sends nothing. Your answer is kept in `%USERPROFILE%\.nifri\client-consent.json`, and a new service asks again.
- **Asks before what you cannot undo.** Sending a message or email, deleting, buying or paying, entering credentials, typing several lines, and closing a window or quitting an app wait for **Yes, do it**. No answer before the countdown ends means No. These checks run in code on your PC, not in the model.
- **Esc twice stops everything.** Press it twice within one second. Esc may not reach Nifri while a window running as administrator has focus; click another window first.
- **Your input wins.** Touching the mouse or keyboard while Nifri works pauses it.
- **Nifri stays out of its own pictures.** The Nifri window and the companion are hidden from the screen captures the model sees.
- **Passwords stay out.** Password field values are never read or sent.
- **No telemetry.** Nothing is sent to the Nifri authors. Frames go only to the model provider you choose; use a local model if that is not acceptable.

Report vulnerabilities privately; see [SECURITY.md](SECURITY.md).

## What leaves your computer

While a task runs, Nifri sends the model you picked:

| What | When |
|---|---|
| Screen frames: the whole display in Dry-run and Guide; only the picked app's windows in Background | Once per planning step |
| The text of your request | With each task |
| Accessibility text (names of buttons and fields) of the app it works in, never password fields | Once per planning step |

The Windows app sends no audio. With a local model (Ollama, LM Studio, vLLM) and the offline decision model (`local`, the default on Windows unless you name another one in the config), nothing leaves your PC. The first step in the Nifri window always says where your screen goes ("Nothing goes to a hosted service" for a local model). More detail per provider: [What leaves your computer](https://iconedorsarl.github.io/nifri/what-leaves-your-computer/).

## Models

One `vendor:model` string picks the planner, in `config.toml` (`provider = "..."`) or `NIFRI_PROVIDER`.

| Provider string | Uses | Key |
|---|---|---|
| `openrouter:<model id>` | any model on OpenRouter, e.g. `openrouter:anthropic/claude-haiku-5.5` (the default) | `OPENROUTER_API_KEY` |
| `openai:<model>` | OpenAI Responses API, streamed | `OPENAI_API_KEY` |
| `anthropic:<model>` | Anthropic Messages API, streamed | `ANTHROPIC_API_KEY` |
| `gemini:<model>` | Google Gemini, streamed | `GEMINI_API_KEY` |
| `gemini-computer-use:<model>` | Gemini Computer Use, actions converted to commands | `GEMINI_API_KEY` |
| `deepseek:<model>` | DeepSeek Chat Completions, e.g. `deepseek:deepseek-flash` (`deepseek-v4-pro` cannot read images) | `DEEPSEEK_API_KEY` |
| `ollama:<model>`, `lmstudio:<model>`, `vllm:<model>`, `openai-compatible:<model>` | a local or self-hosted server | none, or `OPENAI_COMPATIBLE_API_KEY` |
| `chatgpt:` or `chatgpt:<model>` | your ChatGPT plan, no API key, through the Codex CLI you installed and signed in with (`codex login`), locked down to one tool that returns command lines | none |
| `fake:demo` | the scripted offline demo | none |

No vendor SDKs: every adapter is a thin HTTP client. Use another variable name for a key with `[keys]` in `config.toml`, for example `anthropic = "MY_CLAUDE_KEY"`.

The decision model (`decider`) answers quick yes/no questions (is the step done, is this risky). On Windows the brain uses the offline `local` checker unless you name another in `config.toml`, for example `decider = "openai:gpt-6-luna"` (OpenAI Decisions API) or `decider = "structured:<provider string>"`.

**Ollama-compatible endpoint with a Bearer key.** Set `OLLAMA_API_KEY` and the gateway's URL in `config.toml`:

```toml
[base_urls]
ollama = "http://127.0.0.1:12345/v1"
```

For a gateway on another host, use HTTPS. The key goes only to that address.

## How it works

<p align="center">
  <img src="assets/nifri-feature-how-it-works-en.png" alt="How Nifri works: the screen stream and your typed request go to a planner model that writes one command per line, a fast decision model answers quick questions, each line passes a safety gate and goes to the executor, which clicks and types in your Windows apps, and fresh frames flow back. Esc twice stops everything; touching the mouse or keyboard pauses it.">
</p>

```mermaid
flowchart LR
    S[Screen stream<br/>change-gated, timestamped] --> P
    R[Your request<br/>typed in the Nifri window] --> P
    D{Decision model<br/>done? risky? stale?} --> P
    P[Planner model<br/>one command per line] -->|each line as it is written| G
    D --> G
    G[Safety gate<br/>rules, risk, confirmation] --> E[Executor<br/>UI Automation, keys, clicks]
    E --> W[Your Windows apps]
    W -->|fresh frames| S
    U[You: Esc twice,<br/>mouse or keyboard] -.->|stop or pause| E
```

Nifri has two parts that talk over one local WebSocket (`ws://127.0.0.1:8765/v1/session`): the **brain** (Python) plans, and the **client** (Rust, the Windows app) captures the screen with Windows.Graphics.Capture, reads UI Automation and posts input. A brain the app starts serves only that app.

- **Continuous screen, not screenshot turns.** Only changed frames are sent, downscaled and timestamped.
- **Commands run as they stream.** The planner writes one command per line (`click`, `type`, `press`, `scroll`, ...) and each line runs the moment it is complete, while the model writes the next.
- **Quick judgments on a decision model.** Yes/no questions go to a model built for them instead of the planner.
- **Instant commands, no model.** "Scroll down", "next tab", "zoom in", "press ctrl+t", "type hello", and "again" after a scroll run with no model call, through the same safety gate and mode.

Benchmarks of the brain: [BENCHMARKS.md](BENCHMARKS.md).

## Nifri compared

<p align="center">
  <img src="assets/nifri-feature-compare-en.png" alt="Nifri compared with the two products in the table below on open source, models, platforms and price. Nifri: MIT, any model, Windows (macOS and Linux not released yet), free apart from your model usage.">
</p>

| | Nifri | OpenAI Skydive | HeyClicky |
|---|---|---|---|
| Open source | Yes, MIT | No | No (an old MIT snapshot exists) |
| Models | Any: OpenAI, Anthropic, Gemini, OpenRouter, local | OpenAI only | Chosen by the vendor |
| Platforms | Windows (macOS and Linux not released yet) | macOS | macOS and Windows |
| Price | Free, you pay your model usage | ChatGPT Pro, from $100 a month | Free tier, $20 and $100 plans |

Details for other products as of December 2026.

## Build from source on Windows

You need Git, Python 3.11 or later (3.12 recommended) and a Rust toolchain ([rustup](https://rustup.rs), MSVC).

```powershell
git clone https://github.com/iconedorsarl/nifri
cd nifri
py -3.12 -m venv .venv
.\.venv\Scripts\python.exe -m pip install -e ".[dev]"
cargo build --locked --release --manifest-path clients/Cargo.toml -p nifri-windows --bin nifri-app --bin nifri-windows
```

A build outside the installer does not start a brain by itself. Start one first and leave it running:

```powershell
.\.venv\Scripts\nifri.exe serve --provider fake:demo --decider local     # offline demo
# or your model, with its key in the environment:
.\.venv\Scripts\nifri.exe serve --provider openrouter:anthropic/claude-haiku-5.5
```

Then, in another terminal:

```powershell
.\clients\target\release\nifri-app.exe
```

`nifri-app --fake` runs the app on a test image and posts nothing. The MSI is built by `clients/windows/packaging/build-msi.ps1` (WiX Toolset 5).

Tests:

```powershell
.\.venv\Scripts\python.exe -m pytest -p no:cacheprovider                      # brain tests
cargo test --locked --manifest-path clients/Cargo.toml -p nifri-windows        # Windows client tests
```

## Project layout

```
src/nifri/        the brain (Python): planner loop, providers, safety gate, `nifri` command line
clients/windows/  the Windows app and command-line client (Rust): src/gui is the app, packaging/ the MSI
clients/core/     what every Rust client shares: session, protocol, safety and privacy rules
protocol/         nifri-protocol.v1.json, the wire contract between brain and clients
tests/            brain tests (offline)
docs/             the website
app/              macOS client (Swift), not released
clients/linux/    Linux client (Rust), not released
```

## Other platforms

The macOS app (`app/`) and the Linux client (`clients/linux/`) are in this repository and in CI, but they are not released and not supported for now. Only the Windows MSI is published.

## For developers: the brain's command line

From a source checkout, the `nifri` command line (`.venv\Scripts\nifri.exe`) runs the brain on its own. These features are not part of the Windows app.

```powershell
nifri run --dry-run --provider fake:demo --decider local --text "hi"   # plan on your real screen, post nothing
nifri doctor                                                          # keys it can see (names only), model, what to fix
nifri doctor --ping                                                   # one short request to each provider with a key (may cost money)
nifri serve                                                           # the brain behind ws://127.0.0.1:8765/v1/session
nifri replay runs/                                                    # timing table of the last run
```

Per-app notes are instructions the model follows in one app only, sent only while that app is the target or in front. Up to 10 apps, 5 notes each, stored in `~/.nifri/app-notes.json`; set `app_notes = false` in the config to never send them:

```powershell
nifri notes add notepad "Write in short sentences"
nifri notes                     # list them
nifri notes remove notepad      # or: nifri notes clear
```

### Voice that stays on your Mac

Voice input is used by the command line (`nifri run --voice`) and the unreleased macOS app, not by the Windows app. `--stt whisper-local` turns speech into text on a Whisper server on the same computer. Nifri sends the audio only to a literal loopback address (127.0.0.1 or ::1), never follows a redirect, ignores proxy settings for this call and sends no key. The text of your request still goes to the model you picked. Run a whisper.cpp server (tested with v1.9.5) with `whisper-server --host 127.0.0.1 --port 8178 --inference-path /v1/audio/transcriptions -l auto -m <model>`, then check it with `nifri doctor --stt whisper-local`. Another port: `NIFRI_WHISPER_LOCAL_BASE_URL=http://127.0.0.1:PORT/v1`. `--stt-language` takes an ISO 639-1 code (`es`, `fr`, `de`, `pt-BR`, ...).

### Live mode

Live mode (preview, brain only) keeps one realtime model connected (`live_provider`: `gemini-live:<model>` by default, or `openai-realtime:<model>`): it hears you, sees the screen and acts through tool calls (`act`, `find`, `check`, `say`, `task`) that pass the same safety gate. It is separate from the `--live` flag, which only turns off dry-run. The Windows app does not offer it.

### Use it from other agents (MCP)

`nifri mcp` serves MCP over stdio, so Claude Code, Codex or Cursor can watch the screen, start tasks and send commands through the same safety gate (`claude mcp add nifri -- nifri mcp`). For HTTP, set `NIFRI_MCP_TOKEN` to a random secret and run `nifri mcp --http 127.0.0.1:8766`; every request needs `Authorization: Bearer <token>`. Tools: `nifri_observe`, `nifri_run_task`, `nifri_task_status`, `nifri_tasks`, `nifri_act`, `nifri_decide`, `nifri_point`, `nifri_stop`, `nifri_set_mode`.

### Command grammar

```
move X Y            click X Y [left|right|middle] [xN]     double X Y
drag X1 Y1 X2 Y2    scroll X Y DX DY                        type "text"
press KEY[+KEY]     hold KEY | release KEY                  wait MS
hold mouse [left|right|middle] | release mouse
inspect X Y W H     say "short spoken reply"                done "summary"
task add "..." | task activate ID | task done ID | note "..."
point "Click the \"Apply\" button"   (pointer lane, when configured)
press #N            type #N "text"      focus #N             (accessibility element N)
open "Notepad"      open "https://example.com"               (planned in Dry-run; the Windows client cannot open apps or links yet)
point X Y ["label"] | point #N ["label"]                     (Guide mode: show, never act)
circle X Y R        arrow X1 Y1 X2 Y2   highlight X Y W H    clear   (ink on the overlay)
```

Coordinates are screenshot pixels; the client maps them to the screen. In Background mode each turn also lists the target app's UI Automation elements as `#N`, and the model can act on an element by its number. The client checks the element again right before acting and refuses if it changed.

Pointer lane (optional): with `NIFRI_POINTER=dexter` and `NIFRI_DEXTER_URL` pointing at a running [Dexter-1](https://huggingface.co/SteelmanLabs/Dexter-1-0.8B) server, the planner can write `point "Click the \"Apply\" button"` and a small pointer model finds the target. Its clicks go through the same safety gate.

## FAQ

**Do I need an API key?** Not to try it: `fake:demo` is scripted and offline, and a local model through Ollama or LM Studio needs no key. For real work, one OpenRouter key gives you most models; OpenAI, Anthropic, Gemini and DeepSeek keys work directly.

**Where do my keys go?** You keep them in your user environment variables. The brain reads them when it calls the provider and sends each key only to the provider it belongs to. Keys are never written to files or logs, and provider errors that echo a key back are scrubbed.

**Can I talk to it?** Not on Windows yet. The Windows app takes typed requests.

**Will it take over my mouse?** No. Dry-run posts nothing, Background works inside the picked app while your pointer stays put, and Guide only points. Drive mode is not available on Windows.

**Why does Windows warn when I install it?** The MSI is not code-signed yet, so SmartScreen does not know the publisher. The installer is built on GitHub Actions from this repository's tagged source.

**macOS or Linux?** Not released for now. The code is in `app/` and `clients/linux/`.

## Roadmap

- A code-signed MSI.
- Voice input in the Windows app.
- Opening apps, folders and links from the Windows client.
- More providers and decision backends.

## Contributing

Pull requests are welcome. Tests run offline with no network and no real input. Read [CONTRIBUTING.md](CONTRIBUTING.md) for setup and the rules that keep this safe to run on people's machines.

**How we review contributions.** Every change is reviewed by the maintainer before it lands. Since 15 December 2026, outside pull requests are not merged as they are: we port the change into our own tree with its tests, name the pull request in the commit and add its author as a co-author. Nothing lands unless `make ci` passes (every test offline, secret scan, dependency audit, workflow policy). The safety gate still asks before sends, deletes, purchases, payments and credentials, and no answer means no. Details in [CONTRIBUTING.md](CONTRIBUTING.md#how-we-review-contributions).

## License

MIT. See [LICENSE](LICENSE).

Earlier contributors keep their copyright, listed in [LICENSE](LICENSE). The Windows key table and input mapping were ported from the Windows port in the [aievolutionpl/Voice-control-agent](https://github.com/aievolutionpl/Voice-control-agent) fork (MIT).

The optional pointer lane talks to [Dexter-1 0.8B](https://huggingface.co/SteelmanLabs/Dexter-1-0.8B) by Steelman Labs, whose model and [server code](https://github.com/Steelman-Labs/dexter) are licensed under Apache 2.0. Neither is bundled; you run the server yourself.
