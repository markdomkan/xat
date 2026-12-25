use super::*;

fn jid(s: &str) -> Jid {
    s.parse().unwrap()
}

/// Regression: with the device part in `to`, the server returns the receipt to us.
#[test]
fn receipt_goes_to_the_account_not_to_this_device() {
    let chat = jid("34600000001@s.whatsapp.net");
    for t in targets(
        Some(jid("1000:12@lid")),
        Some(jid("34600000000:12@s.whatsapp.net")),
        &chat,
        None,
    ) {
        let node = build_media_retry_receipt(&t.to, "ID", &t.chat, false, None, &[], &[]);
        let to = node.attrs().optional_string("to").unwrap().to_string();
        assert!(!to.contains(':'), "{to}");
    }
}

#[test]
fn dm_is_asked_by_lid_then_by_phone_number() {
    let (chat, lid) = (jid("34600000001@s.whatsapp.net"), jid("2000@lid"));
    assert_eq!(
        targets(
            Some(jid("1000:12@lid")),
            Some(jid("34600000000:12@s.whatsapp.net")),
            &chat,
            Some(&lid)
        ),
        vec![
            Target {
                to: jid("1000@lid"),
                chat: lid
            },
            Target {
                to: jid("34600000000@s.whatsapp.net"),
                chat
            },
        ]
    );
}

#[test]
fn account_without_lid_uses_the_phone_number() {
    let group = jid("120363000000000000@g.us");
    assert_eq!(
        targets(
            None,
            Some(jid("34600000000:3@s.whatsapp.net")),
            &group,
            None
        ),
        vec![Target {
            to: jid("34600000000@s.whatsapp.net"),
            chat: group
        }]
    );
}
