<div align="center">

<img src="src-tauri/icons/128x128@2x.png" width="96" alt="Lilo's icon">

# Lilo

**A voice assistant that uses your Windows laptop for you.**

Hold a key, say what you want, and Lilo types it or does it: opening apps, clicking through websites, setting timers.
Free, open source, and it runs on the AI model you choose.

[Install](#install) · [Set up](#set-up) · [Use it](#use-it) · [Safety](#safety) · [Privacy](#privacy) · [Build it yourself](#build-it-yourself)

</div>

![Lilo's main window with a few things that were said](docs/images/home.png)

> [!NOTE]
> Lilo is young. So far it has mostly been used with Claude Code and Qwen3-ASR; the other services and models follow their official documentation but have had little real use. If one gives you trouble, please [open an issue](https://github.com/bagashns/lilo/issues).

## What it does

- **Dictation anywhere.** Hold **Right Shift** and talk. The text appears in the app you are using.
- **Does things for you.** Hold **Right Ctrl** and ask. Lilo looks at the screen, clicks and types by itself: *"find a linear regression video under ten minutes and play it"*.
- **Speaks your language.** Talk to it in English, Indonesian, Chinese, Spanish or any other language your voice model knows.
- **Conversation mode.** Tap **Right Ctrl** once and just talk. Every short pause is one request. Tap again to stop.
- **Talk while it works.** Ask something or correct it halfway through a task, and it carries on.
- **Remembers what you tell it.** Facts, plans and timers are on the **Memory** page, where you can change or remove them.
- **Routines.** Give a phrase a meaning, such as *"study mode"* for opening your notes, playing music and starting a timer.
- **Shows its work.** **Activity** lists every task, whether it worked, and how many tokens it used.
- **Your model, your key.** Anthropic, OpenAI, Gemini, OpenRouter, Groq, Ollama or your own server.

## Install

You need **Windows 11** and access to an AI model that supports tool calling. It should understand pictures too, or Lilo can't see the screen.

1. Download the installer from [Releases](https://github.com/bagashns/lilo/releases). If there is none yet, [build it yourself](#build-it-yourself).
2. Run it. The installer isn't signed, so Windows may warn about an unknown publisher. Choose **More info**, then **Run anyway**, if you trust where you got it.
3. Open Lilo and follow the steps below.

## Set up

Everything is in **Settings, Model**.

![The Model page in Settings](docs/images/settings-model.png)

### 1. Choose the assistant

This is the model that understands requests and carries them out.

| Runs on | What you need |
|---|---|
| Anthropic, OpenAI, Google Gemini, OpenRouter, Groq | An API key. **Get a key** opens the right page. |
| Ollama | [Ollama](https://ollama.com) with a model that supports tools and pictures |
| Custom | The address of any server that works like the OpenAI API, such as LM Studio or vLLM |
| Claude Code | [Claude Code](https://code.claude.com), installed and signed in by you |

1. Pick a service and paste your key.
2. Pick a **Main model**. The list fills itself once the key is saved.
3. Optionally pick a stronger **Backup model**, which takes over when the main one gets stuck.
4. Press **Test it**. Lilo checks that the model answers, can use tools and can see pictures.

The service bills you directly. Tasks that use the screen send pictures, so they cost more than simple questions.

### 2. Choose how Lilo hears you

| Runs on | Good to know |
|---|---|
| This laptop | Private and works offline. Pick a model below and press **Download**. |
| Groq, OpenAI or Custom | Nothing to download, but your voice is sent to that service. |

| Model on this laptop | Languages | Download | Good for |
|---|---|---|---|
| Qwen3-ASR 1.7B | 30 | 2.6 GB | The best accuracy, with a graphics card that has Vulkan |
| Qwen3-ASR 0.6B | 30 | 1.1 GB | The same languages, quicker and in less space |
| Parakeet v3 (experimental) | 25 European | 678 MB | English and other European languages, without a graphics card |
| Whisper Large v3, Large v3 Turbo | 100 | 1.1 GB, 583 MB | The most languages, if you don't mind waiting |
| Whisper Medium | 100 | 548 MB | Something in between |
| Whisper Small, also English only | 100 or English | 199 MB | Older laptops |
| Whisper Base, Tiny | 100 | 69 MB, 41 MB | Trying things out |

![Choosing a voice model, graded for the language](docs/images/settings-voice.png)

Settings shows two things about each model: a grade for the language you speak, from published results of the [FLEURS](https://arxiv.org/abs/2205.12446) test, and its speed. The speed starts as a guess and becomes a measurement once you have used the model on your laptop.

### 3. Make it yours

- **General, Your own instructions:** how Lilo should behave, for example *"call me Sam, answer in English, keep it formal"*.
- **General, Keys:** other keys for dictation and for Lilo.
- **Island:** the colours of the small island at the top of the screen, from a preset or your own.
- **Teach** (Routines, Commands, Dictionary): phrases that do several things, your own websites and folders, and words it keeps mishearing.

## Use it

| To | Do this |
|---|---|
| Dictate | Hold **Right Shift**, talk, let go. Or tap to start and tap again to stop. |
| Ask Lilo | Hold **Right Ctrl**, or start a dictation with "Lilo" |
| Ask without talking | Type it on the **Home** page |
| Start or end conversation mode | Tap **Right Ctrl** |
| Stop a task | Move the mouse, press the X on the island, or say "Lilo, stop" |
| Ask from a terminal | `Lilo.exe --ask "play some music"` while Lilo is running |

Things to try:

- "Open the calculator and minimize everything else"
- "Remind me in twenty minutes to check the oven"
- "What does this error on my screen mean?"
- "Remember that my exam is next Tuesday at nine"

### Languages

Choose the language you speak in **Settings, General**; the list follows your voice model. Lilo answers in that language too. Its own short messages, such as "Opened Spotify", are in English, or in Indonesian if that is your language. When it asks whether it may delete or send something, say "yes" or "okay".

## Safety

These limits are enforced by code, whichever model you choose:

- In File Explorer and on the desktop, Lilo can open, move and rename files, but never delete or overwrite them.
- Elsewhere, the Delete key and buttons whose name means "delete", in about 30 languages, only work after you say yes to Lilo's question.
- Terminals, the registry editor, apps running as administrator, Win+R, Win+X and detected password fields are off limits.
- Enter in a messaging app is refused unless you asked to send something.
- Conversation mode can overhear other people, so confirming a deletion or sending a message takes holding the key.
- It only types into a window it has looked at, and stops after 100 actions or 10 minutes.

> [!WARNING]
> Lilo controls your real mouse and keyboard, and AI models make mistakes. A delete button without a name, such as a bare icon, isn't recognised by the code; there, Lilo depends on the model asking first. Keep an eye on it.

## Privacy

- **Your voice** stays on your laptop, unless you choose a speech service.
- **Requests** go to the model you chose, along with Lilo's memory, the recent conversation and the titles of open windows. **While Lilo uses the screen, pictures of the whole screen are sent too.**
- **Conversation mode** keeps the microphone open and sends what it hears to the model as text. Speech that wasn't meant for Lilo isn't saved. It turns itself off after 30 minutes without a request.
- **Tidying dictation** sends the text to the service you choose for it, and only once that is set up.
- **API keys** are kept encrypted by Windows Credential Manager and only sent to their own service.
- **Everything else** is in `%USERPROFILE%\.lilo`: history, the last 100 recordings, memory, activity and settings. Lilo has no server and collects nothing.

## Troubleshooting

| Problem | Try this |
|---|---|
| The keys do nothing | An app running as administrator, such as Task Manager, is in front. Windows hides key presses from Lilo then. Click another window. |
| "Lilo can't hear yet" | Download the voice model or choose a speech service in **Settings, Model** |
| The first sentence is slow | The voice model is being loaded. **Free the voice model after** sets how long it stays in memory. |
| It answers but never clicks | The model can't see pictures. Press **Test it**, or choose another model. |
| It keeps mishearing a name | Add it in **Teach, Dictionary** |
| It hears the wrong language | Choose yours in **Settings, General** instead of detecting it |
| Something else | Look in `%USERPROFILE%\.lilo\lilo.log`. It contains what you said, so read it before sharing. |

## Build it yourself

You need [Rust](https://rustup.rs) (with the Visual Studio C++ Build Tools it asks for) and [Bun](https://bun.sh).

```powershell
git clone https://github.com/bagashns/lilo.git
cd lilo
bun install
bun run app
```

| Command | What it does |
|---|---|
| `bun run app` | Starts Lilo and reloads the pages as you edit them |
| `bun run check` | Everything a change has to pass: types, formatting, lints and tests |
| `bun run installer` | Builds `Lilo.exe` and its installer in `src-tauri/target/release/bundle/nsis` |

Quit an installed Lilo first; only one can run at a time.

Want to change something? [CONTRIBUTING.md](CONTRIBUTING.md) shows how to add a tool or a model service, and [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) explains how the parts fit together.

## Built with

[Tauri](https://tauri.app), [React](https://react.dev), [llama.cpp](https://github.com/ggml-org/llama.cpp) and [whisper.cpp](https://github.com/ggml-org/whisper.cpp) (MIT), [Whisper](https://github.com/openai/whisper) (MIT), [Parakeet](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3) (CC-BY-4.0), [Qwen3-ASR](https://huggingface.co/Qwen/Qwen3-ASR-1.7B) (Apache-2.0), [cpal](https://github.com/RustAudio/cpal) (Apache-2.0), the [Geist](https://github.com/vercel/geist-font) font (OFL-1.1) and [Lucide](https://lucide.dev) for the small button icons (ISC).

## License

[MIT](LICENSE). Use it, change it and share it, also commercially; just keep the license notice.
