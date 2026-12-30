//! The words in Greek. Each stands beside the English word of the same meaning, and can be
//! typed with or without accents.

use crate::drawing::Rgb;

/// Each English word with its Greek ones, the first of which is shown.
pub(crate) const WORDS: &[(&str, &[&str])] = &[
    // Things.
    ("person", &["άνθρωπος", "άνθρωποι", "άνδρας", "γυναίκα"]),
    ("sitting person", &["καθιστός", "καθιστή"]),
    ("child", &["παιδί", "παιδιά"]),
    ("chair", &["καρέκλα", "καρέκλες"]),
    (
        "stacking chair",
        &["στοιβαζόμενη καρέκλα", "στοιβαζόμενες καρέκλες"],
    ),
    ("steps", &["σκαλοπάτια", "σκάλα", "σκάλες"]),
    ("lounge chair", &["πολυθρόνα", "πολυθρόνες"]),
    ("stool", &["σκαμπό", "σκαμνί", "σκαμνιά"]),
    ("table", &["τραπέζι", "τραπέζια", "γραφείο"]),
    ("sofa", &["καναπές", "καναπέδες"]),
    (
        "inox chair",
        &["ανοξείδωτη πολυθρόνα", "ανοξείδωτες πολυθρόνες"],
    ),
    ("coffee table", &["τραπεζάκι", "τραπεζάκια"]),
    ("bed", &["κρεβάτι", "κρεβάτια"]),
    (
        "shelf",
        &["ράφι", "ράφια", "βιβλιοθήκη", "ντουλάπα", "ντουλάπι"],
    ),
    ("monitor", &["οθόνη", "οθόνες", "τηλεόραση", "τηλεοράσεις"]),
    (
        "wall monitor",
        &["οθόνη τοίχου", "οθόνες τοίχου", "βιντεοτοίχος"],
    ),
    ("easel", &["καβαλέτο", "καβαλέτα"]),
    ("stand", &["βάση", "αναλόγιο", "τρίποδο"]),
    (
        "strelitzia",
        &["στρελίτσια", "γλάστρα", "γλάστρες", "φυτό", "φυτά"],
    ),
    ("monstera", &["μονστέρα", "μονστέρες"]),
    ("stage riser", &["εξέδρα", "εξέδρες", "βάθρο", "βάθρα"]),
    ("door", &["πόρτα", "πόρτες"]),
    ("wall", &["τοίχος", "τοίχοι"]),
    ("movable board", &["πίνακας", "πίνακες"]),
    ("car", &["αυτοκίνητο", "αυτοκίνητα", "αμάξι", "αμάξια"]),
    ("bicycle", &["ποδήλατο", "ποδήλατα"]),
    ("tree", &["δέντρο", "δέντρα", "δένδρο"]),
    ("cat", &["γάτα", "γάτες", "γατάκι"]),
    ("dog", &["σκύλος", "σκύλοι", "σκυλί", "σκυλιά"]),
    ("ball", &["μπάλα", "μπάλες"]),
    ("seesaw", &["τραμπάλα", "τραμπάλες"]),
    ("balloon", &["μπαλόνι", "μπαλόνια"]),
    ("fan", &["ανεμιστήρας", "ανεμιστήρες"]),
    ("rocket", &["πύραυλος", "πύραυλοι"]),
    // Events.
    ("earthquake", &["σεισμός"]),
    ("rain", &["βροχή", "βρέχει"]),
    ("thunderstorm", &["καταιγίδα", "αστραπή", "κεραυνός"]),
    ("snow", &["χιόνι", "χιονίζει"]),
    ("wind", &["άνεμος", "αέρας"]),
    ("fog", &["ομίχλη"]),
    ("night", &["νύχτα", "σκοτάδι"]),
    ("fireworks", &["πυροτεχνήματα"]),
    ("flood", &["πλημμύρα", "νερό"]),
    ("zero gravity", &["έλλειψη βαρύτητας", "διάστημα"]),
    ("confetti", &["κομφετί", "γιορτή"]),
    ("bubbles", &["φούσκες", "σαπουνόφουσκες"]),
    ("stars", &["αστέρια"]),
    ("fire", &["φωτιά", "πυρκαγιά"]),
    ("tsunami", &["τσουνάμι"]),
    ("tornado", &["ανεμοστρόβιλος", "τυφώνας"]),
    // Commands.
    ("grid", &["πλέγμα"]),
    ("snap", &["έλξη"]),
    ("sizes", &["μεγέθη", "διαστάσεις"]),
    ("areas", &["εμβαδά", "εμβαδόν"]),
    ("sectors", &["τομείς"]),
    ("paper", &["χαρτί", "κάρτα"]),
    ("l-shape", &["γωνία", "χάρακας"]),
    ("forces", &["δυνάμεις"]),
    ("onionskin", &["διαφάνεια"]),
    ("topology", &["τοπολογία"]),
    ("hidden lines", &["κρυφές γραμμές"]),
    ("map", &["χάρτης"]),
    ("clear", &["καθαρισμός", "σβήσιμο όλων"]),
    ("undo", &["αναίρεση"]),
    ("redo", &["επανάληψη"]),
    ("new version", &["νέα εκδοχή"]),
    ("next version", &["επόμενη εκδοχή", "επόμενη"]),
    ("previous version", &["προηγούμενη εκδοχή", "προηγούμενη"]),
    ("duplicate", &["αντιγραφή", "αντίγραφο"]),
    ("group", &["ομαδοποίηση", "ομάδα"]),
    ("ungroup", &["διάλυση ομάδας"]),
    ("lock", &["κλείδωμα"]),
    ("unlock", &["ξεκλείδωμα"]),
    ("full screen", &["πλήρης οθόνη"]),
    ("all displays", &["όλες οι οθόνες"]),
    ("play", &["παιχνίδι", "παίξε"]),
    ("save", &["αποθήκευση"]),
    ("open", &["άνοιγμα"]),
    ("new", &["νέο"]),
    ("export", &["εξαγωγή"]),
    ("tray", &["αντικείμενα"]),
    ("measure", &["μέτρηση"]),
    ("annotate", &["σημείωση"]),
    ("notes", &["σημειώσεις"]),
    ("calibrate", &["βαθμονόμηση"]),
    ("remote", &["χειριστήριο"]),
    ("background", &["φόντο"]),
    ("plan", &["κάτοψη"]),
    ("perspective", &["προοπτική"]),
    ("line", &["γραμμή"]),
    ("cell", &["κόμικ"]),
    ("clay", &["πηλός"]),
    ("units", &["μονάδες"]),
    ("hand drawn", &["με το χέρι"]),
    ("select all", &["επιλογή όλων"]),
    ("settings", &["ρυθμίσεις"]),
    ("help", &["βοήθεια", "λέξεις"]),
    ("stop", &["στοπ", "σταμάτα"]),
];

/// How the words for colors begin: they end in many ways.
const COLORS: &[(&str, Rgb)] = &[
    ("ασπρ", Rgb::WHITE),
    ("λευκ", Rgb::WHITE),
    ("κοκκιν", Rgb([0xfa, 0x4d, 0x56])),
    ("πορτοκαλ", Rgb([0xff, 0x83, 0x2b])),
    ("κιτριν", Rgb([0xf1, 0xc2, 0x1b])),
    ("πρασιν", Rgb([0x42, 0xbe, 0x65])),
    ("γαλαζι", Rgb([0x33, 0xb1, 0xff])),
    ("μπλε", Rgb([0x45, 0x89, 0xff])),
    ("μωβ", Rgb([0xa5, 0x6e, 0xff])),
    ("μοβ", Rgb([0xa5, 0x6e, 0xff])),
    ("ροζ", Rgb([0xff, 0x7e, 0xb6])),
    ("γκρι", Rgb([0xa8, 0xa8, 0xa8])),
];
/// What each is called where they're listed.
pub(crate) const NAMES: &[(&str, Rgb)] = &[
    ("άσπρο", Rgb::WHITE),
    ("κόκκινο", Rgb([0xfa, 0x4d, 0x56])),
    ("πορτοκαλί", Rgb([0xff, 0x83, 0x2b])),
    ("κίτρινο", Rgb([0xf1, 0xc2, 0x1b])),
    ("πράσινο", Rgb([0x42, 0xbe, 0x65])),
    ("γαλάζιο", Rgb([0x33, 0xb1, 0xff])),
    ("μπλε", Rgb([0x45, 0x89, 0xff])),
    ("μωβ", Rgb([0xa5, 0x6e, 0xff])),
    ("ροζ", Rgb([0xff, 0x7e, 0xb6])),
    ("γκρι", Rgb([0xa8, 0xa8, 0xa8])),
];
const HEAVY: &[&str] = &["δυνατ", "ισχυρ"];
const LIGHT: &[&str] = &["ελαφρ", "απαλ", "σιγαν"];
const ON: &[&str] = &["συνεχεια", "διαρκως"];
/// The longest end a word can have after how it begins.
const END: usize = 3;

/// A text as it's compared: small letters without accents, and one kind of sigma.
pub(crate) fn plain(text: &str) -> String {
    let plain = |c: char| match c {
        'ά' => 'α',
        'έ' => 'ε',
        'ή' => 'η',
        'ί' | 'ϊ' | 'ΐ' => 'ι',
        'ό' => 'ο',
        'ύ' | 'ϋ' | 'ΰ' => 'υ',
        'ώ' => 'ω',
        'ς' => 'σ',
        c => c,
    };
    text.to_lowercase().chars().map(plain).collect()
}

pub(crate) fn is_greek(text: &str) -> bool {
    text.chars().any(|c| ('\u{370}'..='\u{3ff}').contains(&c))
}

/// Whether a word is `begin` with an ending.
fn is_of(word: &str, begin: &str) -> bool {
    let end = word.strip_prefix(begin);
    end.is_some_and(|end| end.chars().count() <= END)
}

/// What a word says of how something is; `word` is [`plain`].
pub(crate) fn color(word: &str) -> Option<Rgb> {
    let found = COLORS.iter().find(|(begin, _)| is_of(word, begin));
    found.map(|(_, color)| *color)
}

pub(crate) fn is_heavy(word: &str) -> bool {
    HEAVY.iter().any(|begin| is_of(word, begin))
}

pub(crate) fn is_light(word: &str) -> bool {
    LIGHT.iter().any(|begin| is_of(word, begin))
}

pub(crate) fn is_on(word: &str) -> bool {
    ON.contains(&word)
}

/// A size written with Greek letters as it's read: `80χ210εκ`.
pub(crate) fn size(text: &str) -> String {
    text.replace("χιλ", "mm")
        .replace("εκ", "cm")
        .replace('χ', "x")
        .replace('μ', "m")
}
