# WaChat

A lightweight native WhatsApp client in Rust (egui + [whatsapp-rust](https://github.com/jlucaso1/whatsapp-rust)).
Runs on macOS and Windows.

> ⚠️ Unofficial client using the reverse-engineered WhatsApp Web multi-device protocol.
> This may violate Meta's Terms of Service and could get the number suspended.

## Build & run

Requires stable Rust (`rustup`).

```bash
cargo run --release
```

- **macOS**: run `./scripts/bundle-macos.sh` to build `target/WaChat.app` (needed so macOS asks for microphone permission for voice notes), then `open target/WaChat.app`.
- **Windows**: build on Windows (MSVC toolchain, Visual Studio Build Tools) with the same command; output is `target\release\wachat.exe` (no console window in release).

On first launch, scan the QR code from your phone: WhatsApp → Settings → Linked devices → Link a device.

## Data

Stored in the OS data dir (`~/Library/Application Support/wachat` on macOS, `%APPDATA%\wachat` on Windows):

- `whatsapp.db` — session keys (SQLite). Anyone with this file can impersonate this linked device; keep it private.
- `chats.json` — cached chats and messages (last 500 per chat).

Delete the folder (or unlink the device from your phone) to log out.

## Features

- Text chats (1:1 and groups): history sync, live receive, send, read receipts.
- Profile pictures for chats and groups, group names, contact names.
- Photos and stickers shown inline (click a photo for full screen); videos and documents download on click and open in your default app.
- Voice notes: record with 🎤, play inline (Ogg/Opus, pure Rust, no extra installs).
- Send photos, videos, audio and any file with 📎 or by dropping files on the window; the text box becomes the caption.
- Optional: if `ffmpeg` is on PATH, sent videos get a preview thumbnail.

Not yet: inline video playback, delivery ticks, edits/deletes, reactions, notifications.
