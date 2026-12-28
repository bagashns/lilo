# Contributing

Thanks for helping. Small fixes can go straight to a pull request; for something bigger, open an issue first so that we agree on the idea.

## Getting started

[Build it yourself](README.md#build-it-yourself) in the README has the commands, and [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) shows where everything is.

- Lilo keeps its data in `~/.lilo`. Set `LILO_HOME` to another folder to try things without touching your own.
- Before a pull request, run `bun run check`.
- Some tests are skipped because they need a microphone, the voice model or a real AI model. Each says what it needs in its `#[ignore]` note.

## Adding a tool

A tool is something the model can do. For example, in `src-tauri/src/tools/actions.rs`:

1. Describe it in `tools()`. The model decides from this text when to use it.
2. Do the work in `run()`. Return `Ok` with what happened, or `Err` with why not.
3. If it finishes a simple request by itself, add its name to `ONE_SHOT` in `brain/mod.rs`. If it opens a window, add it to `OPENERS` in `tools/mod.rs`.

Then ask Lilo for it.

## Adding a model service

If it works like the OpenAI API, add an entry to `PROVIDERS` in `src-tauri/src/brain/api.rs`. It then shows up in Settings by itself.

## Adding a voice model

If llama.cpp or whisper.cpp can run it, add an entry to `MODELS` in `src-tauri/src/voice/engine.rs`, with the size and SHA-256 of each file, its error rates in `accuracy.rs` next to it, and a line about it under `voiceModels` in `src/shared/en.json`.

## Changing how Lilo behaves

- The prompt: `src-tauri/src/brain/system.txt`
- Texts in the windows: `src/shared/en.json`
- Colours: `src/shared/colors.css`

Messages that Lilo shows by itself are written in English and Indonesian side by side, with `say!` from `src-tauri/src/lang.rs`. What the model reads is English. Another language for the messages is very welcome.

## Rules for safeguards

`tools/hands.rs` protects people's files and accounts. A change there needs a test that shows what is refused, and "the model wouldn't do that" isn't a reason to loosen one.

## Style

- Say why in comments, not what.
- Prefer less code. Don't add a dependency for something small.
- Never put real names, keys or recordings in tests.
