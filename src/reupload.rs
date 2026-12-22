//! Media retry: WhatsApp deletes media from its CDN about 30 days after it was sent. Like
//! WhatsApp Web, send a `server-error` receipt so the phone uploads its copy again and answers
//! with a `mediaretry` notification holding the new direct path.
//!
//! whatsapp-rust 0.7 has `client.media_reupload()` for this, but it addresses the receipt to our
//! own device (`number:12@…`), so the server hands it back to us and the phone never sees it.
//! It has to go to the account, without the device part. The receipt is built here instead.

use crate::domain::is_group;
use std::time::Duration;
use tokio::time::{Instant, timeout_at};
use whatsapp_rust::prelude::*;
use whatsapp_rust::wacore::media_retry::{
    build_media_retry_receipt, encrypt_media_retry_receipt, parse_media_retry_notification,
};
use whatsapp_rust::{MediaRetryResult, NodeFilter};

/// Wait before trying the next form of the request; an answer to an earlier one still counts.
const NEXT_FORM: Duration = Duration::from_secs(10);
/// Wait after the last request: the phone may have to wake up and upload the file.
const LAST_FORM: Duration = Duration::from_secs(20);

/// The message whose media expired.
pub struct Expired<'a> {
    pub id: &'a str,
    /// Chat as stored, and its LID form when it is a DM stored under the phone number.
    pub chat: &'a str,
    pub chat_lid: Option<&'a str>,
    pub from_me: bool,
    pub sender: Option<&'a str>,
    pub media_key: &'a [u8],
}

/// Where to send the receipt (`to`) and how to name the chat in it.
#[derive(Debug, PartialEq)]
struct Target {
    to: Jid,
    chat: Jid,
}

/// The LID form is what WhatsApp Web sends today; the phone-number form covers accounts and
/// chats the phone hasn't moved to LIDs.
fn targets(
    own_lid: Option<Jid>,
    own_pn: Option<Jid>,
    chat: &Jid,
    chat_lid: Option<&Jid>,
) -> Vec<Target> {
    let lid = own_lid.map(|to| Target {
        to: to.to_non_ad(),
        chat: chat_lid.unwrap_or(chat).to_non_ad(),
    });
    let pn = own_pn.map(|to| Target {
        to: to.to_non_ad(),
        chat: chat.to_non_ad(),
    });
    lid.into_iter().chain(pn).collect()
}

/// Ask the phone to upload the media again. Returns the new direct path, or a message for the user.
pub async fn request(client: &Client, m: &Expired<'_>) -> Result<String, String> {
    let failed = |e: &dyn std::fmt::Display| format!("Download failed: {e}");
    let chat: Jid = m.chat.parse().map_err(|e| failed(&e))?;
    let chat_lid = m.chat_lid.and_then(|j| j.parse::<Jid>().ok());
    let participant = m
        .sender
        .filter(|_| is_group(m.chat) && !m.from_me)
        .and_then(|s| s.parse::<Jid>().ok());
    let targets = targets(client.lid(), client.pn(), &chat, chat_lid.as_ref());
    if targets.is_empty() {
        return Err("Download failed: not logged in".into());
    }

    let listen = || {
        client.wait_for_node(
            NodeFilter::tag("notification")
                .attr("type", "mediaretry")
                .attr("id", m.id),
        )
    };
    // Listen before sending, so a fast answer isn't missed.
    let mut answer = listen();
    let mut refusals = 0;
    for (i, target) in targets.iter().enumerate() {
        let (ciphertext, iv) =
            encrypt_media_retry_receipt(m.media_key, m.id).map_err(|e| failed(&e))?;
        let receipt = build_media_retry_receipt(
            &target.to,
            m.id,
            &target.chat,
            m.from_me,
            participant.as_ref(),
            &ciphertext,
            &iv,
        );
        client.send_node(receipt).await.map_err(|e| failed(&e))?;
        let sent = i + 1;
        let deadline = Instant::now()
            + if sent < targets.len() {
                NEXT_FORM
            } else {
                LAST_FORM
            };
        // Once every request sent so far was refused there is nothing left to wait for.
        while refusals < sent {
            let Ok(node) = timeout_at(deadline, &mut answer).await else {
                break;
            };
            let node = node.map_err(|e| failed(&e))?;
            answer = listen();
            match parse_media_retry_notification(node.get(), m.media_key).map_err(|e| failed(&e))? {
                MediaRetryResult::Success { direct_path } => return Ok(direct_path),
                other => {
                    log::info!(
                        "phone refused to upload the media of {} again: {other:?}",
                        m.id
                    );
                    refusals += 1;
                }
            }
        }
    }
    Err(if refusals > 0 {
        "This media is no longer on your phone. Ask for it to be sent again.".into()
    } else {
        "Your phone did not answer. Open WhatsApp on it and try again.".into()
    })
}

#[cfg(test)]
mod tests {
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
}
