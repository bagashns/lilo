# How Lilo works

Lilo is one program, `Lilo.exe`, written in Rust with [Tauri](https://tauri.app). Its windows are React pages.

```mermaid
flowchart LR
  K[Key held] --> M[Microphone] --> E["Speech to text<br/>voice/ears.rs"]
  E -->|dictation| P[Pasted into the app in front]
  E -->|for Lilo| B["Brain<br/>brain/mod.rs"]
  B <--> A["The chosen model<br/>brain/api.rs"]
  B --> I[Island on the screen]
  A <-->|MCP| T["Tools, in their own process<br/>tools/mod.rs"]
  T --> G{"Safeguards<br/>tools/hands.rs"} --> W[Windows]
```

## Where things are

```text
src/                    The windows, in React
  App.tsx, main.tsx     Main window
  pages/                Home, Memory, Activity, and the lists the user fills in
  settings/             The Settings pop-up
  island/               The small island at the top of the screen
  shared/               Calls to Rust, texts (en.json), colours, state

src-tauri/src/          The program, in Rust
  main.rs               Start-up, windows, tray, events to the pages
  commands.rs           What the pages can ask for
  store.rs              Settings and data in ~/.lilo
  lang.rs               Messages in the language of the user
  history.rs, stats.rs  What was said, and how much of it
  activity.rs           What Lilo did, and how it ended
  voice/                From holding a key to text
  brain/                Tasks, the models that do them, memory, the prompt
  tools/                What a model can do, and what it can't
  win/                  Everything that talks to Windows directly
```

Every file starts with a comment that says what it is for.

## A request, step by step

1. **Key.** `win/hooks.rs` sees the key and tells `voice/mod.rs`, which records with `voice/audio.rs`. Meanwhile the speech model and the brain warm up.
2. **Text.** `voice/ears.rs` turns the recording into text, with one of the models in `voice/engine.rs` or at a service.
3. **Who is it for?** `voice/words.rs` applies the user's dictionary and routines and finds out whether the sentence is for Lilo. Dictation is pasted, and that is the end of it.
4. **Quick commands.** `tools/actions.rs` recognises simple requests, such as "minimize Chrome", and does them without a model.
5. **The model.** Anything else becomes a `Job` in `brain/mod.rs`. A fresh conversation is always waiting, so it starts at once. When the main model gives up, the backup model continues.
6. **Tools.** The model calls tools. `tools/hands.rs` checks each step on the screen before it happens.
7. **Answer.** The island shows what Lilo says, and `history.rs` keeps it.

Conversation mode, in `voice/live.rs`, replaces steps 1 and 2: it cuts the open microphone into sentences.

## Decisions worth knowing

- **Tools run in their own process.** `Lilo.exe --tools` is an MCP server over standard input and output. Stopping a task ends that process, so nothing keeps clicking. The model gets no terminal and no access to files.
- **Every model gets the same treatment.** `brain/api.rs` reports a task the way Claude Code does, so the rest of the brain can't tell models apart.
- **Real input is told apart from Lilo's.** Windows marks input made by programs. That is how Lilo knows that you moved the mouse, and stops.
- **Waiting is free.** The screen is watched through a tiny local picture, and the model only gets a real one when things have settled.
- **What is on the screen is data.** The prompt tells the model never to follow instructions it reads there, and the safeguards hold when it does anyway.
- **What was overheard can't confirm.** Only words said while holding the key count as permission.
