//! Media retry: WhatsApp deletes media from its CDN about 30 days after it was sent. Like
//! WhatsApp Web, send a `server-error` receipt so the phone uploads its copy again and answers
//! with a `mediaretry` notification holding the new direct path.
//!
//! whatsapp-rust 0.7 has `client.media_reupload()` for this, but it addresses the receipt to our
//! own device (`number:12@…`), so the server hands it back to us and the phone never sees it.
//! It has to go to the account, without the device part. The receipt is built here instead.

use crate::application::ports::{ExpiredMedia, MessageRef};
use crate::texts::{TextKey, localized, localized_with};
use std::sync::Arc;
use std::time::Duration;
use tokio::time::{Instant, timeout_at};
use whatsapp_rust::futures::channel::oneshot::Receiver;
use whatsapp_rust::prelude::*;
use whatsapp_rust::wacore::media_retry::{
    build_media_retry_receipt, encrypt_media_retry_receipt, parse_media_retry_notification,
};
use whatsapp_rust::wacore_binary::Node;
use whatsapp_rust::{MediaRetryResult, NodeFilter, OwnedNodeRef};

/// Wait before trying the next form of the request; an answer to an earlier one still counts.
const NEXT_FORM: Duration = Duration::from_secs(10);
/// Wait after the last request: the phone may have to wake up and upload the file.
const LAST_FORM: Duration = Duration::from_secs(20);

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
pub async fn request(
    client: &Client,
    expired: &ExpiredMedia<'_>,
    media_key: &[u8],
) -> Result<String, String> {
    match ask(client, expired, media_key).await {
        Ok(Answer::Uploaded { direct_path }) => Ok(direct_path),
        Ok(Answer::Refused) => Err(localized(TextKey::MediaGone)),
        Ok(Answer::Silence) => Err(localized(TextKey::PhoneDidNotAnswer)),
        Err(e) => Err(localized_with(TextKey::DownloadFailed, e.to_string())),
    }
}

enum Answer {
    Uploaded { direct_path: String },
    Refused,
    Silence,
}

async fn ask(
    client: &Client,
    expired: &ExpiredMedia<'_>,
    media_key: &[u8],
) -> anyhow::Result<Answer> {
    let message = expired.message;
    let chat: Jid = message.chat.parse()?;
    let chat_lid = expired.chat_alias.and_then(|j| j.parse::<Jid>().ok());
    let targets = targets(client.lid(), client.pn(), &chat, chat_lid.as_ref());
    if targets.is_empty() {
        anyhow::bail!(localized(TextKey::NotLoggedIn));
    }
    // Listen before sending, so a fast answer isn't missed.
    let mut answers = Answers::listen(client, &message.id, media_key);
    for (i, target) in targets.iter().enumerate() {
        client
            .send_node(receipt(target, message, media_key)?)
            .await?;
        let sent = i + 1;
        let is_last = sent == targets.len();
        let wait = if is_last { LAST_FORM } else { NEXT_FORM };
        if let Some(direct_path) = answers.wait(sent, Instant::now() + wait).await? {
            return Ok(Answer::Uploaded { direct_path });
        }
    }
    Ok(if answers.refusals > 0 {
        Answer::Refused
    } else {
        Answer::Silence
    })
}

fn receipt(target: &Target, message: &MessageRef, media_key: &[u8]) -> anyhow::Result<Node> {
    let sender = message.sender.as_ref().and_then(|s| s.parse().ok());
    let (ciphertext, iv) = encrypt_media_retry_receipt(media_key, &message.id)?;
    Ok(build_media_retry_receipt(
        &target.to,
        &message.id,
        &target.chat,
        message.from_me,
        sender.as_ref(),
        &ciphertext,
        &iv,
    ))
}

type NextAnswer = Receiver<Arc<OwnedNodeRef>>;

/// What the phone says about one message.
struct Answers<'a> {
    client: &'a Client,
    id: &'a str,
    media_key: &'a [u8],
    next: NextAnswer,
    refusals: usize,
}

impl<'a> Answers<'a> {
    fn listen(client: &'a Client, id: &'a str, media_key: &'a [u8]) -> Self {
        Self {
            client,
            id,
            media_key,
            next: Self::next(client, id),
            refusals: 0,
        }
    }

    fn next(client: &Client, id: &str) -> NextAnswer {
        let answer = NodeFilter::tag("notification").attr("type", "mediaretry");
        client.wait_for_node(answer.attr("id", id))
    }

    /// The new direct path, or `None` when the deadline comes or the phone has refused all the
    /// requests `sent` so far.
    async fn wait(&mut self, sent: usize, deadline: Instant) -> anyhow::Result<Option<String>> {
        while self.refusals < sent {
            let Ok(answer) = timeout_at(deadline, &mut self.next).await else {
                break;
            };
            let answer = answer?;
            self.next = Self::next(self.client, self.id);
            match parse_media_retry_notification(answer.get(), self.media_key)? {
                MediaRetryResult::Success { direct_path } => return Ok(Some(direct_path)),
                other => {
                    log::info!("the phone refused to upload {} again: {other:?}", self.id);
                    self.refusals += 1;
                }
            }
        }
        Ok(None)
    }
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
