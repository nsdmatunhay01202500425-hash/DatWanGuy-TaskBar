# DatWanGuy 0.1.0 — Windows desktop companion

First implementation, not a precompiled Windows executable. The approved Mob artwork and ten articulated canvas activities are reused from the earlier prototype. Mob can remind you about unfinished tasks while walking, plus daily expense check-ins. Voice is enabled by default using local Kokoro when installed, or Windows System.Speech (SAPI) otherwise; neither is a cloned anime voice. No paid service is required for offline commands.

## Run on Windows
1. Extract the ZIP to an ordinary folder (not inside the ZIP viewer).
2. Install [Node.js LTS](https://nodejs.org/), [Rust via rustup](https://rustup.rs/) using the MSVC toolchain, and [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with Desktop development with C++ and Windows SDK. Install [WebView2 Evergreen Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) if not present. See [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/). Restart the terminal after installing prerequisites.
3. Double-click `RUN_WINDOWS.bat` (or run `npm install`, then `npm run dev`). First build downloads dependencies and requires internet. The dashboard and floating pet should open. Click Mob to reopen dashboard; right-click Mob to open Character settings. Closing dashboard hides it; use system tray Exit to quit completely.
4. To create an NSIS installer, double-click `BUILD_INSTALLER.bat`; output should be under `src-tauri/target/release/bundle/nsis/`.

Windows compile/overlay/voice have NOT been verified in the authoring environment (Linux, no Rust/Windows SDK). Resolve build problems using the terminal error rather than assuming an installer exists. Dependencies are not vendored; Cargo resolves compatible Tauri 2 versions at first build. No lockfiles could be generated here.

## Browser-only fallback
With Python 3 installed, in the extracted project run `python -m http.server 8080 --directory ui`. Visit `http://localhost:8080` for dashboard and `http://localhost:8080/pet.html` for the separate companion preview. Use the same browser profile/origin so state is shared. Browser voice uses Web Speech synthesis where supported; automatic audio may need a click. The native overlay, tray and SAPI are not available in browser mode. Never open the modular HTML directly as file URLs can block ES modules.

## Features and demonstration
- Home, Chat, Tasks, Budget, Study, Music, Memory, Settings. Add a task in Tasks; optionally set a deadline. Mob prioritizes walking when there are pending tasks and can mention the earliest deadline. Completed tasks no longer prompt reminders. Reminders have a minimum 10-minute cooldown and respect quiet hours, snooze, and mute. Home > Preview reminder or Settings > Test voice is immediate.
- Character setting **Make Character Behave** defaults on. Turn off to allow ten animated activities. Customize size, activity duration, allowed actions. Current native positioning uses primary monitor work area/taskbar only, not arbitrary active-window detection. The overlay is rectangular and can intercept input within its bounds; click-through, fullscreen detection, drag positioning, startup registration, and multi-monitor handling are not implemented yet. Tray Hide Mob is available when needed.
- Budget stores money as integer centavos; `65 lunch, 30 fare, 120 coffee` in Chat proposes entries, then Save expenses confirms them. In Budget click **No more expenses today** to finish check-in, including zero-spend days. The reminder level is based on time since check-in schedule and reaches the compact or full ???% appearance at 100% if enabled. Cooldown is in memory, so restarting may trigger a reminder again.
- Study imports text-only DOCX/TXT (main document paragraphs, including tables' paragraphs; no OCR, legacy .doc, or embedded diagrams). Extracted notes are verbatim source text; AI notes/quizzes require configured provider. Quiz scores and corrections are available. Verify AI answers with the document.
- Music: select local audio files, play/pause/skip/repeat/shuffle. File queue is session-only. One audio stream and one object URL at a time; no streaming service.
- Memory: manually save/forget facts; recent messages and memories can be supplied to configured AI. Preview adds opt-in conservative user-statement learning and keyword retrieval; no embeddings or model training.
- Microphone button uses browser recognition if available; Windows Win+H dictation is fallback. It may use online speech recognition. No continuous listening. Output voice is independent of AI.

## Free AI setup (optional)
Offline commands work without credentials. In Settings, select Gemini API, enter a current free-tier model name from [Google AI Studio](https://aistudio.google.com/) and a key from a project with no paid billing enabled. Click Apply. Quotas/models change, so no model or price guarantee. Requests fail visibly instead of falling back to a paid service. Session-only key is not saved to disk or cloud. Google receives prompts when used; document requests require confirmation. Recent chat and manually saved memories may be included in cloud prompts.
Alternatively, install [Ollama](https://ollama.com/), download a model appropriate for your hardware, launch Ollama, and enter its installed model name in Settings. The HTTP endpoint is localhost:11434. You may need to configure OLLAMA_ORIGINS to permit the Tauri app origin (http://tauri.localhost on Windows) or http://localhost:8080 for browser preview; restart Ollama after changing it. The preview adds configurable keep-alive, default five minutes, and a manual Unload local model action. Local model performance is hardware-dependent. No model is started by the app automatically.

## Supabase PostgreSQL (optional backup)
This first build intentionally runs offline before cloud configuration. It uses a local JSON state file, not SQLite or a live PostgreSQL primary store. Supabase stores explicit user-owned snapshots for backup/restore; automatic record-level synchronization and normalized cloud tables are not yet implemented.
1. Create a free Supabase project. Run `supabase/schema.sql` in SQL Editor. It grants authenticated access only and RLS checks each row's owner.
2. In Authentication > Users create a user (confirm email if needed). Copy project URL and publishable key (or legacy anon key). Never use a service-role/secret key.
3. In Settings enter URL, key, email and password, sign in, then Upload backup or Restore backup. Confirm replacement; exporting local data first is recommended. No automatic merging. Access token is session-only; sign in again after expiration. Your data is sent only on explicit backup, and includes expenses, memories, chat, and notes. Local data is not encrypted at rest and is shared by this Windows app profile; do not share the profile with untrusted users.
4. Live connection/RLS behavior has not been tested without your actual project credentials. Test with two accounts before distributing.

## Efficiency choices
Tauri uses the system WebView2 runtime; no bundled Chromium, React or external server for the native app. The optional Kokoro worker stays warm only during voice use. Two small webviews (dashboard and overlay) share one Rust process. Dashboard has no animation loop. The companion draws a single small canvas at ~10 fps in peek mode and ~24 fps roaming; hidden canvas rendering is skipped, and position IPC is limited to about 12 Hz and only when coordinates change. Tasks/settings/check-in subset is sent to the pet, not full documents or conversation history. Reminder checks are every 30 seconds, no AI polling. One shared, idle-expiring Kokoro CPU worker (or one-shot system speech process); no wake-word service. Local data file writes on changes, chat capped at 200 messages, DOCX text capped at 60k chars, file limit 12 MB, native JSON limit 8 MB. Music streams one selected local file. RAM/CPU usage has not been measured on Windows; test in Task Manager with peek, roaming, playback and AI workloads separately. WebView2 itself uses memory and Ollama may use several GB during inference.

## Code and testing
`ui/` dashboard, animation renderer, bridge, deterministic rules, AI and cloud adapters, DOCX parser. `src-tauri/` native shell and Windows TTS. `supabase/` optional schema. Run `npm test` for deterministic unit tests (Node 20+). `tests/browser_smoke.py` optional Playwright integration test; browser navigation was blocked by the authoring environment, so do not treat it as passed. Native build, live AI, Supabase and audible playback need Windows/device verification.

Character art is fan artwork based on Mob Psycho 100. This is intended for personal use; review rights before distributing commercially.


## Local Kokoro neural voice (optional, Windows)

No API key or cloud synthesis. Install 64-bit Python 3.12 if needed, then run the setup script from the repository root:

```powershell
winget install --id Python.Python.3.12 -e
# Reopen PowerShell if Python was just installed.
powershell -NoProfile -ExecutionPolicy Bypass -File .\SETUP_KOKORO.ps1
npm run dev
```

The setup installs a dedicated Python environment in %LOCALAPPDATA%\DatWanGuy\voice and downloads the official Kokoro ONNX INT8 model and voice vectors. Internet is required for this one-time setup only. A strict audible test runs before setup reports success. Kokoro runs in a reusable CPU-only worker; cold synthesis loads the model, subsequent utterances reuse it. Sentence chunks are synthesized ahead while the previous chunk plays. The worker exits after its configured idle timeout (default 120 seconds, 30–600 seconds). GPU memory remains available for the LLM. Only a small allowlist of generic reminders is cached locally (maximum 32 audio files); private task names, chats and financial details are never cached. Missing installation or synthesis errors fall back to Windows SAPI. Check voice/last-error.txt in the voice folder if speech sounds robotic; it contains error type only, not spoken content.

Default voice: am_michael. To audition another voice for a session, set $env:DATWANGUY_KOKORO_VOICE to am_puck, am_echo, am_adam or am_fenrir before launching the app. Test under Settings > Test voice. Existing rate and volume controls still work. Exit the app completely before changing the voice or updating the helper. The Rust app embeds the matching worker source, so existing Kokoro installations do not need setup again for code updates. The installed app uses the same per-user voice folder. Browser-only preview still uses Web Speech. No Azure key is used anymore. Native Windows synthesis and memory performance require device verification.

## Suggested local AI for 4 GB VRAM

Install Ollama from https://ollama.com/download/windows and pull qwen3:4b-instruct-2507-q4_K_M (about 2.5 GB download). Select Ollama and enter that exact model name in Settings, then Apply. For lower memory use, try qwen3:1.7b. The default Ollama retention is five minutes; adjust in AI settings or use Unload local model. Check actual GPU offloading with ollama ps during generation; do not assume model file size equals VRAM. The application does not install Ollama or a language model automatically.


## Yggdrasil memory and desktop preview

Persistent AI preferences are saved in local JSON. Configure Ollama with `mob-ai`, 2048 context and five-minute retention in Settings once. Gemini key stays session-only. Use Unload local model before gaming. The old session-only provider choice cannot be recovered. Local chat uses a heuristic context budget and bounded output; longer study requests may need splitting or increased context.

Memory: enable learning in Memory. It stores conservative first-person statements locally, deduplicates repeated statements and retrieves by keyword overlap. Manual memory and `remember that ...` are supported. No embeddings, fine-tuning, generalized inference or automatic contradiction resolution. Learned memory records are excluded from Gemini retrieval, but original recent chat and relevant manual memories may still be sent when Gemini is selected. Forgetting a memory does not delete original chat or old backups. Local data is unencrypted. No background LLM calls.

Desktop: enable access each session in the Desktop tab. `/open notepad`, `/open calculator`, `/open paint`, `/open explorer` launch fixed Windows apps. `/type your text` sends literal text to a focused supported Notepad editor after native confirmation and a five-second switch period; selected text may be replaced. `/screen` displays the foreground app and title, not pixels, OCR or document contents. `/plan open Notepad and type a greeting` asks local Ollama to propose at most three allowlisted steps. Review the plan, click Run, approve each native prompt. Stops on cancellation/error. Screen title is transient and not sent to the model or saved. No arbitrary terminal commands, global mouse/keyboard injection, file-management tools, credentials access or background autonomy. Native Windows integration must be tested, especially modern Notepad compatibility.

Run `npm test` before building. This preview is on a separate branch until native validation.


## Low-latency Kokoro worker

After pulling the update, exit and relaunch DatWanGuy. Existing installed model/voice files and Python environment are reused automatically. The first uncached response still loads the neural model. Warm responses avoid the repeated model load, and long utterances begin after the first short chunk instead of waiting for all audio. The next chunk is generated concurrently with playback. This is chunked speech, not streaming LLM text: the app still receives the complete chat response first. Only generic reminders can be cached; arbitrary speech stays in memory. The worker's single pending slot is latest-wins; a newer utterance supersedes remaining older chunks, though the current audio chunk may finish. Stop speech (header) or turning voice off kills the worker and releases RAM, including during playback; next speech is cold. Idle retention is configurable in Voice & reminders (30–600 seconds; default 120). The timeout applies to the next spoken request; active speech is not interrupted by idle expiry. When a new utterance arrives near/after the idle boundary, the Rust parent conservatively recreates the worker rather than risking a lost pipe request. Native audio, process lifetime and latency must be measured on Windows. Dependency-free worker unit tests: `python tests/voice_worker_test.py` (or `py -3.12 tests/voice_worker_test.py`).


### Voice worker troubleshooting

The embedded worker is now written to `%LOCALAPPDATA%\DatWanGuy\voice\worker.py` when needed and launched as a normal Python script. It reads complete newline-delimited UTF-8 requests and records a rolling, text-free stage log at `worker-status.txt`. Stages include `request_received`, `model_loading`, `model_ready`, `synthesis_start`, `synthesis_done`, `playback_start` and `playback_done`. If audio is silent, inspect this file while a request is in progress; `last-error.txt` contains only error type. The previous installed `speak.py --test` remains separate and may use a cached reminder WAV. This patch requires Windows validation; no model or package reinstall is needed.
