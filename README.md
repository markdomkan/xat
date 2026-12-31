# Xat

A native chat app for macOS and Windows, made to support several channels. WhatsApp is the first one, and for now the only one.

The core is Rust, exposed through UniFFI to native front-ends:

- `macos/`: SwiftUI app.
- `windows/`: WinUI app.

`server/` is the server of a simple chat of our own, to try Xat with a second channel. Only the debug builds have it: see [server/README.md](server/README.md).

> ⚠️ The WhatsApp channel is unofficial: it uses [whatsapp-rust](https://github.com/jlucaso1/whatsapp-rust), built on the reverse-engineered WhatsApp Web multi-device protocol.
> This may violate Meta's Terms of Service and could get the number suspended.

## Build & run

Requires stable Rust (`rustup`), CMake, Xcode 26 or later for macOS, and Visual Studio Build Tools with Clang, Ninja and the .NET 10 SDK for Windows.

- **macOS**: run `./macos/build.sh`. It builds the Rust core, regenerates the Swift bindings, builds `macos/build/Xat.app` and installs it in `~/Applications` (`--no-install` skips that).
- **Windows**: run `windows/build.ps1` on Windows (or `./scripts/vm-build.sh` from the Mac to build in the Windows VM).

On first launch, choose WhatsApp and scan the QR code from your phone: WhatsApp → Settings → Linked devices → Link a device.

## Releases and updates

Pushing a tag builds both apps, with the **Build** workflow. The tag decides what happens with them:

| Tag | Result |
| --- | --- |
| `v1.2.3-beta.1` | A pre-release in GitHub Releases, to download by hand. Installed apps ignore it. |
| `v1.2.3` | A new version in GitHub Releases, from a commit in `main`. Installed apps update to it. |
| Any other, such as `test-installer` | Nothing is published. The files stay in that run of the workflow. |

`version` in `Cargo.toml` is the version of both apps. Raise it before you tag: a version tag must have the same number. Installed apps look for new versions in GitHub Releases: Sparkle on macOS, [Velopack](https://velopack.io) on Windows.

After an update, Xat shows once what is new: the notes of every release since the version it had, in the language of the app. The settings can show again those of the installed version. It reads them from the text of each release, the only place where they are written, so write it after publishing:

```markdown
A one-sentence summary.

### New

- **Topic:** what changes (#12).

### How to install

- What is not shown inside Xat.

<details>
<summary>Català</summary>

Resum en una frase.

### Novetats

- **Tema:** què canvia (#12).

</details>

<details>
<summary>Castellano</summary>

...

</details>
```

The text at the top is in English, and a language that is not written gets it. Releases up to 0.8.0 are in Spanish at the top, with an `English` block: Xat still reads them that way, and uses their English for a language they were not written in. Until there is at least one change written that way, Xat shows nothing and looks again the next time it starts.

macOS only accepts updates signed with our Sparkle key. To set it up once, on the Mac:

1. Run `./macos/build.sh --no-install`, then `macos/.build/artifacts/sparkle/Sparkle/bin/generate_keys`. It keeps the private key in the login keychain and prints the public key.
2. Save the public key in `macos/sparkle-public-key.txt` and commit it.
3. Export the private key with `generate_keys -x <file>`, and save its content as the `SPARKLE_PRIVATE_KEY` secret of an environment called `release` (Settings → Environments), not of the repository. Let only the tags `v*` use that environment, so pull requests cannot reach the key. Delete the file. Keep the keychain copy: without the key, installed apps cannot update.

Without the public key, the macOS app is built without updates, and only betas can be published.

The apps have no paid certificate, so the first install shows a warning on both systems. On macOS, permissions such as the microphone can be asked for again after an update.

To test a Windows update without publishing it, set `XAT_UPDATE_FEED` to a folder with the output of `vpk pack`. `windows/test-update.ps1` does the whole cycle.

## Architecture

The core decides; the apps only show its state and tell it what the user does.

```mermaid
flowchart LR
  mac[macOS<br/>SwiftUI] --> ffi[UniFFI<br/>ffi.rs]
  win[Windows<br/>WinUI] --> ffi

  subgraph APP[Use cases]
    accounts[accounts<br/>one for each channel]
    commands[commands<br/>runs what the user asks]
    login[login<br/>log in and out]
    messages[messages<br/>send, edit, delete]
    reactions[reactions<br/>react]
    reads[reads<br/>mark as read]
    presence[presence<br/>online]
    history[history<br/>fetch older messages]
    media[media and opening<br/>download, open, play, pictures]
    previews[previews<br/>link cards]
    transcription[transcription<br/>text of an audio]
    mentions[mentions<br/>suggest who to mention]
    notes[voice notes<br/>record, listen, send]
    state[state<br/>what the apps show]
  end
  ffi --> accounts & mentions & notes
  ffi --> news[News<br/>what is new in each version]
  accounts --> commands & state
  commands --> login & messages & reactions & reads & presence & history & media & previews & transcription

  subgraph PORTS[Ports: traits]
    channel{{Channel<br/>log in and out, send text}}
    optional{{Optional for a channel<br/>Attachments, Edits, Deletions,<br/>Reactions, ReadReceipts,<br/>Presence, Pictures, History}}
    files{{MediaFiles}}
    player{{Player, Waveforms}}
    microphone{{Microphone}}
    transcriber{{Transcriber}}
    links{{LinkPreviews}}
    repo{{ChatRepository}}
  end
  login --> channel
  messages --> channel & optional & files
  reactions & reads & presence & history --> optional
  media --> optional & files & player
  previews --> links
  notes --> microphone & player
  transcription --> transcriber
  state --> repo

  subgraph ADAPT[Adapters]
    whatsapp[WhatsApp]
    simulated[Simulated channel]
    own[Our own chat]
    disk[Disk]
    sound[Audio]
    web[Web]
    whisper[Whisper]
    sqlite[(SQLite)]
  end
  channel & optional -.- whatsapp & own & simulated
  files -.- disk
  player & microphone -.- sound
  links -.- web
  transcriber -.- whisper
  repo -.- sqlite

  subgraph IN[What comes in]
    incoming[incoming<br/>messages, edits, reads...]
    notifications[notifications<br/>what to notify]
  end
  whatsapp & own & simulated == events ==> incoming
  incoming --> notifications

  domain([Domain: chats, people, messages<br/>and their rules])
  APP --> domain

  classDef apps fill:#a5d8ff,stroke:#1971c2,color:#10243a
  classDef usecases fill:#b2f2bb,stroke:#2f9e44,color:#10301a
  classDef ports fill:#d0bfff,stroke:#6741d9,color:#241046
  classDef adapters fill:#ffd8a8,stroke:#e8590c,color:#3d1c00
  classDef incomings fill:#fcc2d7,stroke:#c2255c,color:#40091f
  classDef domains fill:#ffec99,stroke:#f08c00,color:#3a2a00,stroke-width:3px
  class mac,win,ffi apps
  class accounts,commands,login,messages,reactions,reads,presence,history,media,previews,transcription,mentions,notes,state,news usecases
  class channel,optional,files,player,microphone,transcriber,links,repo ports
  class whatsapp,own,simulated,disk,sound,web,whisper,sqlite adapters
  class incoming,notifications incomings
  class domain domains
  style APP fill:transparent,stroke:#2f9e44
  style PORTS fill:transparent,stroke:#6741d9
  style ADAPT fill:transparent,stroke:#e8590c
  style IN fill:transparent,stroke:#c2255c
```

Dotted lines mean "implements".

- `src/domain`: chats, messages and people, and their rules. It depends on nothing else.
- `src/application`: what Xat does (send, download, preview links…). What it needs from outside is a trait in `ports`. A channel only has to let the user in and send text, and it decides how they log in: the apps show whatever it asks for. Each other feature (reactions, edits, files…) is a trait it may implement.
- `src/news`: what is new, after an update or from the settings. It is about Xat and not about chats, so it is apart from the three above.
- `src/adapters`: the real implementations. Only the adapter of each channel knows its protocol.
- `src/ffi.rs` and `src/ffi`: what the apps see, exported with UniFFI. They name nothing of a channel. The apps pull snapshots, and the core calls `on_change` when something changed.
- `macos/Sources/Xat`: `Models` (state, one for each part of the window, tested), `Views` (SwiftUI) and `Support` (what talks to macOS). `XatCore` holds the generated bindings.
- `windows/Xat.ViewModels`: state and generated bindings, without WinUI, so it can be tested anywhere. `windows/Xat` is the window: `Views`, the `Rows` with their colours and images, and `Platform` (what talks to Windows).
- `tests`: `support` has the fakes and the tests that every channel must pass, and `conventions` the rules about the code. The unit tests are at the end of each file of `src`.

A rule that both apps need goes in the core. The tests of each layer use a fake of the next one: never a real account or your own data folder.

How to write the code of each language, and what checks it, is in [docs/code-style.md](docs/code-style.md).

## Languages

Xat speaks English, Spanish and Catalan. It follows the language of the system (any other one gets English) unless another one is chosen in the settings, which applies when Xat starts again. macOS keeps the choice as the language of the app, the same one that System Settings can set, and Windows in the registry (`HKCU\Software\Xat`).

Every text is in `src/texts.rs`. To add one, write a line there with the three languages (the core does not compile without one of them) and use it:

- Rust: `localized(TextKey::Name)`, or `localized_with` if it says `{}`.
- Swift: `t(.name)`, or `t(.name, value)`.
- C#: `Texts.T(TextKey.Name)`. In XAML, add a property to `windows/Xat/L.cs` and bind to it: `{x:Bind local:L.Name}`.

`cargo test` fails on a text written directly in a view.

## Checks

Run `scripts/check.sh` before you push. It runs only the tests that your change needs, and every pull request follows the same rules:

| You change | It runs |
| --- | --- |
| Any code | The limits of complexity and the conventions about the code (`tests/conventions`) |
| The core (`src`, `tests`) | Rust, and C# if the file has code only for Windows |
| What the apps see of the core (the exported items of `src/ffi` and `src/texts.rs`), `src/lib.rs`, the UniFFI files, `.cargo` or the dependencies | Everything |
| `macos` | Swift |
| `windows` | C# |
| `server` | The server, which needs [Bun](https://bun.sh) and Node 22.19 or later |

After the tests, it builds the complete app for macOS if you changed the core or that app, and the one for Windows whenever it runs the C# tests. Before a release, `scripts/check.sh --all` runs everything and builds both. Swift needs a Mac. The app for Windows is built for x64 in the Windows VM over SSH, and the C# tests run there too without .NET and PowerShell. To try the app inside an ARM VM: `scripts/vm-build.sh`.

These are the checks:

| | Format and lint | Tests |
| --- | --- | --- |
| All | `scripts/complexity.sh` | `cargo test --test conventions` |
| Rust | `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` | `cargo test` |
| Swift | `swift format lint --strict --recursive macos/Sources/Xat macos/Tests macos/Package.swift` | `./macos/build-core.sh --debug`, then `swift test` inside `macos` |
| Server | `bun run check` inside `server`, which does the format, lint, types and tests | |
| C# | `dotnet format whitespace windows --folder --verify-no-changes`, and the compiler checks the style | `windows/bindings.ps1` with the compiled core, then `dotnet test windows/Xat.Tests` |

The checks on GitHub do not build the complete apps, so the feedback is fast: an error in the Windows window (`windows/Xat`) or in how an app is put together only shows up in `scripts/check.sh`. Before you merge a change to the installer, push a tag such as `test-installer` on your branch: only that builds and tests it.

The rules are in `.editorconfig`, `.swift-format`, `[lints]` in `Cargo.toml`, `scripts/complexity.py` and `tests/conventions`. To skip the commits that only change format in `git blame`: `git config blame.ignoreRevsFile .git-blame-ignore-revs`.

## App icon

`assets/icon.svg` is the flat master. macOS uses the layered `macos/AppIcon.icon` (open it with Icon Composer), with its own dark variant; Windows uses `windows/Xat/Xat.ico` (16 to 24 px have a simplified drawing) and `TitleIcon.png` in the title bar. After changing the drawing, update all of them.

## Data

Stored in the OS data dir (`~/Library/Application Support/xat` on macOS, `%APPDATA%\xat` on Windows):

- `seen-version` — the last version whose news were seen.
- `whatsapp.db` — session keys (SQLite). Anyone with this file can impersonate this linked device; keep it private.
- `chats-whatsapp.db` — cached chats and messages (last 500 per chat). Version 0.6.0 and older used `chats.json`, which is imported the first time and left as it was.

To try Xat without touching your real chats, set `XAT_DATA_DIR` to another folder. That copy starts empty and asks for its own QR code. It works from 0.7.0 on: older versions ignore it and open your real chats. Never copy `whatsapp.db` there: two copies with the same session break it. On Windows, quit the other Xat first, because only one can be open. On macOS, run the program inside the app:

```sh
XAT_DATA_DIR=~/xat-test ~/Applications/Xat.app/Contents/MacOS/Xat
```

To try it without any account, a debug build of the core has a simulated channel: invented people who answer, no network, and nothing is saved. `XAT_SIMULATED` turns it on and lists the features it has, by the names of the methods of `Channel` in `src/application/ports.rs`. Empty, it can only send and receive text. `XAT_SIMULATED_CHANNELS=2` adds a second one, to see several channels together; it is entered with a form instead of a code, and only the password `wrong` is refused. Set `XAT_DATA_DIR` too, because pictures and files are still kept in Xat's folder.

A debug build of the core can also have our own chat, whose server is in [`server/`](server/README.md), beside WhatsApp. `XAT_OWN_CHAT` is the address of the server. With the invitation, the form creates the account; without it, it logs in. To write to someone new, search for their name. Its session and its chats are in the folder `own-chat`. To have a whole app with these channels, set `CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true` when building it.

```sh
XAT_OWN_CHAT=http://localhost:8787 XAT_DATA_DIR=~/xat-test ~/Applications/Xat.app/Contents/MacOS/Xat
```

Log out of a channel in Settings to delete its session, the chats and the files from this folder. Unlinking the device from your phone deletes the session and the chats.

## Features

- Text chats (1:1 and groups): history sync, live receive, send, read receipts,
  and read chats kept the same on every device.
- Profile pictures for chats and groups, group names, contact names.
- Photos and stickers shown inline (click a photo for full screen); videos and documents download on click and open in your default app.
- Link previews (title, description, thumbnail) on received messages, as the sender's app built them; links in text are clickable on macOS.
- Sent links get a preview too: Xat reads the page (Open Graph tags) while you type and shows the card above the text box; ✕ sends the link as plain text. Only the sender's device contacts the site, like WhatsApp.
- Voice notes: record with 🎤, play inline (Ogg/Opus, pure Rust, no extra installs).
- Any audio can be written down, in the language it is in: right-click it and choose Transcribe. It is done on your computer with [Whisper](https://github.com/ggml-org/whisper.cpp), and the audio is not sent anywhere. The first time it downloads the model (574 MB).
- Send photos, videos, audio and any file with 📎 or by dropping files on the window; the text box becomes the caption.
- Optional: if `ffmpeg` is on PATH, sent videos get a preview thumbnail.

- Replies, edits and deletions.
- Emoji reactions: add, change or remove yours, and see who reacted. They show the ones made on other devices too.
- The header of a 1:1 chat shows when the other person is online, while Xat is in front. WhatsApp hides it from whoever hides their own.
- After an update, a list of what is new.
- Settings (⌘, on macOS, at the bottom of the chat list on Windows): the version of Xat, its language, and the channels, to add one or log out of it.
- With accounts in several channels, a bar beside the chat list shows all the chats or only the ones of a channel.
- The chat list can be hidden to give the conversation the whole window (on Windows, the button in the title bar or Ctrl+B).
- Notifications of new messages while Xat is not in front, except for muted chats.
- On Windows, closing the window keeps Xat running, with an icon next to the clock: a click shows the window again, and "Quit Xat" in its menu closes it. On macOS it keeps running too.

Not yet: inline video playback, delivery ticks.

## Propose an idea

Is something missing, or could something work better? [Open an issue](https://github.com/markdomkan/xat/issues/new) with your proposal:

1. Check the [open issues](https://github.com/markdomkan/xat/issues) first. If your idea is already there, add a comment or a 👍 to it.
2. Describe what you want to do and why it would help you. You don't need to know how to build it.
3. Say if it is for macOS, Windows or both.

Issues are public: don't include real chats, names or phone numbers, in text or in screenshots.

Proposals are the way to collaborate for now. Because the code has no license (see below), please don't send pull requests.

## License

None. The code is public to read, but you have no permission to reuse or distribute it.
