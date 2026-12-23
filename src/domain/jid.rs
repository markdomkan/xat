//! WhatsApp identifiers: `34600111222@s.whatsapp.net` (person), `111@lid` (the same person
//! without the number) and `123@g.us` (group).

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

pub fn pretty_jid(jid: &str) -> String {
    let user = jid.split('@').next().unwrap_or(jid);
    if jid.ends_with("@s.whatsapp.net") {
        format!("+{user}")
    } else {
        user.to_string()
    }
}

pub fn is_group(jid: &str) -> bool {
    jid.ends_with("@g.us")
}

/// Not a group, a channel or a broadcast list.
pub fn is_person(jid: &str) -> bool {
    jid.ends_with("@s.whatsapp.net") || jid.ends_with("@lid")
}

/// Statuses, broadcast lists and channels: Xat does not show them.
pub fn is_broadcast(jid: &str) -> bool {
    jid.ends_with("@broadcast") || jid.ends_with("@newsletter")
}

/// WhatsApp's privacy placeholder for a hidden number, e.g. "+34∙∙∙∙∙∙∙70".
pub fn is_masked_number(name: &str) -> bool {
    name.contains(['∙', '•'])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jids_are_cleaned_up() {
        let ana = "34600000001@s.whatsapp.net";
        assert_eq!(strip_device("34600000001:12@s.whatsapp.net"), ana);
        assert_eq!(pretty_jid(ana), "+34600000001");
        assert_eq!(pretty_jid("111@lid"), "111");
    }
}
