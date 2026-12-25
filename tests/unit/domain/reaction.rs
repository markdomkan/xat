use super::*;
use crate::testing::reaction;

#[test]
fn reactions_are_grouped_by_emoji() {
    let reactions = [
        reaction(Some("pol"), "❤️", 4),
        reaction(Some("ana"), "😂", 1),
        reaction(None, "❤", 3),
        reaction(Some("eva"), "", 2),
    ];
    let groups = group_reactions(&reactions);
    assert_eq!(groups.len(), 2);
    assert_eq!(
        (groups[0].emoji, &groups[0].people),
        ("❤️", &vec![None, Some("pol")])
    );
    assert_eq!(
        (groups[1].emoji, &groups[1].people),
        ("😂", &vec![Some("ana")])
    );
}

fn found(query: &str) -> Vec<&'static str> {
    emoji_sections(query)
        .iter()
        .flat_map(|s| s.emojis.iter().map(|e| e.as_str()))
        .collect()
}

#[test]
fn the_whole_list_has_the_quick_reactions_and_no_skin_tones() {
    let all = found("");
    for quick in QUICK_REACTIONS {
        assert!(all.contains(&quick), "{quick}");
    }
    assert!(!all.contains(&"👍🏽"));
}

#[test]
fn emojis_are_found_by_name_or_shortcode() {
    assert!(found(" Thumbs ").contains(&"👍🏽"));
    assert!(found("+1").contains(&"👍"));
    assert!(found("no such emoji").is_empty());
}
