//! WhatsApp identifiers: `34600111222@s.whatsapp.net` (person), `111@lid` (the same person
//! without the number) and `123@g.us` (group). One that names a device of a person
//! (`34600111222:12@s.whatsapp.net`) never leaves this adapter: see `id` and `strip_device`.

use crate::application::incoming::Incoming;
use crate::domain::{Ids, Kind};
use whatsapp_rust::prelude::Jid;

pub struct WhatsAppIds;

impl Ids for WhatsAppIds {
    fn kind(&self, id: &str) -> Kind {
        if id.ends_with("@g.us") {
            Kind::Group
        } else if id.ends_with("@broadcast") || id.ends_with("@newsletter") {
            // Statuses, broadcast lists and channels.
            Kind::Hidden
        } else {
            Kind::Person
        }
    }

    fn number(&self, id: &str) -> Option<String> {
        let number = id.strip_suffix("@s.whatsapp.net")?;
        Some(format!("+{number}"))
    }

    fn tag<'a>(&self, id: &'a str) -> &'a str {
        id.split('@').next().unwrap_or(id)
    }
}

/// The identifier Xat uses for a jid of the library.
pub fn id(jid: &Jid) -> String {
    strip_device(&jid.to_string())
}

/// "34600111222:12@s.whatsapp.net" -> "34600111222@s.whatsapp.net"
pub fn strip_device(jid: &str) -> String {
    match jid.split_once('@') {
        Some((user, server)) => {
            let user = user.split(':').next().unwrap_or(user);
            format!("{user}@{server}")
        }
        None => jid.to_string(),
    }
}

/// The two forms of a person. The chats go under the one with the number.
pub fn same_person(lid: &str, pn: &str) -> Option<Incoming> {
    let (alias, id) = (strip_device(lid), strip_device(pn));
    (alias.ends_with("@lid") && alias != id).then_some(Incoming::SamePerson { alias, id })
}

#[cfg(test)]
#[path = "../../../tests/unit/adapters/whatsapp/ids.rs"]
mod tests;
