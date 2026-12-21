#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")] // no console window on Windows release builds

use wachat_core::{audio, backend, media, store};

use backend::{Command, Shared};
use eframe::egui::{self, Color32, CornerRadius, RichText, Vec2};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use store::{AppState, Avatar, Media, MediaKind, Msg, Status, is_group, pretty_jid};
use tokio::sync::mpsc::UnboundedSender;

const GREEN: Color32 = Color32::from_rgb(0, 168, 132);
const MAX_MEDIA_W: f32 = 320.0;
const MAX_MEDIA_H: f32 = 320.0;

fn main() -> eframe::Result {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("WaChat")
            .with_inner_size([1100.0, 720.0])
            .with_min_inner_size([640.0, 420.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(
        "WaChat",
        options,
        Box::new(|cc| {
            egui_extras::install_image_loaders(&cc.egui_ctx);
            let state: Shared = Arc::new(Mutex::new(AppState::load()));
            let ctx = cc.egui_ctx.clone();
            let tx = backend::spawn(state.clone(), Arc::new(move || ctx.request_repaint()));
            Ok(Box::new(App::new(state, tx)))
        }),
    )
}

/// Things the UI wants from the backend, collected while the state lock is held
/// and sent after it is released.
#[derive(Default)]
struct Wants {
    avatars: Vec<String>,
    downloads: Vec<(String, String)>,
}

/// Something the user clicked inside a message bubble.
enum Action {
    View(String),
    Open(String),
    Download { chat: String, id: String, then: After },
    Play { id: String, path: String },
    TogglePause,
    Copy(String),
    StartEdit { id: String, text: String },
    AskDelete(DeleteReq),
}

/// WhatsApp only allows editing for 15 minutes and deleting for everyone for ~2.5 days.
const EDIT_WINDOW: i64 = 15 * 60;
const REVOKE_WINDOW: i64 = 60 * 60 * 60;

#[derive(Clone)]
struct DeleteReq {
    chat: String,
    id: String,
    from_me: bool,
    sender: Option<String>,
    ts: i64,
    can_everyone: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum After {
    Nothing,
    Open,
    Play,
}

/// Voice note being composed. Pausing stops the microphone and lets the user
/// listen; resuming appends a new take to what was already recorded.
enum Voice {
    Recording { rec: audio::Recorder, prior: Vec<f32>, rate: u32 },
    Paused { samples: Vec<f32>, rate: u32 },
}

const PREVIEW_ID: &str = "__voice_preview__";

struct App {
    state: Shared,
    tx: UnboundedSender<Command>,
    selected: Option<String>,
    search: String,
    draft: String,
    attachments: Vec<PathBuf>,
    qr: Option<(String, egui::TextureHandle)>,
    player: audio::Player,
    voice: Option<Voice>,
    /// Message being edited (its id); the composer holds the new text.
    editing: Option<String>,
    delete_dialog: Option<DeleteReq>,
    copy_request: Option<String>,
    /// Full-screen image viewer.
    viewer: Option<String>,
    /// Message ids to open/play as soon as their download finishes.
    after_download: Vec<(String, After)>,
    requested_downloads: HashSet<String>,
    toast: Option<(String, std::time::Instant)>,
}

impl App {
    fn new(state: Shared, tx: UnboundedSender<Command>) -> Self {
        Self {
            state,
            tx,
            selected: None,
            search: String::new(),
            draft: String::new(),
            attachments: Vec::new(),
            qr: None,
            player: audio::Player::default(),
            voice: None,
            editing: None,
            delete_dialog: None,
            copy_request: None,
            viewer: None,
            after_download: Vec::new(),
            requested_downloads: HashSet::new(),
            toast: None,
        }
    }

    fn notify(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), std::time::Instant::now()));
    }

    fn qr_texture(&mut self, ctx: &egui::Context, code: &str) -> Option<egui::TextureHandle> {
        if let Some((c, tex)) = &self.qr
            && c == code
        {
            return Some(tex.clone());
        }
        let qr = qrcode::QrCode::new(code.as_bytes()).ok()?;
        let width = qr.width();
        let quiet = 4;
        let size = width + quiet * 2;
        let colors = qr.to_colors();
        let mut img = egui::ColorImage::new([size, size], vec![Color32::WHITE; size * size]);
        for y in 0..width {
            for x in 0..width {
                if colors[y * width + x] == qrcode::Color::Dark {
                    img.pixels[(y + quiet) * size + x + quiet] = Color32::BLACK;
                }
            }
        }
        let tex = ctx.load_texture("qr", img, egui::TextureOptions::NEAREST);
        self.qr = Some((code.to_string(), tex.clone()));
        Some(tex)
    }

    fn open_chat(&mut self, ctx: &egui::Context, jid: String) {
        let mut st = self.state.lock().unwrap();
        if let Some(chat) = st.data.chats.get_mut(&jid)
            && chat.unread > 0
        {
            let ids: Vec<(String, Option<String>)> = chat
                .messages
                .iter()
                .rev()
                .filter(|m| !m.from_me && !m.id.starts_with("local-"))
                .take(chat.unread as usize)
                .map(|m| (m.id.clone(), m.sender_jid.clone()))
                .collect();
            chat.unread = 0;
            st.dirty = true;
            let _ = self.tx.send(Command::MarkRead { chat: jid.clone(), ids });
        }
        drop(st);
        if self.selected.as_deref() != Some(jid.as_str()) {
            // Free decoded images of the previous chat; they reload from disk quickly.
            ctx.forget_all_images();
            self.selected = Some(jid);
            self.draft.clear();
            self.attachments.clear();
            self.voice = None;
            self.editing = None;
        }
    }

    fn flush_wants(&mut self, wants: Wants) {
        if !wants.avatars.is_empty() {
            let mut st = self.state.lock().unwrap();
            for jid in wants.avatars {
                if !st.avatars.contains_key(&jid) {
                    st.avatars.insert(jid.clone(), Avatar::Loading);
                    let _ = self.tx.send(Command::FetchAvatar { jid });
                }
            }
        }
        for (chat, id) in wants.downloads {
            if self.requested_downloads.insert(id.clone()) {
                let _ = self.tx.send(Command::Download { chat, id });
            }
        }
    }

    fn handle_action(&mut self, action: Action) {
        match action {
            Action::View(path) => self.viewer = Some(path),
            Action::Open(path) => {
                if let Err(e) = open::that_detached(&path) {
                    self.notify(format!("Could not open file: {e}"));
                }
            }
            Action::Download { chat, id, then } => {
                if then != After::Nothing {
                    self.after_download.push((id.clone(), then));
                }
                self.state.lock().unwrap().failed.remove(&id);
                self.requested_downloads.remove(&id);
                self.flush_wants(Wants { avatars: vec![], downloads: vec![(chat, id)] });
            }
            Action::Play { id, path } => {
                if let Err(e) = self.player.play(&id, &path) {
                    self.notify(format!("Could not play audio: {e}"));
                }
            }
            Action::TogglePause => self.player.toggle_pause(),
            Action::Copy(text) => self.copy_request = Some(text),
            Action::StartEdit { id, text } => {
                self.editing = Some(id);
                self.draft = text;
                self.attachments.clear();
            }
            Action::AskDelete(req) => self.delete_dialog = Some(req),
        }
    }

    /// Open/play media whose download was requested with a follow-up action.
    fn run_after_download(&mut self) {
        if self.after_download.is_empty() {
            return;
        }
        let Some(chat) = self.selected.clone() else { return };
        let mut ready = Vec::new();
        {
            let st = self.state.lock().unwrap();
            let Some(c) = st.data.chats.get(&chat) else { return };
            self.after_download.retain(|(id, then)| {
                if st.failed.contains(id) {
                    return false;
                }
                match c.messages.iter().rev().find(|m| &m.id == id).and_then(|m| m.media.as_ref()).and_then(|m| m.local.clone()) {
                    Some(path) => {
                        ready.push((id.clone(), path, *then));
                        false
                    }
                    None => true,
                }
            });
        }
        for (id, path, then) in ready {
            match then {
                After::Open => self.handle_action(Action::Open(path)),
                After::Play => self.handle_action(Action::Play { id, path }),
                After::Nothing => {}
            }
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let status = self.state.lock().unwrap().status.clone();
        match status {
            Status::Starting => centered(ui, |ui| {
                ui.spinner();
                ui.label("Starting…");
            }),
            Status::Qr(code) => {
                let tex = self.qr_texture(&ctx, &code);
                centered(ui, |ui| {
                    ui.heading("Link WaChat to your phone");
                    ui.add_space(8.0);
                    ui.label("1. Open WhatsApp on your phone");
                    ui.label("2. Go to Settings → Linked devices → Link a device");
                    ui.label("3. Scan this code");
                    ui.add_space(12.0);
                    if let Some(tex) = tex {
                        ui.add(egui::Image::new(&tex).fit_to_exact_size(egui::vec2(300.0, 300.0)));
                    }
                });
            }
            Status::LoggedOut => centered(ui, |ui| {
                ui.heading("This device was logged out");
                ui.label("Preparing a new code to link it again…");
            }),
            _ => self.main_ui(ui, &status),
        }

        // Backend errors become toasts.
        let backend_toast = self.state.lock().unwrap().toast.take();
        if let Some(t) = backend_toast {
            self.notify(t);
        }
        self.run_after_download();
        self.show_viewer(&ctx);
        self.show_delete_dialog(&ctx);
        self.show_toast(&ctx);
        if let Some(text) = self.copy_request.take() {
            ctx.copy_text(text);
            self.notify("Copied");
        }

        if self.player.playing.is_some() || self.voice.is_some() || !self.after_download.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    fn on_exit(&mut self) {
        self.state.lock().unwrap().save();
    }
}

impl App {
    fn main_ui(&mut self, ui: &mut egui::Ui, status: &Status) {
        let ctx = ui.ctx().clone();
        let mut open: Option<String> = None;
        let mut wants = Wants::default();

        // Files dropped anywhere on the window become attachments of the open chat.
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        if !dropped.is_empty() && self.selected.is_some() {
            self.attachments.extend(dropped);
        }

        egui::Panel::left("chats").resizable(true).default_size(340.0).min_size(260.0).show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.heading("Chats");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match status {
                    Status::Syncing => {
                        ui.spinner();
                        ui.weak("Syncing");
                    }
                    Status::Disconnected(msg) => {
                        ui.colored_label(Color32::from_rgb(220, 120, 0), msg);
                    }
                    _ => {}
                });
            });
            ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("🔍 Search").desired_width(f32::INFINITY));
            ui.separator();

            let st = self.state.lock().unwrap();
            let query = self.search.to_lowercase();
            let chats: Vec<_> = st
                .sorted_chats()
                .into_iter()
                .map(|c| (c, st.display_name(&c.jid)))
                .filter(|(_, name)| query.is_empty() || name.to_lowercase().contains(&query))
                .collect();

            let row_h = 64.0;
            egui::ScrollArea::vertical().auto_shrink(false).show_rows(ui, row_h, chats.len(), |ui, range| {
                for (chat, name) in &chats[range] {
                    let selected = self.selected.as_deref() == Some(chat.jid.as_str());
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), row_h), egui::Sense::click());
                    let visuals = ui.visuals().clone();
                    if selected {
                        ui.painter().rect_filled(rect, 6.0, visuals.selection.bg_fill.gamma_multiply(0.5));
                    } else if resp.hovered() {
                        ui.painter().rect_filled(rect, 6.0, visuals.faint_bg_color);
                    }
                    let av = egui::Rect::from_min_size(rect.min + egui::vec2(8.0, 10.0), Vec2::splat(44.0));
                    paint_avatar(ui, &st, &chat.jid, name, av, &mut wants);

                    let painter = ui.painter_at(rect);
                    let left = av.right() + 12.0;
                    let preview = chat.messages.last().map(|m| one_line(&preview_text(m), 48)).unwrap_or_default();
                    let time = chat.messages.last().map(|m| short_time(m.ts)).unwrap_or_default();
                    painter.text(egui::pos2(left, rect.top() + 13.0), egui::Align2::LEFT_TOP, one_line(name, 30), egui::FontId::proportional(15.0), visuals.strong_text_color());
                    painter.text(egui::pos2(left, rect.top() + 35.0), egui::Align2::LEFT_TOP, preview, egui::FontId::proportional(13.0), visuals.weak_text_color());
                    painter.text(
                        egui::pos2(rect.right() - 8.0, rect.top() + 14.0),
                        egui::Align2::RIGHT_TOP,
                        time,
                        egui::FontId::proportional(11.0),
                        if chat.unread > 0 { GREEN } else { visuals.weak_text_color() },
                    );
                    if chat.unread > 0 {
                        let c = egui::pos2(rect.right() - 18.0, rect.top() + 43.0);
                        painter.circle_filled(c, 10.0, GREEN);
                        painter.text(c, egui::Align2::CENTER_CENTER, chat.unread.min(99).to_string(), egui::FontId::proportional(11.0), Color32::WHITE);
                    }
                    if resp.clicked() {
                        open = Some(chat.jid.clone());
                    }
                }
            });
        });

        if let Some(jid) = open {
            self.open_chat(&ctx, jid);
        }

        let mut actions = Vec::new();
        egui::CentralPanel::default().show(ui, |ui| {
            let Some(jid) = self.selected.clone() else {
                ui.centered_and_justified(|ui| {
                    ui.weak("Select a chat to start messaging");
                });
                return;
            };
            let group = is_group(&jid);

            // Header: avatar, name and subtitle.
            {
                let st = self.state.lock().unwrap();
                let name = st.display_name(&jid);
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(40.0), egui::Sense::hover());
                    paint_avatar(ui, &st, &jid, &name, rect, &mut wants);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&name).size(17.0).strong());
                        let sub = if group { "Group".to_string() } else { pretty_jid(&jid) };
                        if sub != name {
                            ui.weak(sub);
                        }
                    });
                });
            }
            ui.separator();

            egui::Panel::bottom("composer").show(ui, |ui| self.composer(ui, &jid));

            let st = self.state.lock().unwrap();
            let Some(chat) = st.data.chats.get(&jid) else { return };
            egui::ScrollArea::vertical().auto_shrink(false).stick_to_bottom(true).id_salt(&jid).show(ui, |ui| {
                let max_w = (ui.available_width() * 0.7).clamp(220.0, 560.0);
                let mut last_day = String::new();
                for m in &chat.messages {
                    let day = day_label(m.ts);
                    if day != last_day {
                        ui.add_space(4.0);
                        ui.vertical_centered(|ui| ui.weak(&day));
                        last_day = day;
                    }
                    let layout = if m.from_me { egui::Layout::right_to_left(egui::Align::TOP) } else { egui::Layout::left_to_right(egui::Align::TOP) };
                    ui.with_layout(layout, |ui| {
                        let sticker = m.media.as_ref().is_some_and(|x| x.kind == MediaKind::Sticker);
                        let fill = if sticker {
                            Color32::TRANSPARENT
                        } else if m.from_me {
                            if ui.visuals().dark_mode { Color32::from_rgb(0, 92, 75) } else { Color32::from_rgb(217, 253, 211) }
                        } else {
                            ui.visuals().faint_bg_color
                        };
                        // The click-sensing scope sits *behind* the bubble's widgets, so buttons and
                        // photos inside keep working while a right-click anywhere opens the menu.
                        let bubble = ui.scope_builder(egui::UiBuilder::new().sense(egui::Sense::click()), |ui| egui::Frame::new().fill(fill).corner_radius(8.0).inner_margin(egui::Margin::symmetric(8, 6)).show(ui, |ui| {
                            ui.set_max_width(max_w);
                            ui.vertical(|ui| {
                                if group && !m.from_me {
                                    let name = m
                                        .sender_jid
                                        .as_ref()
                                        .and_then(|s| st.data.names.get(&st.canonical(s)).cloned())
                                        .or_else(|| m.sender.clone())
                                        .or_else(|| m.sender_jid.as_deref().map(pretty_jid))
                                        .unwrap_or_default();
                                    ui.label(RichText::new(name).small().strong().color(GREEN));
                                }
                                if let Some(media) = &m.media {
                                    let ctx = MediaCtx { st: &st, chat: &jid, msg: m, player: &mut self.player };
                                    if let Some(a) = media_view(ui, ctx, media, &mut wants) {
                                        actions.push(a);
                                    }
                                }
                                if m.deleted {
                                    let t = if m.from_me { "🚫 You deleted this message" } else { "🚫 This message was deleted" };
                                    ui.label(RichText::new(t).italics().weak());
                                } else if !m.text.is_empty() {
                                    ui.add(egui::Label::new(&m.text).wrap().selectable(true));
                                }
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                                    let time = if m.edited { format!("edited {}", clock(m.ts)) } else { clock(m.ts) };
                                    ui.label(RichText::new(time).small().weak());
                                    if m.id.starts_with("local-") && !m.text.contains("⚠ Not sent") {
                                        ui.label(RichText::new("🕓").small().weak()).on_hover_text("Sending…");
                                    }
                                });
                            });
                        }));
                        bubble.response.context_menu(|ui| message_menu(ui, &jid, m, &mut actions));
                    });
                    ui.add_space(4.0);
                }
            });
        });

        self.flush_wants(wants);
        for a in actions {
            self.handle_action(a);
        }
    }

    fn composer(&mut self, ui: &mut egui::Ui, jid: &str) {
        ui.add_space(6.0);

        // Pending attachments.
        if !self.attachments.is_empty() {
            let mut remove = None;
            ui.horizontal_wrapped(|ui| {
                for (i, p) in self.attachments.iter().enumerate() {
                    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let (kind, _) = media::classify(p);
                    egui::Frame::new().fill(ui.visuals().faint_bg_color).corner_radius(6.0).inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(format!("{} {}", kind_icon(kind), one_line(&name, 32)));
                            if ui.small_button("✕").clicked() {
                                remove = Some(i);
                            }
                        });
                    });
                }
            });
            if let Some(i) = remove {
                self.attachments.remove(i);
            }
            ui.add_space(4.0);
        }

        if self.editing.is_some() {
            let mut cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));
            ui.horizontal(|ui| {
                ui.label(RichText::new("✏ Editing message").color(GREEN).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("✕").on_hover_text("Cancel (Esc)").clicked() {
                        cancel = true;
                    }
                });
            });
            if cancel {
                self.editing = None;
                self.draft.clear();
            }
        }

        // A voice note in progress replaces the text box.
        if self.voice.is_some() {
            self.voice_bar(ui, jid);
            ui.add_space(6.0);
            return;
        }

        let mut send = false;
        ui.horizontal(|ui| {
            if self.editing.is_none()
                && ui.add_sized([36.0, 30.0], egui::Button::new("📎")).on_hover_text("Attach photos, videos or files (or drop them here)").clicked()
                && let Some(files) = rfd::FileDialog::new().set_title("Send files").pick_files()
            {
                self.attachments.extend(files);
            }
            let btn_w = 48.0;
            let edit = ui.add(
                egui::TextEdit::multiline(&mut self.draft)
                    .hint_text(if self.attachments.is_empty() { "Type a message" } else { "Add a caption" })
                    .desired_rows(1)
                    .desired_width(ui.available_width() - btn_w - 8.0),
            );
            let enter = edit.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift);
            if enter {
                if self.draft.ends_with('\n') {
                    self.draft.pop();
                }
                edit.request_focus();
            }
            let can_send = !self.draft.trim().is_empty() || !self.attachments.is_empty() || self.editing.is_some();
            if can_send {
                if ui.add_sized([btn_w, 30.0], egui::Button::new(RichText::new("➤").color(Color32::WHITE)).fill(GREEN)).clicked() || enter {
                    send = true;
                }
            } else if ui.add_sized([btn_w, 30.0], egui::Button::new("🎤")).on_hover_text("Record a voice note").clicked() {
                self.player.stop();
                match audio::Recorder::start() {
                    Ok(rec) => self.voice = Some(Voice::Recording { rec, prior: Vec::new(), rate: 0 }),
                    Err(e) => self.notify(e.to_string()),
                }
            }
        });
        if send {
            let mut caption = std::mem::take(&mut self.draft).trim().to_string();
            if let Some(id) = self.editing.take() {
                if !caption.is_empty() {
                    let _ = self.tx.send(Command::Edit { chat: jid.to_string(), id, text: caption });
                }
            } else if self.attachments.is_empty() {
                if !caption.is_empty() {
                    let _ = self.tx.send(Command::Send { chat: jid.to_string(), text: caption });
                }
            } else {
                for path in std::mem::take(&mut self.attachments) {
                    // The caption goes on the first file only.
                    let _ = self.tx.send(Command::SendFile { chat: jid.to_string(), path, caption: std::mem::take(&mut caption) });
                }
            }
        }
        ui.add_space(6.0);
    }

    fn voice_bar(&mut self, ui: &mut egui::Ui, jid: &str) {
        enum Do {
            Nothing,
            Discard,
            Pause,
            Resume,
            Send,
            TogglePreview,
        }
        let mut todo = Do::Nothing;
        let red = Color32::from_rgb(230, 60, 60);
        let send_btn = |ui: &mut egui::Ui| ui.add_sized([48.0, 30.0], egui::Button::new(RichText::new("➤").color(Color32::WHITE)).fill(GREEN)).on_hover_text("Send voice note").clicked();

        ui.horizontal(|ui| {
            if ui.add_sized([36.0, 30.0], egui::Button::new("🗑")).on_hover_text("Discard").clicked() {
                todo = Do::Discard;
            }
            match self.voice.as_ref().unwrap() {
                Voice::Recording { rec, prior, rate } => {
                    let secs = if *rate > 0 { prior.len() as f32 / *rate as f32 } else { 0.0 } + rec.elapsed_secs();
                    let level = rec.level.load(Ordering::Relaxed) as f32 / 1000.0;
                    ui.label(RichText::new("●").color(red));
                    ui.label(duration(secs as u32));
                    let w = (ui.available_width() - 110.0).max(40.0);
                    ui.add(egui::ProgressBar::new(level.sqrt()).desired_width(w).desired_height(8.0));
                    if ui.add_sized([48.0, 30.0], egui::Button::new(RichText::new("⏸").color(red))).on_hover_text("Pause and listen").clicked() {
                        todo = Do::Pause;
                    }
                }
                Voice::Paused { samples, rate } => {
                    let total = samples.len() as f32 / *rate as f32;
                    let previewing = self.player.playing.as_deref() == Some(PREVIEW_ID);
                    let icon = if previewing && !self.player.is_paused() { "⏸" } else { "▶" };
                    if ui.add_sized([34.0, 30.0], egui::Button::new(icon)).on_hover_text("Listen").clicked() {
                        todo = Do::TogglePreview;
                    }
                    let (progress, shown) = if previewing { (self.player.progress(), self.player.position()) } else { (0.0, total) };
                    ui.label(duration(shown as u32));
                    let w = (ui.available_width() - 110.0).max(40.0);
                    ui.add(egui::ProgressBar::new(progress).desired_width(w).desired_height(6.0).fill(GREEN));
                    if ui.add_sized([48.0, 30.0], egui::Button::new(RichText::new("🎤").color(red))).on_hover_text("Continue recording").clicked() {
                        todo = Do::Resume;
                    }
                }
            }
            if send_btn(ui) {
                todo = Do::Send;
            }
        });

        // Stop the microphone and merge the current take into the recording.
        let pause = |voice: Voice| -> anyhow::Result<(Vec<f32>, u32)> {
            match voice {
                Voice::Recording { rec, mut prior, rate } => {
                    let (take, take_rate) = rec.finish()?;
                    if rate == 0 || rate == take_rate {
                        prior.extend(take);
                        Ok((prior, take_rate))
                    } else {
                        prior.extend(audio::resample(&take, take_rate, rate));
                        Ok((prior, rate))
                    }
                }
                Voice::Paused { samples, rate } => Ok((samples, rate)),
            }
        };

        match todo {
            Do::Nothing => {}
            Do::Discard => {
                self.player.stop();
                self.voice = None;
            }
            Do::Pause => match pause(self.voice.take().unwrap()) {
                Ok((samples, rate)) => self.voice = Some(Voice::Paused { samples, rate }),
                Err(e) => self.notify(format!("Recording failed: {e}")),
            },
            Do::Resume => {
                self.player.stop();
                match audio::Recorder::start() {
                    Ok(rec) => {
                        if let Some(Voice::Paused { samples, rate }) = self.voice.take() {
                            self.voice = Some(Voice::Recording { rec, prior: samples, rate });
                        }
                    }
                    Err(e) => self.notify(e.to_string()),
                }
            }
            Do::TogglePreview => {
                if self.player.playing.as_deref() == Some(PREVIEW_ID) {
                    self.player.toggle_pause();
                } else if let Some(Voice::Paused { samples, rate }) = &self.voice {
                    if let Err(e) = self.player.play_samples(PREVIEW_ID, samples, *rate) {
                        self.notify(format!("Could not play audio: {e}"));
                    }
                }
            }
            Do::Send => {
                if self.player.playing.as_deref() == Some(PREVIEW_ID) {
                    self.player.stop();
                }
                match pause(self.voice.take().unwrap()) {
                    Ok((samples, rate)) if samples.len() > rate as usize / 2 => {
                        let _ = self.tx.send(Command::SendVoice { chat: jid.to_string(), samples, rate });
                    }
                    Ok(_) => self.notify("Recording too short"),
                    Err(e) => self.notify(format!("Recording failed: {e}")),
                }
            }
        }
    }

    fn show_delete_dialog(&mut self, ctx: &egui::Context) {
        let Some(req) = self.delete_dialog.clone() else { return };
        let mut choice = None;
        let modal = egui::Modal::new(egui::Id::unique("delete_dialog")).show(ctx, |ui| {
            ui.set_width(300.0);
            ui.heading("Delete message?");
            ui.add_space(10.0);
            ui.vertical_centered_justified(|ui| {
                if req.can_everyone && ui.button(RichText::new("Delete for everyone").color(Color32::from_rgb(230, 60, 60))).clicked() {
                    choice = Some(true);
                }
                if ui.button("Delete for me").clicked() {
                    choice = Some(false);
                }
                if ui.button("Cancel").clicked() {
                    ui.close();
                }
            });
        });
        match choice {
            Some(true) => {
                let _ = self.tx.send(Command::DeleteForEveryone { chat: req.chat, id: req.id });
                self.delete_dialog = None;
            }
            Some(false) => {
                let _ = self.tx.send(Command::DeleteForMe { chat: req.chat, id: req.id, from_me: req.from_me, sender: req.sender, ts: req.ts });
                self.delete_dialog = None;
            }
            None if modal.should_close() => self.delete_dialog = None,
            None => {}
        }
    }

    fn show_viewer(&mut self, ctx: &egui::Context) {
        let Some(path) = self.viewer.clone() else { return };
        let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        egui::Area::new(egui::Id::unique("viewer")).order(egui::Order::Foreground).fixed_pos(egui::Pos2::ZERO).show(ctx, |ui| {
            let screen = ctx.content_rect();
            ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(235));
            let bg = ui.allocate_rect(screen, egui::Sense::click());
            let area = screen.shrink(48.0);
            let img = egui::Image::new(format!("file://{path}")).max_size(area.size()).maintain_aspect_ratio(true);
            ui.put(area, img);
            let bar = egui::Rect::from_min_size(screen.right_top() + egui::vec2(-260.0, 10.0), egui::vec2(250.0, 30.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(bar), |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("✕ Close").clicked() {
                        close = true;
                    }
                    if ui.button("Open in app").clicked() {
                        let _ = open::that_detached(&path);
                    }
                });
            });
            if bg.clicked() {
                close = true;
            }
        });
        if close {
            self.viewer = None;
        }
    }

    fn show_toast(&mut self, ctx: &egui::Context) {
        let Some((text, at)) = &self.toast else { return };
        if at.elapsed() > Duration::from_secs(5) {
            self.toast = None;
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(500));
        egui::Area::new(egui::Id::unique("toast")).anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -80.0)).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.label(text);
            });
        });
    }
}

fn message_menu(ui: &mut egui::Ui, chat: &str, m: &Msg, actions: &mut Vec<Action>) {
    let age = chrono::Utc::now().timestamp() - m.ts;
    let sent = !m.id.starts_with("local-");
    if !m.deleted && !m.text.is_empty() && ui.button("📋 Copy").clicked() {
        actions.push(Action::Copy(m.text.clone()));
        ui.close();
    }
    if m.from_me && sent && !m.deleted && m.media.is_none() && age < EDIT_WINDOW && ui.button("✏ Edit").clicked() {
        actions.push(Action::StartEdit { id: m.id.clone(), text: m.text.clone() });
        ui.close();
    }
    if ui.button("🗑 Delete…").clicked() {
        actions.push(Action::AskDelete(DeleteReq {
            chat: chat.to_string(),
            id: m.id.clone(),
            from_me: m.from_me,
            sender: m.sender_jid.clone(),
            ts: m.ts,
            can_everyone: m.from_me && sent && !m.deleted && age < REVOKE_WINDOW,
        }));
        ui.close();
    }
}

struct MediaCtx<'a> {
    st: &'a AppState,
    chat: &'a str,
    msg: &'a Msg,
    player: &'a mut audio::Player,
}

/// Draws the media part of a bubble. Returns what the user clicked, if anything.
fn media_view(ui: &mut egui::Ui, c: MediaCtx, media: &Media, wants: &mut Wants) -> Option<Action> {
    let id = &c.msg.id;
    let downloading = c.st.downloading.contains(id);
    let failed = c.st.failed.contains(id);
    let dl = |then| Action::Download { chat: c.chat.to_string(), id: id.clone(), then };

    match media.kind {
        MediaKind::Image | MediaKind::Sticker => {
            let size = if media.kind == MediaKind::Sticker { Vec2::splat(150.0) } else { fit(media.width, media.height) };
            let source = media.local.clone().or_else(|| media.thumb.clone());
            if media.local.is_none() && !downloading && !failed && !media.proto.is_empty() {
                // Photos and stickers are small: fetch them as soon as they are on screen.
                wants.downloads.push((c.chat.to_string(), id.clone()));
            }
            let resp = match &source {
                Some(p) => ui.add(egui::Image::new(format!("file://{p}")).fit_to_exact_size(size).corner_radius(6.0).sense(egui::Sense::click())),
                None => placeholder(ui, size, if failed { "⚠ Tap to retry" } else { "📷" }),
            };
            if downloading {
                ui.put(egui::Rect::from_center_size(resp.rect.center(), Vec2::splat(24.0)), egui::Spinner::new());
            }
            if resp.clicked() {
                return match &media.local {
                    Some(p) if media.kind == MediaKind::Image => Some(Action::View(p.clone())),
                    Some(_) => None,
                    None => Some(dl(After::Nothing)),
                };
            }
            resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            None
        }
        MediaKind::Video | MediaKind::Gif => {
            let size = fit(media.width.max(1), media.height.max(1));
            let resp = match &media.thumb {
                Some(p) => ui.add(egui::Image::new(format!("file://{p}")).fit_to_exact_size(size).corner_radius(6.0).sense(egui::Sense::click())),
                None => placeholder(ui, size, ""),
            };
            let center = resp.rect.center();
            ui.painter().circle_filled(center, 24.0, Color32::from_black_alpha(150));
            if downloading {
                ui.put(egui::Rect::from_center_size(center, Vec2::splat(24.0)), egui::Spinner::new().color(Color32::WHITE));
            } else {
                let icon = if media.local.is_some() { "▶" } else { "⬇" };
                ui.painter().text(center, egui::Align2::CENTER_CENTER, icon, egui::FontId::proportional(22.0), Color32::WHITE);
            }
            let label = format!("🎥 {}{}", duration(media.seconds), if media.size > 0 { format!(" · {}", media::human_size(media.size)) } else { String::new() });
            ui.painter().text(resp.rect.left_bottom() + egui::vec2(8.0, -8.0), egui::Align2::LEFT_BOTTOM, label, egui::FontId::proportional(12.0), Color32::WHITE);
            let clicked = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Opens in your video player").clicked();
            if clicked && !downloading {
                return Some(match &media.local {
                    Some(p) => Action::Open(p.clone()),
                    None => dl(After::Open),
                });
            }
            None
        }
        MediaKind::Voice | MediaKind::Audio => {
            let playing = c.player.playing.as_deref() == Some(id.as_str());
            let mut action = None;
            ui.horizontal(|ui| {
                ui.set_min_width(260.0);
                let icon = if downloading {
                    "…"
                } else if playing && !c.player.is_paused() {
                    "⏸"
                } else {
                    "▶"
                };
                if ui.add_sized([34.0, 34.0], egui::Button::new(RichText::new(icon).size(16.0)).corner_radius(17.0)).clicked() && !downloading {
                    action = Some(if playing {
                        Action::TogglePause
                    } else {
                        match &media.local {
                            Some(p) => Action::Play { id: id.clone(), path: p.clone() },
                            None => dl(After::Play),
                        }
                    });
                }
                let progress = if playing { c.player.progress() } else { 0.0 };
                ui.vertical(|ui| {
                    ui.add_space(6.0);
                    ui.add(egui::ProgressBar::new(progress).desired_width(180.0).desired_height(6.0).fill(GREEN));
                    let t = if playing { duration(c.player.position() as u32) } else { duration(media.seconds) };
                    let label = if media.kind == MediaKind::Voice { format!("🎤 {t}") } else { format!("🎵 {t}") };
                    ui.label(RichText::new(label).small().weak());
                });
            });
            if failed {
                ui.colored_label(Color32::from_rgb(220, 120, 0), "⚠ Download failed, tap ▶ to retry");
            }
            action
        }
        MediaKind::Document => {
            let mut action = None;
            let name = media.file_name.clone().unwrap_or_else(|| "Document".into());
            ui.horizontal(|ui| {
                ui.label(RichText::new("📄").size(26.0));
                ui.vertical(|ui| {
                    ui.label(RichText::new(one_line(&name, 40)).strong());
                    let ext = std::path::Path::new(&name).extension().map(|e| e.to_string_lossy().to_uppercase()).unwrap_or_default();
                    ui.weak(format!("{ext} {}", if media.size > 0 { media::human_size(media.size) } else { String::new() }));
                });
                if downloading {
                    ui.spinner();
                } else if media.local.is_some() {
                    if ui.button("Open").clicked() {
                        action = Some(Action::Open(media.local.clone().unwrap()));
                    }
                } else if ui.button("⬇ Download").clicked() {
                    action = Some(dl(After::Open));
                }
            });
            action
        }
    }
}

fn placeholder(ui: &mut egui::Ui, size: Vec2, text: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    ui.painter().rect_filled(rect, 6.0, ui.visuals().extreme_bg_color);
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(18.0), ui.visuals().weak_text_color());
    resp
}

/// Bubble size for a media item, keeping its aspect ratio.
fn fit(w: u32, h: u32) -> Vec2 {
    if w == 0 || h == 0 {
        return egui::vec2(MAX_MEDIA_W, MAX_MEDIA_W * 0.75);
    }
    let (w, h) = (w as f32, h as f32);
    let scale = (MAX_MEDIA_W / w).min(MAX_MEDIA_H / h).min(1.0);
    egui::vec2((w * scale).max(120.0), (h * scale).max(80.0))
}

/// Circle avatar with the profile picture, or initials while it loads / if there is none.
fn paint_avatar(ui: &mut egui::Ui, st: &AppState, jid: &str, name: &str, rect: egui::Rect, wants: &mut Wants) {
    match st.avatars.get(jid) {
        Some(Avatar::Path(p)) => {
            egui::Image::new(format!("file://{p}")).corner_radius(CornerRadius::same((rect.width() / 2.0) as u8)).paint_at(ui, rect);
            return;
        }
        None => wants.avatars.push(jid.to_string()),
        _ => {}
    }
    let hash = jid.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    let hue = (hash % 360) as f32 / 360.0;
    let color: Color32 = egui::ecolor::Hsva::new(hue, 0.45, 0.65, 1.0).into();
    ui.painter().circle_filled(rect.center(), rect.width() / 2.0, color);
    let text = if is_group(jid) && name.is_empty() { "👥".to_string() } else { initials(name) };
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(rect.width() * 0.38), Color32::WHITE);
}

fn initials(name: &str) -> String {
    let letters: String = name.split_whitespace().filter_map(|w| w.chars().find(|c| c.is_alphanumeric())).take(2).collect();
    if letters.is_empty() { "?".into() } else { letters.to_uppercase() }
}

fn kind_icon(kind: MediaKind) -> &'static str {
    match kind {
        MediaKind::Image => "📷",
        MediaKind::Video | MediaKind::Gif => "🎥",
        MediaKind::Audio => "🎵",
        MediaKind::Voice => "🎤",
        MediaKind::Document => "📄",
        MediaKind::Sticker => "🏷",
    }
}

fn preview_text(m: &Msg) -> String {
    if m.deleted {
        return "🚫 Message deleted".into();
    }
    let body = match &m.media {
        Some(media) => {
            let label = match media.kind {
                MediaKind::Image => "Photo".to_string(),
                MediaKind::Video => "Video".into(),
                MediaKind::Gif => "GIF".into(),
                MediaKind::Audio => "Audio".into(),
                MediaKind::Voice => format!("Voice message ({})", duration(media.seconds)),
                MediaKind::Document => media.file_name.clone().unwrap_or_else(|| "Document".into()),
                MediaKind::Sticker => "Sticker".into(),
            };
            let caption = if m.text.is_empty() { label } else { m.text.clone() };
            format!("{} {caption}", kind_icon(media.kind))
        }
        None => m.text.clone(),
    };
    if m.from_me { format!("You: {body}") } else { body }
}

fn duration(secs: u32) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

fn centered(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::CentralPanel::default().show(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.12);
            add(ui);
        });
    });
}

fn one_line(s: &str, max: usize) -> String {
    let line = s.lines().next().unwrap_or("");
    if line.chars().count() > max { format!("{}…", line.chars().take(max).collect::<String>()) } else { line.to_string() }
}

fn local(ts: i64) -> chrono::DateTime<chrono::Local> {
    chrono::DateTime::from_timestamp(ts, 0).unwrap_or_default().with_timezone(&chrono::Local)
}

fn clock(ts: i64) -> String {
    local(ts).format("%H:%M").to_string()
}

fn day_label(ts: i64) -> String {
    let d = local(ts).date_naive();
    let today = chrono::Local::now().date_naive();
    if d == today {
        "Today".into()
    } else if Some(d) == today.pred_opt() {
        "Yesterday".into()
    } else {
        d.format("%d/%m/%Y").to_string()
    }
}

fn short_time(ts: i64) -> String {
    let d = local(ts).date_naive();
    if d == chrono::Local::now().date_naive() { clock(ts) } else { d.format("%d/%m/%y").to_string() }
}
