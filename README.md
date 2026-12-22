# Xat

A lightweight native WhatsApp client. The core is Rust ([whatsapp-rust](https://github.com/jlucaso1/whatsapp-rust)), exposed through UniFFI to native front-ends:

- `macos/`: SwiftUI app.
- `windows/`: WinUI app.

> ⚠️ Unofficial client using the reverse-engineered WhatsApp Web multi-device protocol.
> This may violate Meta's Terms of Service and could get the number suspended.

## Build & run

Requires stable Rust (`rustup`).

- **macOS**: run `./macos/build.sh`. It builds the Rust core, regenerates the Swift bindings, builds `macos/build/Xat.app` and installs it in `~/Applications`.
- **Windows**: run `windows/build.ps1` on Windows (or `./scripts/vm-build.sh` from the Mac to build in the Windows VM).

On first launch, scan the QR code from your phone: WhatsApp → Settings → Linked devices → Link a device.

## Releases and updates

`version` in `Cargo.toml` is the version of both apps. The **Release** workflow (manual, from `main`) builds that version, and publishes it in GitHub Releases. Installed apps look there: Sparkle on macOS, [Velopack](https://velopack.io) on Windows. The **Windows** workflow only makes a test build, and publishes nothing.

macOS only accepts updates signed with our Sparkle key. To set it up once, on the Mac:

1. Run `./macos/build.sh --no-install`, then `macos/.build/artifacts/sparkle/Sparkle/bin/generate_keys`. It keeps the private key in the login keychain and prints the public key.
2. Save the public key in `macos/sparkle-public-key.txt` and commit it.
3. Export the private key with `generate_keys -x <file>`, save its content as the `SPARKLE_PRIVATE_KEY` secret of the repository, and delete the file. Keep the keychain copy: without the key, installed apps cannot update.

Without the public key, the macOS app is built without updates.

The apps have no paid certificate, so the first install shows a warning on both systems. On macOS, permissions such as the microphone can be asked for again after an update.

To test a Windows update without publishing it, set `XAT_UPDATE_FEED` to a folder with the output of `vpk pack`. `windows/test-update.ps1` does the whole cycle.

## App icon

`assets/icon.svg` is the flat master. macOS uses the layered `macos/AppIcon.icon` (open it with Icon Composer), with its own dark variant; Windows uses `windows/Xat/Xat.ico` (16 to 24 px have a simplified drawing) and `TitleIcon.png` in the title bar. After changing the drawing, update all of them.

## Data

Stored in the OS data dir (`~/Library/Application Support/xat` on macOS, `%APPDATA%\xat` on Windows):

- `whatsapp.db` — session keys (SQLite). Anyone with this file can impersonate this linked device; keep it private.
- `chats.json` — cached chats and messages (last 500 per chat).

Delete the folder (or unlink the device from your phone) to log out.

## Features

- Text chats (1:1 and groups): history sync, live receive, send, read receipts.
- Profile pictures for chats and groups, group names, contact names.
- Photos and stickers shown inline (click a photo for full screen); videos and documents download on click and open in your default app.
- Link previews (title, description, thumbnail) on received messages, as the sender's app built them; links in text are clickable on macOS.
- Sent links get a preview too: Xat reads the page (Open Graph tags) while you type and shows the card above the text box; ✕ sends the link as plain text. Only the sender's device contacts the site, like WhatsApp.
- Voice notes: record with 🎤, play inline (Ogg/Opus, pure Rust, no extra installs).
- Send photos, videos, audio and any file with 📎 or by dropping files on the window; the text box becomes the caption.
- Optional: if `ffmpeg` is on PATH, sent videos get a preview thumbnail.

Not yet: inline video playback, delivery ticks, edits/deletes, reactions, notifications.
