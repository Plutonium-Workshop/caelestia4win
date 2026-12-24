//! Emoji catalogue used by the launcher's `>emoji` mode. Kept local so the
//! picker works offline and needs no webview.

#[derive(Clone, Copy, Debug)]
pub struct Emoji {
    pub glyph: &'static str,
    pub name: &'static str,
    pub keywords: &'static str,
}

macro_rules! e {
    ($g:expr, $n:expr, $k:expr) => {
        Emoji { glyph: $g, name: $n, keywords: $k }
    };
}

pub const EMOJIS: &[Emoji] = &[
    e!("😀", "grinning face", "smile happy joy"),
    e!("😃", "grinning face big eyes", "smile happy"),
    e!("😄", "grinning squinting", "laugh happy"),
    e!("😁", "beaming face", "grin happy"),
    e!("😂", "face with tears of joy", "laugh lol funny"),
    e!("🤣", "rolling on the floor laughing", "lol rofl"),
    e!("😊", "smiling face", "blush happy"),
    e!("😇", "smiling face with halo", "angel"),
    e!("🙂", "slightly smiling", "smile"),
    e!("🙃", "upside down face", "silly"),
    e!("😉", "winking face", "wink"),
    e!("😍", "heart eyes", "love crush"),
    e!("🥰", "smiling face with hearts", "love"),
    e!("😘", "kissing heart", "kiss love"),
    e!("😎", "smiling face sunglasses", "cool"),
    e!("🤓", "nerd face", "geek glasses"),
    e!("🧐", "monocle face", "inspect"),
    e!("🤔", "thinking face", "hmm think"),
    e!("🤨", "raised eyebrow", "sus"),
    e!("😐", "neutral face", "meh"),
    e!("😑", "expressionless", "flat"),
    e!("🙄", "face with rolling eyes", "whatever"),
    e!("😏", "smirking face", "smug"),
    e!("😴", "sleeping face", "zzz tired"),
    e!("😪", "sleepy face", "tired"),
    e!("🥱", "yawning face", "bored tired"),
    e!("😢", "crying face", "sad tear"),
    e!("😭", "loudly crying", "sad sob"),
    e!("😤", "face with steam from nose", "triumph"),
    e!("😡", "enraged face", "angry mad"),
    e!("🤯", "exploding head", "mind blown"),
    e!("😱", "face screaming in fear", "shock"),
    e!("🥳", "partying face", "party celebrate"),
    e!("😷", "face with medical mask", "sick"),
    e!("🤒", "face with thermometer", "sick fever"),
    e!("🤢", "nauseated face", "sick"),
    e!("🥶", "cold face", "freezing"),
    e!("🥵", "hot face", "heat"),
    e!("🤠", "cowboy hat face", "yeehaw"),
    e!("🤑", "money mouth face", "rich"),
    e!("🤗", "hugging face", "hug"),
    e!("🤫", "shushing face", "quiet"),
    e!("🫡", "saluting face", "yes sir"),
    e!("👋", "waving hand", "hello hi bye"),
    e!("🤚", "raised back of hand", "stop"),
    e!("✋", "raised hand", "stop high five"),
    e!("👌", "ok hand", "okay perfect"),
    e!("🤌", "pinched fingers", "chef"),
    e!("✌️", "victory hand", "peace"),
    e!("🤞", "crossed fingers", "luck"),
    e!("🤟", "love you gesture", "rock"),
    e!("👍", "thumbs up", "yes good like"),
    e!("👎", "thumbs down", "no bad dislike"),
    e!("👏", "clapping hands", "applause bravo"),
    e!("🙌", "raising hands", "hooray"),
    e!("🙏", "folded hands", "please thanks"),
    e!("💪", "flexed biceps", "strong"),
    e!("🫶", "heart hands", "love"),
    e!("❤️", "red heart", "love"),
    e!("🧡", "orange heart", "love"),
    e!("💛", "yellow heart", "love"),
    e!("💚", "green heart", "love"),
    e!("💙", "blue heart", "love"),
    e!("💜", "purple heart", "love"),
    e!("🖤", "black heart", "love"),
    e!("🤍", "white heart", "love"),
    e!("💔", "broken heart", "sad"),
    e!("💯", "hundred points", "perfect score"),
    e!("💥", "collision", "boom"),
    e!("✨", "sparkles", "shine magic"),
    e!("⭐", "star", "favorite"),
    e!("🌟", "glowing star", "shine"),
    e!("🔥", "fire", "hot lit"),
    e!("🎉", "party popper", "celebrate tada"),
    e!("🎊", "confetti ball", "party"),
    e!("🚀", "rocket", "launch ship"),
    e!("🌙", "crescent moon", "night"),
    e!("☀️", "sun", "sunny day"),
    e!("⛅", "sun behind cloud", "weather"),
    e!("☁️", "cloud", "weather"),
    e!("🌧️", "cloud with rain", "weather rain"),
    e!("⛈️", "cloud with lightning", "storm"),
    e!("❄️", "snowflake", "snow cold"),
    e!("🌈", "rainbow", "pride"),
    e!("🌊", "water wave", "ocean sea"),
    e!("🌱", "seedling", "plant growth"),
    e!("🌿", "herb", "plant"),
    e!("🌸", "cherry blossom", "flower spring"),
    e!("🌺", "hibiscus", "flower"),
    e!("🍀", "four leaf clover", "luck"),
    e!("🍎", "red apple", "fruit"),
    e!("🍕", "pizza", "food"),
    e!("🍔", "hamburger", "food"),
    e!("🍣", "sushi", "food"),
    e!("🍜", "steaming bowl", "ramen food"),
    e!("🍩", "doughnut", "food sweet"),
    e!("☕", "hot beverage", "coffee tea cafe"),
    e!("🍵", "teacup", "tea"),
    e!("🧋", "bubble tea", "boba drink"),
    e!("🍺", "beer mug", "drink"),
    e!("⌚", "watch", "time"),
    e!("⏰", "alarm clock", "time wake"),
    e!("⏳", "hourglass", "time wait"),
    e!("💻", "laptop", "computer code"),
    e!("🖥️", "desktop computer", "pc monitor"),
    e!("⌨️", "keyboard", "type"),
    e!("🖱️", "computer mouse", "click"),
    e!("💾", "floppy disk", "save"),
    e!("📀", "optical disk", "dvd"),
    e!("📱", "mobile phone", "phone"),
    e!("🔋", "battery", "power"),
    e!("💡", "light bulb", "idea"),
    e!("🔧", "wrench", "fix tool"),
    e!("🔨", "hammer", "build tool"),
    e!("⚙️", "gear", "settings"),
    e!("🧩", "puzzle piece", "plugin"),
    e!("🎨", "artist palette", "color design"),
    e!("🎵", "musical note", "music"),
    e!("🎧", "headphone", "music listen"),
    e!("🎮", "video game", "game controller"),
    e!("📷", "camera", "photo"),
    e!("📁", "file folder", "files"),
    e!("📄", "page facing up", "document"),
    e!("📝", "memo", "note write"),
    e!("📚", "books", "read study"),
    e!("🔍", "magnifying glass", "search"),
    e!("🔒", "locked", "secure lock"),
    e!("🔑", "key", "unlock password"),
    e!("🛠️", "hammer and wrench", "tools"),
    e!("🛡️", "shield", "security"),
    e!("🏠", "house", "home"),
    e!("🏆", "trophy", "win"),
    e!("🎯", "bullseye", "target focus"),
    e!("✅", "check mark", "done ok yes"),
    e!("❌", "cross mark", "no error"),
    e!("⚠️", "warning", "caution alert"),
    e!("❓", "question mark", "help"),
    e!("❗", "exclamation mark", "important"),
    e!("➕", "plus", "add"),
    e!("➖", "minus", "subtract"),
    e!("➡️", "right arrow", "next"),
    e!("⬅️", "left arrow", "back"),
    e!("⬆️", "up arrow", "top"),
    e!("⬇️", "down arrow", "bottom"),
    e!("🔄", "repeat", "refresh reload"),
    e!("🔔", "bell", "notification"),
    e!("🔕", "bell with slash", "mute dnd"),
    e!("🔊", "speaker high volume", "sound"),
    e!("🔈", "speaker low volume", "sound"),
    e!("🔇", "muted speaker", "mute"),
    e!("📶", "signal bars", "wifi network"),
    e!("🔌", "electric plug", "power ac"),
    e!("💤", "zzz", "sleep"),
    e!("👀", "eyes", "look watch"),
    e!("🧠", "brain", "think smart"),
    e!("🤖", "robot", "bot ai"),
    e!("👾", "alien monster", "game space"),
    e!("🚗", "car", "drive"),
    e!("✈️", "airplane", "travel flight"),
    e!("🗓️", "spiral calendar", "date schedule"),
    e!("📌", "pushpin", "pin"),
];

/// Searches by name, keyword and glyph. Empty query returns the whole list.
pub fn search(query: &str) -> Vec<&'static Emoji> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return EMOJIS.iter().collect();
    }
    let mut scored: Vec<(i32, &'static Emoji)> = EMOJIS
        .iter()
        .filter_map(|e| {
            let hay = format!("{} {}", e.name, e.keywords);
            if e.glyph == query.trim() {
                return Some((1000, e));
            }
            if let Some(s) = crate::fuzzy::score(&q, &hay) {
                Some((s, e))
            } else {
                None
            }
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0));
    scored.into_iter().map(|(_, e)| e).take(48).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn emoji_search_finds_common_items() {
        let r = search("coffee");
        assert!(r.iter().any(|e| e.glyph == "☕"));
        let r = search("smile");
        assert!(!r.is_empty());
    }
}
