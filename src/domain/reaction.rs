//! Emoji reactions: who reacted to a message, and the emojis to choose from.

use crate::texts::{TextKey, localized};

/// Within reach without opening the whole list.
pub const QUICK_REACTIONS: [&str; 6] = ["👍", "❤️", "😂", "😮", "😢", "🙏"];

/// Newer emojis show as an empty box on systems that are not up to date.
const NEWEST_EMOJI: u32 = 14;

/// The reaction of one person to a message. Each person has at most one.
#[derive(Debug, Clone, PartialEq)]
pub struct Reaction {
    /// `None` for our own.
    pub sender_id: Option<String>,
    /// Empty if the reaction was removed: it stays, so an older copy can't bring it back.
    pub emoji: String,
    /// Unix milliseconds.
    pub ts: i64,
}

/// The people who reacted with the same emoji, from the first to the last.
#[derive(Debug, PartialEq)]
pub struct ReactionGroup<'a> {
    pub emoji: &'a str,
    /// `None` is us.
    pub people: Vec<Option<&'a str>>,
}

/// The most used emojis first, and the earliest ones among those.
pub fn group_reactions(reactions: &[Reaction]) -> Vec<ReactionGroup<'_>> {
    let mut shown: Vec<_> = reactions.iter().filter(|r| !r.emoji.is_empty()).collect();
    shown.sort_by_key(|r| r.ts);
    let mut groups: Vec<ReactionGroup> = Vec::new();
    for r in shown {
        let person = r.sender_id.as_deref();
        match groups.iter_mut().find(|g| same_emoji(g.emoji, &r.emoji)) {
            Some(group) => group.people.push(person),
            None => groups.push(ReactionGroup {
                // Always the colour version, so the apps can compare it with the ones they offer.
                emoji: emojis::get(&r.emoji).map_or(r.emoji.as_str(), |e| e.as_str()),
                people: vec![person],
            }),
        }
    }
    groups.sort_by_key(|g| std::cmp::Reverse(g.people.len()));
    groups
}

/// Some apps leave out the mark that asks for the colour version ("❤" and "❤️").
pub fn same_emoji(a: &str, b: &str) -> bool {
    let plain = |s: &str| s.replace('\u{FE0F}', "");
    plain(a) == plain(b)
}

/// A section of the list of emojis.
pub struct EmojiSection {
    pub name: String,
    pub emojis: Vec<&'static emojis::Emoji>,
}

/// Every emoji whose name or shortcode contains `query`. Skin tones only appear in a search, so
/// the whole list stays short.
pub fn emoji_sections(query: &str) -> Vec<EmojiSection> {
    let query = query.trim().to_lowercase();
    let found = |e: &emojis::Emoji| {
        e.name().to_lowercase().contains(&query) || e.shortcodes().any(|s| s.contains(&query))
    };
    emojis::Group::iter()
        .map(|group| {
            let mut emojis = Vec::new();
            for emoji in group.emojis().filter(|e| found(e)) {
                match emoji.skin_tones() {
                    Some(tones) if !query.is_empty() => emojis.extend(tones),
                    _ => emojis.push(emoji),
                }
            }
            emojis.retain(|e| e.emoji_version().major() <= NEWEST_EMOJI);
            EmojiSection {
                name: section_name(group),
                emojis,
            }
        })
        .filter(|section| !section.emojis.is_empty())
        .collect()
}

fn section_name(group: emojis::Group) -> String {
    use emojis::Group::{
        Activities, AnimalsAndNature, Flags, FoodAndDrink, Objects, PeopleAndBody,
        SmileysAndEmotion, Symbols, TravelAndPlaces,
    };
    localized(match group {
        SmileysAndEmotion => TextKey::EmojiSmileys,
        PeopleAndBody => TextKey::EmojiPeople,
        AnimalsAndNature => TextKey::EmojiAnimals,
        FoodAndDrink => TextKey::EmojiFood,
        TravelAndPlaces => TextKey::EmojiTravel,
        Activities => TextKey::EmojiActivities,
        Objects => TextKey::EmojiObjects,
        Symbols => TextKey::EmojiSymbols,
        Flags => TextKey::EmojiFlags,
    })
}

#[cfg(test)]
#[path = "../../tests/unit/domain/reaction.rs"]
mod tests;
