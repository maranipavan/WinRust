//! The keyboard-accessible replacement-shell Win+. menu.
use super::*;

// Emoji and search names from RexxColder’s rs-clip contribution (PR #164).
const EMOJI: &[(&str, &str, usize)] = &[
    // faces
    ("😀", "grinning face", 0),
    ("😃", "grinning face big eyes", 0),
    ("😄", "grinning face smiling eyes", 0),
    ("😁", "beaming face", 0),
    ("😆", "laughing", 0),
    ("😅", "grinning face sweat", 0),
    ("🤣", "rolling on the floor laughing", 0),
    ("😂", "face with tears of joy", 0),
    ("🙂", "slightly smiling", 0),
    ("🙃", "upside down", 0),
    ("😉", "winking", 0),
    ("😊", "smiling eyes", 0),
    ("😇", "smiling halo", 0),
    ("🥰", "smiling hearts", 0),
    ("😍", "heart eyes", 0),
    ("🤩", "star struck", 0),
    ("😘", "kissing heart", 0),
    ("😗", "kissing", 0),
    ("😋", "savoring food", 0),
    ("😛", "tongue", 0),
    ("😜", "winking tongue", 0),
    ("🤪", "zany", 0),
    ("🤑", "money mouth", 0),
    ("🤗", "hugging", 0),
    ("🤭", "hand over mouth", 0),
    ("🤔", "thinking", 0),
    ("🤐", "zipper mouth", 0),
    ("😐", "neutral", 0),
    ("😑", "expressionless", 0),
    ("😶", "no mouth", 0),
    ("😏", "smirking", 0),
    ("🙄", "eye roll", 0),
    ("😬", "grimacing", 0),
    ("😴", "sleeping", 0),
    ("😪", "sleepy", 0),
    ("😷", "medical mask", 0),
    ("🤒", "thermometer", 0),
    ("🤕", "bandaged head", 0),
    ("🤢", "nauseated", 0),
    ("🤮", "vomiting", 0),
    ("🥵", "hot", 0),
    ("🥶", "cold", 0),
    ("😵", "dizzy", 0),
    ("🤯", "exploding head", 0),
    ("🥳", "partying", 0),
    ("😎", "smiling sunglasses", 0),
    ("🤓", "nerd", 0),
    ("🧐", "monocle", 0),
    ("😕", "confused", 0),
    ("😟", "worried", 0),
    ("🙁", "frowning", 0),
    ("😮", "open mouth", 0),
    ("😲", "astonished", 0),
    ("😳", "flushed", 0),
    ("🥺", "pleading", 0),
    ("😢", "crying", 0),
    ("😭", "sobbing", 0),
    ("😱", "screaming fear", 0),
    ("😖", "confounded", 0),
    ("😣", "persevering", 0),
    ("😞", "disappointed", 0),
    ("😩", "weary", 0),
    ("😫", "tired", 0),
    ("🥱", "yawning", 0),
    ("😤", "triumph", 0),
    ("😡", "angry", 0),
    ("😠", "angry face", 0),
    ("🤬", "cursing", 0),
    ("😈", "smiling devil", 0),
    ("👿", "angry devil", 0),
    ("💀", "skull", 0),
    ("💩", "pile of poo", 0),
    ("🤡", "clown", 0),
    ("👻", "ghost", 0),
    ("👽", "alien", 0),
    ("🤖", "robot", 0),
    // gestures
    ("👍", "thumbs up", 1),
    ("👎", "thumbs down", 1),
    ("👌", "ok hand", 1),
    ("🤌", "pinched fingers", 1),
    ("✌️", "victory hand", 1),
    ("🤞", "crossed fingers", 1),
    ("🤟", "love you gesture", 1),
    ("🤘", "horns", 1),
    ("🤙", "call me hand", 1),
    ("👈", "pointing left", 1),
    ("👉", "pointing right", 1),
    ("👆", "pointing up", 1),
    ("👇", "pointing down", 1),
    ("☝️", "index pointing up", 1),
    ("✋", "raised hand", 1),
    ("🤚", "back of hand", 1),
    ("👋", "waving hand", 1),
    ("🤝", "handshake", 1),
    ("🙏", "folded hands", 1),
    ("💪", "flexed biceps", 1),
    ("🖐️", "hand fingers splayed", 1),
    ("🫡", "salute", 1),
    ("👏", "clapping", 1),
    ("🙌", "raising hands", 1),
    ("🙋", "raising hand", 1),
    ("🤷", "shrug", 1),
    ("🤦", "facepalm", 1),
    ("💅", "nail polish", 1),
    ("👀", "eyes", 1),
    ("🧠", "brain", 1),
    ("🫶", "heart hands", 1),
    ("🤲", "palms up", 1),
    ("👊", "fist", 1),
    ("✊", "raised fist", 1),
    ("🤛", "left fist", 1),
    ("🤜", "right fist", 1),
    ("🖖", "vulcan salute", 1),
    // food
    ("🍎", "apple", 2),
    ("🍌", "banana", 2),
    ("🍇", "grapes", 2),
    ("🍓", "strawberry", 2),
    ("🍒", "cherries", 2),
    ("🍑", "peach", 2),
    ("🍍", "pineapple", 2),
    ("🥝", "kiwi", 2),
    ("🍅", "tomato", 2),
    ("🥑", "avocado", 2),
    ("🥕", "carrot", 2),
    ("🌽", "corn", 2),
    ("🥔", "potato", 2),
    ("🍞", "bread", 2),
    ("🥐", "croissant", 2),
    ("🥖", "baguette", 2),
    ("🧀", "cheese", 2),
    ("🍳", "cooking egg", 2),
    ("🥓", "bacon", 2),
    ("🍔", "hamburger", 2),
    ("🍟", "fries", 2),
    ("🍕", "pizza", 2),
    ("🌭", "hot dog", 2),
    ("🌮", "taco", 2),
    ("🌯", "burrito", 2),
    ("🍜", "noodles", 2),
    ("🍣", "sushi", 2),
    ("🍚", "rice", 2),
    ("🍰", "cake", 2),
    ("🍫", "chocolate", 2),
    ("🍪", "cookie", 2),
    ("🍩", "donut", 2),
    ("🧁", "cupcake", 2),
    ("☕", "coffee", 2),
    ("🍵", "tea", 2),
    ("🍺", "beer", 2),
    ("🍷", "wine", 2),
    ("🥤", "soda", 2),
    ("🍿", "popcorn", 2),
    ("🥗", "salad", 2),
    // objects
    ("💻", "laptop", 3),
    ("🖥️", "desktop computer", 3),
    ("⌨️", "keyboard", 3),
    ("🖱️", "mouse", 3),
    ("📱", "phone", 3),
    ("☎️", "telephone", 3),
    ("📷", "camera", 3),
    ("🎥", "video camera", 3),
    ("🎧", "headphones", 3),
    ("🎤", "microphone", 3),
    ("📺", "television", 3),
    ("⏰", "alarm clock", 3),
    ("⌚", "watch", 3),
    ("💡", "light bulb", 3),
    ("🔦", "flashlight", 3),
    ("🔑", "key", 3),
    ("🔒", "lock", 3),
    ("🔓", "unlock", 3),
    ("🔨", "hammer", 3),
    ("🛠️", "tools", 3),
    ("🧰", "toolbox", 3),
    ("📦", "box", 3),
    ("📁", "folder", 3),
    ("📄", "page", 3),
    ("📝", "memo", 3),
    ("✏️", "pencil", 3),
    ("📌", "pushpin", 3),
    ("📎", "paperclip", 3),
    ("✂️", "scissors", 3),
    ("📅", "calendar", 3),
    ("📈", "chart increasing", 3),
    ("💾", "floppy disk", 3),
    ("🗑️", "trash", 3),
    ("🚀", "rocket", 3),
    ("🚗", "car", 3),
    ("✈️", "airplane", 3),
    ("🏠", "house", 3),
    ("⚙️", "gear", 3),
    ("🔔", "bell", 3),
    ("🎁", "gift", 3),
    // symbols
    ("❤️", "red heart", 4),
    ("🧡", "orange heart", 4),
    ("💛", "yellow heart", 4),
    ("💚", "green heart", 4),
    ("💙", "blue heart", 4),
    ("💜", "purple heart", 4),
    ("🖤", "black heart", 4),
    ("🤍", "white heart", 4),
    ("🤎", "brown heart", 4),
    ("💔", "broken heart", 4),
    ("✨", "sparkles", 4),
    ("⭐", "star", 4),
    ("🌟", "glowing star", 4),
    ("🔥", "fire", 4),
    ("💧", "droplet", 4),
    ("☀️", "sun", 4),
    ("🌙", "crescent moon", 4),
    ("☁️", "cloud", 4),
    ("⚡", "bolt", 4),
    ("❄️", "snowflake", 4),
    ("🎵", "music note", 4),
    ("🎶", "music notes", 4),
    ("✅", "check mark button", 4),
    ("❌", "cross mark", 4),
    ("⚠️", "warning", 4),
    ("❓", "question mark", 4),
    ("❗", "exclamation mark", 4),
    ("➕", "plus", 4),
    ("➖", "minus", 4),
    ("✔️", "check mark", 4),
    ("✖️", "multiplication", 4),
    ("♻️", "recycle", 4),
    ("🔴", "red circle", 4),
    ("🟢", "green circle", 4),
    ("🔵", "blue circle", 4),
    ("💯", "hundred points", 4),
    ("🔕", "bell with slash", 4),
    ("🏁", "chequered flag", 4),
    ("🎉", "party popper", 4),
    ("💤", "zzz", 4),
];

fn command(id: i32) -> Option<&'static str> {
    let index = usize::try_from(id).ok()?.checked_sub(1)?;
    EMOJI.get(index).map(|entry| entry.0)
}

pub(super) unsafe fn show(bar: HWND) {
    let target = GetForegroundWindow();
    if target.is_null() || target == bar {
        return;
    }
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    let groups = [
        t!("Лица", "Faces", ja: "顔", pt: "Rostos", zh: "表情"),
        t!("Жесты", "Gestures", ja: "ジェスチャー", pt: "Gestos", zh: "手势"),
        t!("Еда", "Food", ja: "食べ物", pt: "Comida", zh: "食物"),
        t!("Предметы", "Objects", ja: "物", pt: "Objetos", zh: "物品"),
        t!("Символы", "Symbols", ja: "記号", pt: "Símbolos", zh: "符号"),
    ];
    for (group, name) in groups.iter().enumerate() {
        let sub = CreatePopupMenu();
        if sub.is_null() {
            continue;
        }
        if AppendMenuW(menu, MF_POPUP, sub as usize, wide(name).as_ptr()) == 0 {
            DestroyMenu(sub);
            continue;
        }
        for (i, &(glyph, label, category)) in EMOJI.iter().enumerate() {
            if category == group {
                AppendMenuW(sub, MF_STRING, i + 1, wide(&format!("{glyph}  {label}")).as_ptr());
            }
        }
    }
    let mut point = POINT::default();
    GetCursorPos(&mut point);
    force_fg(bar);
    let id = TrackPopupMenu(menu, TPM_RETURNCMD, point.x, point.y, 0, bar, null());
    DestroyMenu(menu);
    // On dismissal by clicking a different app, leave that app focused.
    if GetForegroundWindow() != bar {
        return;
    }
    if IsWindow(target) == 0 {
        return;
    }
    force_fg(target);
    let Some(glyph) = command(id) else { return };
    if GetForegroundWindow() == target {
        let mut events = Vec::new();
        for unit in glyph.encode_utf16() {
            for flags in [KEYEVENTF_UNICODE, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP] {
                let mut input: INPUT = zeroed();
                input.r#type = INPUT_KEYBOARD;
                input.Anonymous.ki.wScan = unit;
                input.Anonymous.ki.dwFlags = flags;
                events.push(input);
            }
        }
        SendInput(events.len() as u32, events.as_ptr(), size_of::<INPUT>() as i32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_ids_preserve_the_whole_unicode_sequence() {
        assert_eq!(command(0), None);
        assert_eq!(command(-1), None);
        assert_eq!(command(EMOJI.len() as i32 + 1), None);
        for (i, &(glyph, _, group)) in EMOJI.iter().enumerate() {
            assert!(group < 5);
            assert_eq!(command((i + 1) as i32), Some(glyph));
        }
    }
}
