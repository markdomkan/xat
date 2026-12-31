//! Every text Xat shows, in each of its languages. Both apps and the core take them from here.
//!
//! To add one, write a line in `texts!` with the three languages: without one of them the core does
//! not compile. `{}` marks where `localized_with` puts its value.

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    English,
    Spanish,
    Catalan,
}

impl Language {
    /// From a locale such as `ca`, `es-ES` or `en_GB`. Any other language gets English.
    fn of(locale: &str) -> Self {
        let code = locale.split(['-', '_']).next().unwrap_or_default();
        match code.to_ascii_lowercase().as_str() {
            "es" => Self::Spanish,
            "ca" => Self::Catalan,
            _ => Self::English,
        }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

/// The one the app speaks.
pub fn language() -> Language {
    match CURRENT.load(Ordering::Relaxed) {
        1 => Language::Spanish,
        2 => Language::Catalan,
        _ => Language::English,
    }
}

macro_rules! texts {
    ($($key:ident => $en:literal, $es:literal, $ca:literal;)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
        pub enum TextKey {
            $($key),*
        }

        impl TextKey {
            pub fn in_language(self, language: Language) -> &'static str {
                match self {
                    $(TextKey::$key => match language {
                        Language::English => $en,
                        Language::Spanish => $es,
                        Language::Catalan => $ca,
                    }),*
                }
            }
        }

        $(const _: () = assert_translated($en, $es, $ca);)*
    };
}

/// Fails to compile when a language misses a text, or the `{}` that `localized_with` fills.
const fn assert_translated(english: &str, spanish: &str, catalan: &str) {
    assert!(!english.is_empty() && !spanish.is_empty() && !catalan.is_empty());
    let holes = count_holes(english);
    assert!(holes <= 1, "localized_with fills only one");
    assert!(count_holes(spanish) == holes && count_holes(catalan) == holes);
}

const fn count_holes(text: &str) -> usize {
    let bytes = text.as_bytes();
    let (mut holes, mut at) = (0, 1);
    while at < bytes.len() {
        if bytes[at - 1] == b'{' && bytes[at] == b'}' {
            holes += 1;
        }
        at += 1;
    }
    holes
}

texts! {
    // Words used in several places.
    You => "You", "Tú", "Tu";
    Cancel => "Cancel", "Cancelar", "Cancel·la";
    Remove => "Remove", "Quitar", "Treu";
    Reply => "Reply", "Responder", "Respon";
    Copy => "Copy", "Copiar", "Copia";
    Edit => "Edit", "Editar", "Edita";
    Open => "Open", "Abrir", "Obre";
    Download => "Download", "Descargar", "Baixa";
    Downloading => "Downloading…", "Descargando…", "Baixant…";
    Search => "Search", "Buscar", "Cerca";
    Today => "Today", "Hoy", "Avui";
    Yesterday => "Yesterday", "Ayer", "Ahir";

    // The icon next to the clock, on Windows.
    QuitXat => "Quit Xat", "Cerrar Xat", "Tanca Xat";

    // Linking the phone and starting.
    ChooseChannel => "Choose how to get in", "Elige por dónde quieres entrar", "Tria per on vols entrar";
    AddMoreChannels => "You can add the others later in Settings.", "Puedes añadir los demás más tarde en los ajustes.", "Pots afegir els altres més tard a la configuració.";
    ContinueWithChannel => "Continue", "Continuar", "Continua";
    LinkWithPhone => "Link Xat to your phone with a QR code", "Vincula Xat con tu teléfono con un código QR", "Vincula Xat amb el telèfon amb un codi QR";
    LinkTitle => "Link Xat to your phone", "Vincula Xat con tu teléfono", "Vincula Xat amb el telèfon";
    LinkStepOpen => "Open WhatsApp on your phone", "Abre WhatsApp en tu teléfono", "Obre el WhatsApp al telèfon";
    LinkStepDevices => "Go to Settings → Linked devices → Link a device", "Ve a Ajustes → Dispositivos vinculados → Vincular un dispositivo", "Ves a Configuració → Dispositius vinculats → Vincula un dispositiu";
    LinkStepScan => "Scan this code", "Escanea este código", "Escaneja aquest codi";
    ExpiresIn => "Expires in {}", "Caduca en {}", "Caduca d'aquí a {}";
    CodeExpired => "The code has expired", "El código ha caducado", "El codi ha caducat";
    NewCode => "Show a new code", "Mostrar un código nuevo", "Mostra un codi nou";
    LoginTitle => "Log in to your account", "Inicia sesión en tu cuenta", "Inicia la sessió al teu compte";
    LogInWithPassword => "Log in with your name and password", "Inicia sesión con tu nombre y contraseña", "Inicia la sessió amb el teu nom i contrasenya";
    LoginName => "Name", "Nombre", "Nom";
    LoginPassword => "Password", "Contraseña", "Contrasenya";
    LogIn => "Log in", "Iniciar sesión", "Inicia la sessió";
    LoginIncomplete => "Fill in what is missing", "Rellena lo que falta", "Omple el que falta";
    LoginRefused => "The name or the password is wrong", "El nombre o la contraseña no son correctos", "El nom o la contrasenya no són correctes";
    LoginInvitation => "Invitation (only to create the account)", "Invitación (solo para crear la cuenta)", "Invitació (només per crear el compte)";
    LoginNameTaken => "Someone already has that name", "Ya hay alguien con ese nombre", "Ja hi ha algú amb aquest nom";
    LoginInvitationWrong => "The invitation is wrong", "La invitación no es correcta", "La invitació no és correcta";
    LoginNameInvalid => "The name has 3 to 32 lower case letters, numbers or _", "El nombre tiene de 3 a 32 letras minúsculas, números o _", "El nom té de 3 a 32 lletres minúscules, números o _";
    LoginPasswordShort => "The password has at least 8 characters", "La contraseña tiene al menos 8 caracteres", "La contrasenya té com a mínim 8 caràcters";
    LoginUnavailable => "The service does not answer. Try again in a while.", "El servicio no responde. Vuelve a intentarlo en un rato.", "El servei no respon. Torna-ho a provar d'aquí a una estona.";
    Starting => "Starting…", "Iniciando…", "Iniciant…";
    LoggedOutTitle => "This device was logged out", "Se ha cerrado la sesión en este dispositivo", "S'ha tancat la sessió en aquest dispositiu";
    SyncingChats => "Syncing chats…", "Sincronizando chats…", "Sincronitzant els xats…";
    Reconnecting => "Reconnecting…", "Reconectando…", "Reconnectant…";
    DatabaseError => "Database error: {}", "Error de la base de datos: {}", "Error de la base de dades: {}";
    StartupError => "Startup error: {}", "Error al iniciar: {}", "Error en iniciar: {}";

    // Chat list and header.
    NoChatTitle => "No Conversation Selected", "Ninguna conversación seleccionada", "Cap conversa seleccionada";
    NoChatDetail => "Choose a chat from the sidebar.", "Elige un chat en la barra lateral.", "Tria un xat a la barra lateral.";
    NewChatWith => "New chat with {}", "Chat nuevo con {}", "Xat nou amb {}";
    SelectChat => "Select a chat to start messaging", "Selecciona un chat para empezar a escribir", "Selecciona un xat per començar a escriure";
    Group => "Group", "Grupo", "Grup";
    Online => "Online", "En línea", "En línia";
    ShowChats => "Show chats", "Mostrar los chats", "Mostra els xats";
    HideChats => "Hide chats", "Ocultar los chats", "Amaga els xats";
    YouPrefix => "You: {}", "Tú: {}", "Tu: {}";
    MessageDeletedPreview => "🚫 Message deleted", "🚫 Mensaje eliminado", "🚫 Missatge suprimit";
    Photo => "📷 Photo", "📷 Foto", "📷 Foto";
    Video => "🎥 Video", "🎥 Vídeo", "🎥 Vídeo";
    Audio => "🎵 Audio", "🎵 Audio", "🎵 Àudio";
    VoiceMessage => "🎤 Voice message ({})", "🎤 Mensaje de voz ({})", "🎤 Missatge de veu ({})";
    Sticker => "Sticker", "Sticker", "Adhesiu";
    Document => "Document", "Documento", "Document";
    Location => "📍 Location", "📍 Ubicación", "📍 Ubicació";
    Contact => "Contact", "Contacto", "Contacte";

    // Messages.
    YouDeletedMessage => "You deleted this message", "Has eliminado este mensaje", "Has suprimit aquest missatge";
    MessageWasDeleted => "This message was deleted", "Se ha eliminado este mensaje", "S'ha suprimit aquest missatge";
    YouDeletedAMessage => "You deleted a message", "Has eliminado un mensaje", "Has suprimit un missatge";
    SomeoneDeletedAMessage => "{} deleted a message", "{} ha eliminado un mensaje", "{} ha suprimit un missatge";
    Someone => "Someone", "Alguien", "Algú";
    Edited => "Edited", "Editado", "Editat";
    EditedLowercase => "edited", "editado", "editat";
    Sending => "Sending…", "Enviando…", "Enviant…";
    SendingLowercase => "sending", "enviando", "enviant";
    NotSent => "⚠ Not sent: {}", "⚠ No enviado: {}", "⚠ No enviat: {}";
    WaitingForMessage => "⏳ Waiting for this message. This may take a while.", "⏳ Esperando este mensaje. Puede tardar un poco.", "⏳ S'està esperant aquest missatge. Pot trigar una mica.";
    OpenOnPhone => "📱 Open WhatsApp on your phone to see this message.", "📱 Abre WhatsApp en tu teléfono para ver este mensaje.", "📱 Obre el WhatsApp al telèfon per veure aquest missatge.";
    AskingPhone => "Asking your phone…", "Pidiéndolo a tu teléfono…", "Demanant-ho al telèfon…";
    Failed => "Failed", "Error", "Error";
    DownloadFailedShort => "Download failed", "No se ha podido descargar", "No s'ha pogut baixar";
    TapToRetry => "Tap to retry", "Pulsa para reintentar", "Prem per tornar-ho a provar";
    ShowOriginal => "Show original message", "Mostrar el mensaje original", "Mostra el missatge original";
    OriginalNotLoaded => "The original message isn't loaded", "El mensaje original no está cargado", "El missatge original no està carregat";
    ReplyToQuote => "Reply to {}", "Respuesta a {}", "Resposta a {}";
    LinkLabel => "Link: {}", "Enlace: {}", "Enllaç: {}";
    OpenLink => "Open Link", "Abrir enlace", "Obre l'enllaç";
    CopyLink => "Copy Link", "Copiar enlace", "Copia l'enllaç";

    // Deleting.
    Delete => "Delete…", "Eliminar…", "Suprimeix…";
    DeleteTitle => "Delete message?", "¿Eliminar el mensaje?", "Vols suprimir el missatge?";
    DeleteChoice => "You can delete it for everyone in this chat or only on this device.", "Puedes eliminarlo para todos los del chat o solo en este dispositivo.", "Pots suprimir-lo per a tothom del xat o només en aquest dispositiu.";
    DeleteHereOnly => "It will be deleted on this device.", "Se eliminará en este dispositivo.", "Se suprimirà en aquest dispositiu.";
    DeleteForEveryone => "Delete for Everyone", "Eliminar para todos", "Suprimeix per a tothom";
    DeleteForMe => "Delete for Me", "Eliminar para mí", "Suprimeix per a mi";

    // Reactions.
    React => "React", "Reaccionar", "Reacciona";
    ReactEllipsis => "React…", "Reaccionar…", "Reacciona…";
    MoreEmojis => "More emojis", "Más emojis", "Més emojis";
    SearchEmoji => "Search emoji", "Buscar emoji", "Cerca un emoji";
    NoEmojiFound => "No emoji found", "No se ha encontrado ningún emoji", "No s'ha trobat cap emoji";
    SeeWhoReacted => "See who reacted", "Ver quién ha reaccionado", "Mostra qui hi ha reaccionat";
    EmojiSmileys => "Smileys", "Caritas", "Cares";
    EmojiPeople => "People", "Personas", "Persones";
    EmojiAnimals => "Animals & Nature", "Animales y naturaleza", "Animals i natura";
    EmojiFood => "Food & Drink", "Comida y bebida", "Menjar i beguda";
    EmojiTravel => "Travel & Places", "Viajes y lugares", "Viatges i llocs";
    EmojiActivities => "Activities", "Actividades", "Activitats";
    EmojiObjects => "Objects", "Objetos", "Objectes";
    EmojiSymbols => "Symbols", "Símbolos", "Símbols";
    EmojiFlags => "Flags", "Banderas", "Banderes";

    // Writing.
    MessagePlaceholder => "Message", "Mensaje", "Missatge";
    AddCaption => "Add a caption", "Añade un comentario", "Afegeix un peu";
    Editing => "Editing", "Editando", "Editant";
    EditingMessage => "Editing message", "Editando el mensaje", "Editant el missatge";
    CancelEsc => "Cancel (Esc)", "Cancelar (Esc)", "Cancel·la (Esc)";
    ReplyingTo => "Replying to {}", "Respondiendo a {}", "Responent a {}";
    CancelReply => "Cancel reply", "Cancelar la respuesta", "Cancel·la la resposta";
    CancelReplyEsc => "Cancel reply (Esc)", "Cancelar la respuesta (Esc)", "Cancel·la la resposta (Esc)";
    LoadingPreview => "Loading preview…", "Cargando la vista previa…", "Carregant la previsualització…";
    RemovePreview => "Remove preview", "Quitar la vista previa", "Treu la previsualització";
    SendWithoutPreview => "Send the link without a preview", "Enviar el enlace sin vista previa", "Envia l'enllaç sense previsualització";
    Attach => "Attach", "Adjuntar", "Adjunta";
    AttachHint => "Attach photos, videos or files (or drop them on the chat)", "Adjunta fotos, vídeos o archivos (o suéltalos en el chat)", "Adjunta fotos, vídeos o fitxers (o deixa'ls anar al xat)";
    ChooseFiles => "Choose photos, videos or files to send", "Elige las fotos, vídeos o archivos que quieras enviar", "Tria les fotos, vídeos o fitxers que vulguis enviar";
    Send => "Send (Enter)", "Enviar (Intro)", "Envia (Retorn)";

    // Voice notes.
    RecordVoice => "Record a voice note", "Grabar una nota de voz", "Grava una nota de veu";
    SendVoice => "Send voice note", "Enviar la nota de voz", "Envia la nota de veu";
    Discard => "Discard", "Descartar", "Descarta";
    Listen => "Listen", "Escuchar", "Escolta";
    ContinueRecording => "Continue recording", "Seguir grabando", "Continua gravant";
    PauseAndListen => "Pause and listen", "Pausar y escuchar", "Posa en pausa i escolta";
    RecordingTooShort => "Recording too short", "La grabación es demasiado corta", "La gravació és massa curta";
    RecordingFailed => "Recording failed: {}", "No se ha podido grabar: {}", "No s'ha pogut gravar: {}";
    MicrophoneUnavailable => "Microphone unavailable: {}", "Micrófono no disponible: {}", "Micròfon no disponible: {}";
    MicrophoneFailed => "Microphone thread failed", "El micrófono ha fallado", "El micròfon ha fallat";

    // The text of an audio.
    Transcribe => "Transcribe", "Transcribir", "Transcriu";
    TranscribeFirstTime => "Transcribe (downloads {} MB the first time)", "Transcribir (la primera vez descarga {} MB)", "Transcriu (el primer cop baixa {} MB)";
    Transcribing => "Transcribing…", "Transcribiendo…", "Transcrivint…";
    PreparingTranscription => "Downloading what it needs to transcribe… {} %", "Descargando lo necesario para transcribir… {} %", "Baixant el que cal per transcriure… {} %";
    NoSpeechFound => "Nothing is said in this audio", "En este audio no se dice nada", "En aquest àudio no es diu res";
    TranscriptionFailed => "Could not transcribe the audio: {}", "No se ha podido transcribir el audio: {}", "No s'ha pogut transcriure l'àudio: {}";

    // Errors.
    CouldNotReadFile => "Could not read file: {}", "No se ha podido leer el archivo: {}", "No s'ha pogut llegir el fitxer: {}";
    CouldNotEncodeAudio => "Could not encode audio: {}", "No se ha podido codificar el audio: {}", "No s'ha pogut codificar l'àudio: {}";
    CouldNotEdit => "Could not edit message: {}", "No se ha podido editar el mensaje: {}", "No s'ha pogut editar el missatge: {}";
    CouldNotDelete => "Could not delete message: {}", "No se ha podido eliminar el mensaje: {}", "No s'ha pogut suprimir el missatge: {}";
    CouldNotReact => "Could not send reaction: {}", "No se ha podido enviar la reacción: {}", "No s'ha pogut enviar la reacció: {}";
    DownloadFailed => "Download failed: {}", "No se ha podido descargar: {}", "No s'ha pogut baixar: {}";
    NotLoggedIn => "not logged in", "no hay ninguna sesión iniciada", "no hi ha cap sessió iniciada";
    MediaGone => "This media is no longer on your phone. Ask for it to be sent again.", "Este archivo ya no está en tu teléfono. Pide que te lo vuelvan a enviar.", "Aquest fitxer ja no és al telèfon. Demana que te'l tornin a enviar.";
    PhoneDidNotAnswer => "Your phone did not answer. Open WhatsApp on it and try again.", "Tu teléfono no ha respondido. Abre WhatsApp en él e inténtalo otra vez.", "El telèfon no ha respost. Obre-hi el WhatsApp i torna-ho a provar.";
    ChatsDamaged => "Your saved chats could not be read. A copy was kept as {}", "No se han podido leer tus chats guardados. Se ha guardado una copia como {}", "No s'han pogut llegir els xats desats. Se n'ha guardat una còpia com a {}";
    ChatsUnreadable => "Your saved chats could not be read. New messages will not be saved", "No se han podido leer tus chats guardados. Los mensajes nuevos no se guardarán", "No s'han pogut llegir els xats desats. Els missatges nous no es desaran";

    // What is new, after an update.
    WhatsNew => "What’s New in Xat", "Novedades de Xat", "Novetats del Xat";
    VersionNumber => "Version {}", "Versión {}", "Versió {}";
    CloseNews => "Continue", "Continuar", "Continua";

    // Settings.
    ShowNews => "What’s New…", "Ver novedades…", "Mostra les novetats…";
    NewsUnavailable => "Could not load what’s new. Try again later.", "No se han podido cargar las novedades. Inténtalo más tarde.", "No s'han pogut carregar les novetats. Torna-ho a provar més tard.";
    Settings => "Settings", "Ajustes", "Configuració";
    SettingsHint => "Settings (⌘,)", "Ajustes (⌘,)", "Configuració (⌘,)";
    Back => "Back (Esc)", "Atrás (Esc)", "Enrere (Esc)";
    Version => "Version", "Versión", "Versió";
    LogOut => "Log Out", "Cerrar sesión", "Tanca la sessió";
    LogOutEllipsis => "Log Out…", "Cerrar sesión…", "Tanca la sessió…";
    LogOutTitle => "Log out of {}?", "¿Cerrar la sesión de {}?", "Vols tancar la sessió de {}?";
    LogOutWarning => "Your {} chats and files will be deleted from this computer. Your phone keeps them.", "Tus chats y archivos de {} se borrarán de este ordenador. Tu teléfono los conserva.", "Els xats i fitxers de {} s'esborraran d'aquest ordinador. El telèfon els conserva.";
    LogOutOffline => "Xat is offline, so also remove this device on your phone, in WhatsApp → Linked devices.", "Xat no tiene conexión: quita también este dispositivo en tu teléfono, en WhatsApp → Dispositivos vinculados.", "Xat no té connexió: treu també aquest dispositiu al telèfon, a WhatsApp → Dispositius vinculats.";
    General => "General", "General", "General";
    Channels => "Channels", "Canales", "Canals";
    AllChannels => "All", "Todo", "Tot";
    AddChannel => "Add", "Añadir", "Afegeix";
    ChannelConnected => "Connected", "Conectado", "Connectat";
    ChannelNotLinked => "Not linked", "Sin vincular", "Sense vincular";
    ChannelUnlinking => "Logging out…", "Cerrando la sesión…", "S'està tancant la sessió…";
    AppLanguage => "Language", "Idioma", "Idioma";
    SystemLanguage => "Same as the system", "El del sistema", "El del sistema";
    // Each language says its own name in all of them.
    CatalanName => "Català", "Català", "Català";
    SpanishName => "Castellano", "Castellano", "Castellano";
    EnglishName => "English", "English", "English";
    RestartForLanguage => "Restart Xat to use the new language.", "Reinicia Xat para usar el nuevo idioma.", "Reinicia Xat per fer servir l'idioma nou.";

    // Menus and updates.
    ChatMenu => "Chat", "Chat", "Xat";
    ReplyToLast => "Reply to Last Message", "Responder al último mensaje", "Respon a l'últim missatge";
    CheckForUpdates => "Check for Updates…", "Buscar actualizaciones…", "Cerca actualitzacions…";
    CheckingForUpdates => "Checking for updates…", "Buscando actualizaciones…", "Cercant actualitzacions…";
    UpToDate => "Xat is up to date.", "Xat está actualizado.", "El Xat està actualitzat.";
    UpdateCheckFailed => "Could not check for updates. Try again later.", "No se han podido buscar actualizaciones. Inténtalo más tarde.", "No s'han pogut cercar actualitzacions. Torna-ho a provar més tard.";
    UpdateReady => "Xat {} is ready to install.", "Xat {} está listo para instalarse.", "Xat {} està a punt per instal·lar-se.";
    Restart => "Restart", "Reiniciar", "Reinicia";
}

/// The apps call it once, before anything else, with the language the user chose or the system's.
#[uniffi::export]
pub fn set_language(locale: String) {
    CURRENT.store(Language::of(&locale) as u8, Ordering::Relaxed);
}

/// The text in the language of the app.
#[uniffi::export]
pub fn localized(key: TextKey) -> String {
    key.in_language(language()).to_string()
}

/// The same, with a value where the text says `{}`.
#[uniffi::export]
pub fn localized_with(key: TextKey, value: String) -> String {
    key.in_language(language()).replacen("{}", &value, 1)
}

/// The notice that a message was refused, as it is saved inside it: in English.
pub fn not_sent_notice(error: &str) -> String {
    let notice = TextKey::NotSent.in_language(Language::English);
    notice.replace("{}", error)
}

/// Whether the text of a message has that notice.
pub fn says_not_sent(text: &str) -> bool {
    text.lines()
        .any(|line| line.starts_with(&not_sent_notice("")))
}

/// Some notices are saved inside the messages, always in English: the text of a message as the user
/// reads it.
pub fn shown(text: &str) -> String {
    shown_in(language(), text)
}

fn shown_in(language: Language, text: &str) -> String {
    use TextKey::{Location, NotSent, OpenOnPhone, WaitingForMessage};
    for notice in [WaitingForMessage, OpenOnPhone, Location] {
        if text == notice.in_language(Language::English) {
            return notice.in_language(language).to_string();
        }
    }
    let mark = not_sent_notice("");
    let translated = NotSent.in_language(language).replace("{}", "");
    text.split('\n')
        .map(|line| match line.strip_prefix(&mark) {
            Some(error) => format!("{translated}{error}"),
            None => line.to_string(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_comes_from_the_locale_and_english_is_the_fallback() {
        assert_eq!(Language::of("ca-ES"), Language::Catalan);
        assert_eq!(Language::of("es_419"), Language::Spanish);
        assert_eq!(Language::of("ES"), Language::Spanish);
        assert_eq!(Language::of("fr-FR"), Language::English);
        assert_eq!(Language::of(""), Language::English);
    }

    #[test]
    fn saved_notices_are_read_in_the_language_of_the_app() {
        let waiting = TextKey::WaitingForMessage.in_language(Language::English);
        assert_eq!(
            shown_in(Language::Spanish, waiting),
            "⏳ Esperando este mensaje. Puede tardar un poco."
        );
        assert_eq!(
            shown_in(Language::Catalan, "hello\n⚠ Not sent: offline"),
            "hello\n⚠ No enviat: offline"
        );
        assert_eq!(
            shown_in(Language::Catalan, "📍 Location here"),
            "📍 Location here"
        );
    }
}
