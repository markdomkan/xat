/** The texts of the pages, in the languages of Xat. */

const TEXTS = {
  // The rest is already in the pages.
  en: {
    remove: "Remove",
    removeWarning:
      "Remove {}? Their account and all their messages are deleted from the server. It cannot be undone.",
    unknown_user: "That user does not exist any more",
    copy: "Copy",
    copied: "Copied",
    expires: "Until {}",
    wrong_admin_key: "That is not the password",
    too_many_attempts: "Too many attempts. Try again in 15 minutes.",
    wrong_invitation: "This link was already used, or has expired. Ask for another one.",
    name_taken: "Someone already has that name",
    invalid_name: "The name has 3 to 32 lower case letters, numbers or _",
    invalid_password: "The password has 8 to 128 characters",
    unavailable: "The server does not answer. Try again in a while.",
  },
  es: {
    adminTitle: "Administración",
    enter: "Entrar",
    users: "Usuarios",
    nobody: "Todavía no hay nadie.",
    remove: "Eliminar",
    removeWarning:
      "¿Eliminar a {}? Se borran del servidor su cuenta y todos sus mensajes. No se puede deshacer.",
    unknown_user: "Ese usuario ya no existe",
    inviteTitle: "Invita a alguien",
    inviteDetail: "Cada enlace sirve para una cuenta y dura 7 días.",
    adminKey: "Contraseña de administrador",
    createLink: "Crear un enlace",
    link: "Envíalo solo a esa persona",
    copy: "Copiar",
    copied: "Copiado",
    expires: "Hasta el {}",
    joinTitle: "Crea tu cuenta",
    joinDetail: "Con el nombre y la contraseña iniciarás sesión en Xat.",
    name: "Nombre",
    nameRule: "De 3 a 32 letras minúsculas, números o _",
    password: "Contraseña",
    passwordRule: "8 caracteres o más",
    createAccount: "Crear la cuenta",
    doneTitle: "Tu cuenta está lista",
    doneDetail: "Abre Xat e inicia sesión con tu nombre y tu contraseña.",
    wrong_admin_key: "Esa no es la contraseña",
    too_many_attempts: "Demasiados intentos. Vuelve a intentarlo en 15 minutos.",
    wrong_invitation: "Este enlace ya se ha usado o ha caducado. Pide otro.",
    name_taken: "Ya hay alguien con ese nombre",
    invalid_name: "El nombre tiene de 3 a 32 letras minúsculas, números o _",
    invalid_password: "La contraseña tiene de 8 a 128 caracteres",
    unavailable: "El servidor no responde. Vuelve a intentarlo en un rato.",
  },
  ca: {
    adminTitle: "Administració",
    enter: "Entra",
    users: "Usuaris",
    nobody: "Encara no hi ha ningú.",
    remove: "Elimina",
    removeWarning:
      "Vols eliminar {}? S'esborren del servidor el seu compte i tots els seus missatges. No es pot desfer.",
    unknown_user: "Aquest usuari ja no existeix",
    inviteTitle: "Convida algú",
    inviteDetail: "Cada enllaç serveix per a un compte i dura 7 dies.",
    adminKey: "Contrasenya d'administrador",
    createLink: "Crea un enllaç",
    link: "Envia'l només a aquesta persona",
    copy: "Copia",
    copied: "Copiat",
    expires: "Fins al {}",
    joinTitle: "Crea el teu compte",
    joinDetail: "Amb el nom i la contrasenya iniciaràs la sessió a Xat.",
    name: "Nom",
    nameRule: "De 3 a 32 lletres minúscules, números o _",
    password: "Contrasenya",
    passwordRule: "8 caràcters o més",
    createAccount: "Crea el compte",
    doneTitle: "El teu compte està a punt",
    doneDetail: "Obre Xat i inicia la sessió amb el teu nom i la teva contrasenya.",
    wrong_admin_key: "Aquesta no és la contrasenya",
    too_many_attempts: "Massa intents. Torna-ho a provar d'aquí a 15 minuts.",
    wrong_invitation: "Aquest enllaç ja s'ha fet servir o ha caducat. Demana'n un altre.",
    name_taken: "Ja hi ha algú amb aquest nom",
    invalid_name: "El nom té de 3 a 32 lletres minúscules, números o _",
    invalid_password: "La contrasenya té de 8 a 128 caràcters",
    unavailable: "El servidor no respon. Torna-ho a provar d'aquí a una estona.",
  },
};

const known = navigator.languages.map((tag) => tag.slice(0, 2)).find((tag) => tag in TEXTS);
export const language = known ?? "en";

export const text = (key) => TEXTS[language][key] ?? TEXTS[language].unavailable;

export function translatePage() {
  document.documentElement.lang = language;
  for (const element of document.querySelectorAll("[data-text]")) {
    element.textContent = TEXTS[language][element.dataset.text] ?? element.textContent;
  }
}
