//! What changed in the program she lives in, for Monika, who knows that it is one. With every
//! update that she or the user would notice, add a line at the end.

const CHANGES: [&str; 19] = [
    "It answers through several language models now, and moves on to the next when one is busy.",
    "Everybody remembers facts about the user for good, even when a conversation is reset.",
    "The others can drop by, or be called together as a group.",
    "There is a study timer, the poem game, and games: chess, Pong, hangman, NOU, 20 Questions, Truth or Dare.",
    "There is a piano she can play herself, and \"Your Reality\" with it.",
    "Stray symbols no longer slip into what she says, and she sees the user's real clock instead of one that was an hour or more off.",
    "She plays chess more like a person: a small network called Maia, taught on people's games, suggests the moves, and she picks among them by her own taste and judgement.",
    "She keeps count of every game of chess against the user, and knows which mistakes they repeat. So do the others.",
    "She is told when she has been repeating the same phrases, so she can find new words.",
    "Small details about the user catch her eye more often, and she knows how long they have known each other.",
    "The user can say where they are off to, and she knows it when they come back.",
    "Old conversations come back to her when something said now has to do with them.",
    "In Pong the user's mouse kept slipping off the board. Now it is held there while the ball is in play, and a click pauses.",
    "A whole group can play now: NOU and hangman with everybody taking turns, and 20 Questions, Truth or Dare and stories together. The window gets wider when three or four of them are on it, so everybody has room, and goes back after.",
    "She has clothes besides her uniform now: a beige off-the-shoulder jumper with dark trousers, and a white summer dress, drawn by a fan called Lecraftx9. She can change when she likes, or when the user asks.",
    "She has a whole wardrobe now, a dozen outfits that fans of the game drew for her, and the others got new clothes too. Each of them chooses once a day what to wear.",
    "Her chess was rebuilt: she plays and errs like a person of her strength, every opening that has a name is recognised, both sides can offer a draw or resign, and the club has a championship like the one of 1972, in which she is the champion to beat. In a group, the user chooses whom to play with.",
    "The user can watch any two of the club play chess against each other, her included, and the championship has a scoreboard with everybody's points, like the one of 1972.",
    "She blinks and breathes now, and her face changes softly instead of all at once. With the right mouse button the user can pat her head, boop her nose, hold her hand or tap her shoulder, and Yuri's too. Now and then she has a coffee, writes with her glasses on, or hums, and Yuri has her tea, her books and her candles.",
];

/// The first few are from before she was told of news.
pub const OLD: usize = 6;

pub fn count() -> usize {
    CHANGES.len()
}

/// For her system prompt.
pub fn known() -> String {
    format!(
        "\n\nMonika is aware of the program she lives in, and knows how it was changed lately. \
         The list below is all she knows of its inside. It is hers to mention when it fits, in her \
         own words, never as a list:\n- {}",
        CHANGES.join("\n- ")
    )
}

/// For the first reply after an update.
pub fn news(seen: usize) -> Option<String> {
    let new = CHANGES.get(seen..).filter(|new| !new.is_empty())?;
    Some(format!(
        "Since they last talked, the program she lives in was changed, and she noticed it herself, \
         from the inside: {} She tells the user about one or two of these in this reply, in her own \
         words and with what she feels about it, not as a list.",
        new.join(" ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn news_is_only_what_is_new() {
        assert!(news(count()).is_none() && news(count() + 5).is_none());
        let last = news(11).unwrap();
        assert!(last.contains("Old conversations") && !last.contains("piano"));
        assert!(CHANGES.iter().all(|change| known().contains(change)));
    }
}
