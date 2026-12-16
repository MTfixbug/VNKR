//! Vietnamese phonology, Unicode vowel table, tone placement, and strict syllable validation.

/// Vietnamese tone marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tone {
    #[default]
    None,
    Sac,
    Huyen,
    Hoi,
    Nga,
    Nang,
}

impl Tone {
    pub fn from_telex_key(ch: char) -> Option<Self> {
        match ch.to_ascii_lowercase() {
            's' => Some(Self::Sac),
            'f' => Some(Self::Huyen),
            'r' => Some(Self::Hoi),
            'x' => Some(Self::Nga),
            'j' => Some(Self::Nang),
            _ => None,
        }
    }

    #[inline]
    pub fn table_index(self) -> usize {
        match self {
            Self::None => 0,
            Self::Sac => 1,
            Self::Huyen => 2,
            Self::Hoi => 3,
            Self::Nga => 4,
            Self::Nang => 5,
        }
    }
}

/// Vowel diacritic modifiers (mũ / trăng / móc).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VowelMod {
    #[default]
    None,
    /// `^`: a -> â, e -> ê, o -> ô
    Circumflex,
    /// `w`: a -> ă (breve), o -> ơ, u -> ư (horn)
    HornBreve,
}

/// Canonical 12 Vietnamese base vowels (with modifier already applied).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BaseVowel {
    A,
    ABreve,
    ACirc,
    E,
    ECirc,
    I,
    O,
    OCirc,
    OHorn,
    U,
    UHorn,
    Y,
}

impl BaseVowel {
    pub fn from_ascii_and_mod(base_ascii: char, vmod: VowelMod) -> Option<Self> {
        match (base_ascii.to_ascii_lowercase(), vmod) {
            ('a', VowelMod::None) => Some(Self::A),
            ('a', VowelMod::Circumflex) => Some(Self::ACirc),
            ('a', VowelMod::HornBreve) => Some(Self::ABreve),
            ('e', VowelMod::None) => Some(Self::E),
            ('e', VowelMod::Circumflex) => Some(Self::ECirc),
            ('i', VowelMod::None) => Some(Self::I),
            ('o', VowelMod::None) => Some(Self::O),
            ('o', VowelMod::Circumflex) => Some(Self::OCirc),
            ('o', VowelMod::HornBreve) => Some(Self::OHorn),
            ('u', VowelMod::None) => Some(Self::U),
            ('u', VowelMod::HornBreve) => Some(Self::UHorn),
            ('y', VowelMod::None) => Some(Self::Y),
            _ => None,
        }
    }

    pub fn to_ascii_base(self) -> char {
        match self {
            Self::A | Self::ABreve | Self::ACirc => 'a',
            Self::E | Self::ECirc => 'e',
            Self::I => 'i',
            Self::O | Self::OCirc | Self::OHorn => 'o',
            Self::U | Self::UHorn => 'u',
            Self::Y => 'y',
        }
    }

    pub fn modifier(self) -> VowelMod {
        match self {
            Self::ACirc | Self::ECirc | Self::OCirc => VowelMod::Circumflex,
            Self::ABreve | Self::OHorn | Self::UHorn => VowelMod::HornBreve,
            _ => VowelMod::None,
        }
    }

    #[inline]
    pub fn table_row(self) -> usize {
        match self {
            Self::A => 0,
            Self::ABreve => 1,
            Self::ACirc => 2,
            Self::E => 3,
            Self::ECirc => 4,
            Self::I => 5,
            Self::O => 6,
            Self::OCirc => 7,
            Self::OHorn => 8,
            Self::U => 9,
            Self::UHorn => 10,
            Self::Y => 11,
        }
    }

    pub fn from_row(row: usize) -> Option<Self> {
        match row {
            0 => Some(Self::A),
            1 => Some(Self::ABreve),
            2 => Some(Self::ACirc),
            3 => Some(Self::E),
            4 => Some(Self::ECirc),
            5 => Some(Self::I),
            6 => Some(Self::O),
            7 => Some(Self::OCirc),
            8 => Some(Self::OHorn),
            9 => Some(Self::U),
            10 => Some(Self::UHorn),
            11 => Some(Self::Y),
            _ => None,
        }
    }
}

/// 12 Vietnamese base vowels × 6 tones (None, Sac, Huyen, Hoi, Nga, Nang).
const VOWEL_TABLE: [[char; 6]; 12] = [
    ['a', 'á', 'à', 'ả', 'ã', 'ạ'],
    ['ă', 'ắ', 'ằ', 'ẳ', 'ẵ', 'ặ'],
    ['â', 'ấ', 'ầ', 'ẩ', 'ẫ', 'ậ'],
    ['e', 'é', 'è', 'ẻ', 'ẽ', 'ẹ'],
    ['ê', 'ế', 'ề', 'ể', 'ễ', 'ệ'],
    ['i', 'í', 'ì', 'ỉ', 'ĩ', 'ị'],
    ['o', 'ó', 'ò', 'ỏ', 'õ', 'ọ'],
    ['ô', 'ố', 'ồ', 'ổ', 'ỗ', 'ộ'],
    ['ơ', 'ớ', 'ờ', 'ở', 'ỡ', 'ợ'],
    ['u', 'ú', 'ù', 'ủ', 'ũ', 'ụ'],
    ['ư', 'ứ', 'ừ', 'ử', 'ữ', 'ự'],
    ['y', 'ý', 'ỳ', 'ỷ', 'ỹ', 'ỵ'],
];

const VOWEL_TABLE_UPPER: [[char; 6]; 12] = [
    ['A', 'Á', 'À', 'Ả', 'Ã', 'Ạ'],
    ['Ă', 'Ắ', 'Ằ', 'Ẳ', 'Ẵ', 'Ặ'],
    ['Â', 'Ấ', 'Ầ', 'Ẩ', 'Ẫ', 'Ậ'],
    ['E', 'É', 'È', 'Ẻ', 'Ẽ', 'Ẹ'],
    ['Ê', 'Ế', 'Ề', 'Ể', 'Ễ', 'Ệ'],
    ['I', 'Í', 'Ì', 'Ỉ', 'Ĩ', 'Ị'],
    ['O', 'Ó', 'Ò', 'Ỏ', 'Õ', 'Ọ'],
    ['Ô', 'Ố', 'Ồ', 'Ổ', 'Ỗ', 'Ộ'],
    ['Ơ', 'Ớ', 'Ờ', 'Ở', 'Ỡ', 'Ợ'],
    ['U', 'Ú', 'Ù', 'Ủ', 'Ũ', 'Ụ'],
    ['Ư', 'Ứ', 'Ừ', 'Ử', 'Ữ', 'Ự'],
    ['Y', 'Ý', 'Ỳ', 'Ỷ', 'Ỹ', 'Ỵ'],
];

#[inline]
pub fn compose_vowel(base: BaseVowel, tone: Tone, upper: bool) -> char {
    let row = base.table_row();
    let col = tone.table_index();
    if upper {
        VOWEL_TABLE_UPPER[row][col]
    } else {
        VOWEL_TABLE[row][col]
    }
}

/// Decompose a Vietnamese vowel character (lower or upper) into `(BaseVowel, Tone, is_upper)`.
pub fn decompose_vowel(ch: char) -> Option<(BaseVowel, Tone, bool)> {
    for (row_idx, row) in VOWEL_TABLE.iter().enumerate() {
        for (col_idx, &vc) in row.iter().enumerate() {
            if vc == ch {
                return Some((
                    BaseVowel::from_row(row_idx)?,
                    match col_idx {
                        0 => Tone::None,
                        1 => Tone::Sac,
                        2 => Tone::Huyen,
                        3 => Tone::Hoi,
                        4 => Tone::Nga,
                        _ => Tone::Nang,
                    },
                    false,
                ));
            }
        }
    }
    for (row_idx, row) in VOWEL_TABLE_UPPER.iter().enumerate() {
        for (col_idx, &vc) in row.iter().enumerate() {
            if vc == ch {
                return Some((
                    BaseVowel::from_row(row_idx)?,
                    match col_idx {
                        0 => Tone::None,
                        1 => Tone::Sac,
                        2 => Tone::Huyen,
                        3 => Tone::Hoi,
                        4 => Tone::Nga,
                        _ => Tone::Nang,
                    },
                    true,
                ));
            }
        }
    }
    None
}

#[inline]
pub fn is_ascii_vowel(ch: char) -> bool {
    matches!(ch.to_ascii_lowercase(), 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
}

#[inline]
pub fn has_vietnamese_diacritic(word: &str) -> bool {
    word.chars().any(|c| {
        if matches!(c, 'đ' | 'Đ') {
            return true;
        }
        if let Some((bv, tone, _)) = decompose_vowel(c) {
            return tone != Tone::None || bv.modifier() != VowelMod::None;
        }
        false
    })
}

/// Strip tone and vowel modifiers from a Vietnamese word back to plain lowercase ASCII.
pub fn to_plain_lowercase(word: &str) -> String {
    let mut out = String::with_capacity(word.len());
    for c in word.chars() {
        if matches!(c, 'đ' | 'Đ') {
            out.push('d');
        } else if let Some((bv, _, _)) = decompose_vowel(c) {
            out.push(bv.to_ascii_base());
        } else {
            for lc in c.to_lowercase() {
                out.push(lc);
            }
        }
    }
    out
}

/// Choose which vowel index (into `vowel_bases`) should bear the tone mark.
///
/// `vowel_bases` contains ONLY the syllable's vowel nucleus (after stripping `qu` / `gi` onset
/// vowels when `gi` is followed by another vowel, or `qu` is followed by a vowel).
pub fn choose_tone_index(
    vowel_bases: &[BaseVowel],
    has_coda: bool,
    modern_orthography: bool,
) -> usize {
    if vowel_bases.is_empty() {
        return 0;
    }
    if vowel_bases.len() == 1 {
        return 0;
    }

    // Rule 1: Any vowel carrying a circumflex or horn/breve modifier (except `u` in `ươ`) takes priority.
    // For `ươ`, `ơ` (the second vowel) always carries the tone.
    if vowel_bases.len() >= 2
        && vowel_bases[0] == BaseVowel::UHorn
        && vowel_bases[1] == BaseVowel::OHorn
    {
        return 1;
    }
    for (idx, &bv) in vowel_bases.iter().enumerate() {
        if bv.modifier() != VowelMod::None {
            return idx;
        }
    }

    // Rule 2: 3-vowel sequences (no modifier on any vowel, e.g., oai, oay, oeo, uay, uya, uyu):
    // tone always goes on the middle vowel (index 1).
    if vowel_bases.len() >= 3 {
        return 1;
    }

    // Rule 3: 2-vowel sequences without modifiers:
    let (v0, v1) = (vowel_bases[0], vowel_bases[1]);
    if has_coda {
        // Closed syllable: second vowel carries tone (toàn, huỳnh, hoan, loan, chuẩn...)
        return 1;
    }

    // Open syllable (no coda):
    // Check oa, oe, uy
    let is_oa_oe_uy = matches!(
        (v0, v1),
        (BaseVowel::O, BaseVowel::A)
            | (BaseVowel::O, BaseVowel::E)
            | (BaseVowel::U, BaseVowel::Y)
    );
    if is_oa_oe_uy {
        if modern_orthography {
            1 // hoà, khoẻ, thuý
        } else {
            0 // hòa, khỏe, thúy
        }
    } else {
        // All other open diphthongs (ai, ao, au, ay, eo, ia, iu, oi, ua, ui, ưu, ưa...):
        // tone goes on the first vowel (hải, bảo, mùa, cưa, núi, mía...).
        0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedSyllable {
    pub onset: String,
    pub vowels: Vec<BaseVowel>,
    pub coda: String,
    pub tone: Tone,
}

const TEENCODE_WHITELIST: &[&str] = &[
    "zui", "zẻ", "zậy", "zị", "dzô", "dzậy", "gòy", "ròy", "zòy", "thík", "bít", "bík", "hok",
    "họk", "lúk", "khúk", "đc", "dc", "đk", "dk", "k", "ko", "kh", "khg", "nhg", "bt", "ntn",
    "mng", "cx", "vs", "vl", "trc", "đg", "đt", "sp", "nv", "nhìu", "xíu", "z", "j",
];

pub fn is_teencode_word(word_lower: &str) -> bool {
    TEENCODE_WHITELIST.contains(&word_lower)
}

/// Parse a Vietnamese word (composed Unicode) into `(onset, vowels, coda, tone)`.
/// Returns `None` if basic character types don't fit `[onset][vowels][coda]`.
pub fn parse_syllable(word: &str) -> Option<ParsedSyllable> {
    let mut chars: Vec<(char, Option<(BaseVowel, Tone)>)> = Vec::with_capacity(word.len());
    let mut tone = Tone::None;
    let mut tone_count = 0usize;

    for c in word.chars() {
        if let Some((bv, t, _)) = decompose_vowel(c) {
            if t != Tone::None {
                tone = t;
                tone_count += 1;
                if tone_count > 1 {
                    return None;
                }
            }
            chars.push((bv.to_ascii_base(), Some((bv, t))));
        } else if c == 'đ' || c == 'Đ' {
            chars.push(('đ', None));
        } else if c.is_ascii_alphabetic() {
            chars.push((c.to_ascii_lowercase(), None));
        } else {
            return None;
        }
    }

    if chars.is_empty() {
        return None;
    }

    let first_vowel_idx = chars.iter().position(|(_, v)| v.is_some())?;

    // Determine onset boundary, handling special `qu` and `gi` initials.
    let vowel_start = if first_vowel_idx > 0 && first_vowel_idx + 1 < chars.len() {
        let prev = chars[first_vowel_idx - 1].0;
        let curr = chars[first_vowel_idx].0;
        let curr_mod = chars[first_vowel_idx].1.map(|(bv, _)| bv.modifier());
        let curr_tone = chars[first_vowel_idx].1.map(|(_, t)| t);
        let next_is_vowel = chars[first_vowel_idx + 1].1.is_some();

        if next_is_vowel
            && ((prev == 'q'
                && curr == 'u'
                && first_vowel_idx == 1
                && curr_mod == Some(VowelMod::None)
                && curr_tone == Some(Tone::None))
                || (prev == 'g'
                    && curr == 'i'
                    && first_vowel_idx == 1
                    && curr_mod == Some(VowelMod::None)
                    && curr_tone == Some(Tone::None)))
        {
            first_vowel_idx + 1
        } else {
            first_vowel_idx
        }
    } else {
        first_vowel_idx
    };

    let onset: String = chars[..vowel_start].iter().map(|(c, _)| *c).collect();

    let mut vowel_end = vowel_start;
    let mut vowels = Vec::with_capacity(3);
    while vowel_end < chars.len() {
        if let Some((bv, _)) = chars[vowel_end].1 {
            vowels.push(bv);
            vowel_end += 1;
        } else {
            break;
        }
    }

    if vowels.is_empty() || vowels.len() > 3 {
        return None;
    }

    // Remaining chars must all be consonants (if a vowel appears after coda, e.g. "teacher", "banana", invalid!)
    let mut coda = String::new();
    for &(c, v) in &chars[vowel_end..] {
        if v.is_some() {
            return None;
        }
        coda.push(c);
    }

    Some(ParsedSyllable {
        onset,
        vowels,
        coda,
        tone,
    })
}

fn is_valid_onset_with(onset: &str, allow_teencode: bool) -> bool {
    if allow_teencode && matches!(onset, "z" | "dz") {
        return true;
    }
    matches!(
        onset,
        "" | "b"
            | "c"
            | "ch"
            | "d"
            | "đ"
            | "g"
            | "gh"
            | "gi"
            | "h"
            | "k"
            | "kh"
            | "kr"
            | "l"
            | "m"
            | "n"
            | "ng"
            | "ngh"
            | "nh"
            | "p"
            | "ph"
            | "qu"
            | "r"
            | "s"
            | "t"
            | "th"
            | "tr"
            | "v"
            | "x"
    )
}

fn is_valid_orthography(onset: &str, first_vowel: BaseVowel) -> bool {
    let base = first_vowel.to_ascii_base();
    match onset {
        // c before e, i, y is invalid (must use k, except qu handled separately)
        "c" => !matches!(base, 'e' | 'i' | 'y'),
        // k before a, o, u is invalid (must use c)
        "k" => matches!(base, 'e' | 'i' | 'y'),
        // g before e is invalid (must use gh); g before i IS valid (gì, gìn)
        "g" => base != 'e',
        // gh only before e, i (in modern usage mostly e, ê)
        "gh" => matches!(base, 'e' | 'i'),
        // ng before e, i is invalid (must use ngh)
        "ng" => !matches!(base, 'e' | 'i'),
        // ngh only before e, i
        "ngh" => matches!(base, 'e' | 'i'),
        // q without u is invalid
        "q" => false,
        _ => true,
    }
}

fn is_valid_coda(coda: &str) -> bool {
    matches!(coda, "" | "c" | "ch" | "m" | "n" | "ng" | "nh" | "p" | "t")
}

fn is_valid_rhyme(
    onset: &str,
    vowels: &[BaseVowel],
    coda: &str,
    tone: Tone,
    check_stop_tone: bool,
) -> bool {
    if !is_valid_coda(coda) {
        return false;
    }

    // Stop-coda tone rule: c, ch, p, t only accept Sac or Nang when checking complete words.
    if check_stop_tone
        && matches!(coda, "c" | "ch" | "p" | "t")
        && !matches!(tone, Tone::Sac | Tone::Nang)
    {
        return false;
    }

    let has_coda = !coda.is_empty();

    match vowels {
        [v0] => {
            // Single vowel + coda restrictions (`ă` and `â` cannot stand in an open syllable):
            match coda {
                "" => !matches!(v0, BaseVowel::ABreve | BaseVowel::ACirc),
                // ch / nh only after a, ê, i (and y when onset is `qu`, e.g., quỳnh, quýnh, quỵch)
                "ch" | "nh" => {
                    matches!(v0, BaseVowel::A | BaseVowel::ECirc | BaseVowel::I)
                        || (onset == "qu" && *v0 == BaseVowel::Y)
                }
                // ing with tone or in general: Vietnamese uses inh, not ing!
                "c" | "ng" => !matches!(v0, BaseVowel::E | BaseVowel::I | BaseVowel::Y),
                // m, n, p, t: invalid after y (except `qu` onset + `y` + `p`/`t`, e.g., quýt, quỵt)
                "m" | "n" | "p" | "t" => {
                    *v0 != BaseVowel::Y || (onset == "qu" && matches!(coda, "p" | "t"))
                }
                _ => false,
            }
        }
        [v0, v1] => {
            use BaseVowel::*;
            // Check valid diphthong + modifier + coda compatibility
            match (v0, v1) {
                // Open diphthongs (cannot take a consonant coda)
                (A, I)
                | (A, O)
                | (A, U)
                | (ACirc, U)
                | (A, Y)
                | (ACirc, Y)
                | (E, O)
                | (ECirc, U)
                | (I, A)
                | (I, U)
                | (O, I)
                | (OCirc, I)
                | (OHorn, I)
                | (U, I)
                | (UHorn, I)
                | (UHorn, A)
                | (UHorn, U) => !has_coda,

                // `ua` can only be open (`mua`, `của`), `uâ` (`tuần`, `xuân`, `khuâng`) requires coda
                (U, A) => !has_coda,
                (U, ACirc) => matches!(coda, "n" | "ng" | "t"),

                // `oa` (`hòa`, `hoan`), `oă` (`hoặc`, `xoắn`, `ngoặc` requires coda)
                (O, A) => matches!(coda, "" | "c" | "ch" | "m" | "n" | "ng" | "nh" | "p" | "t"),
                (O, ABreve) => matches!(coda, "c" | "m" | "n" | "ng" | "p" | "t"),

                // `oe` (`khỏe`, `loẹt`, `hoen`)
                (O, E) => matches!(coda, "" | "n" | "t"),

                // `uy` (`thúy`, `quỳnh`, `huỳnh`, `tuýt`, `tuýp`)
                (U, Y) => matches!(coda, "" | "ch" | "n" | "nh" | "p" | "t"),

                // `uê` (`huế`, `thuê`, `tuệch`, `xuềnh`)
                (U, ECirc) => matches!(coda, "" | "ch" | "nh" | "n" | "t"),

                // `iê` (`tiếng`, `biển`, `việt`) & `yê` (`yên`, `quyền`, `yết`) require coda
                (I, ECirc) | (Y, ECirc) => {
                    matches!(coda, "c" | "m" | "n" | "ng" | "p" | "t")
                }

                // `uô` (`muốn`, `cuộc`, `buồn`) requires coda
                (U, OCirc) => matches!(coda, "c" | "m" | "n" | "ng" | "p" | "t"),

                // `ươ` (`trường`, `được`, `mướn`, `tưởng`) requires coda
                (UHorn, OHorn) => matches!(coda, "c" | "m" | "n" | "ng" | "p" | "t"),

                // `uơ` (`huơ`, `thuở`, `quơ`) is open only (no coda)
                (U, OHorn) => !has_coda,

                _ => false,
            }
        }
        [v0, v1, v2] => {
            use BaseVowel::*;
            // Triphthongs: nearly all are open (no coda), EXCEPT `uyê` (`thuyền`, `tuyết`, `chuyện`)!
            match (v0, v1, v2) {
                (U, Y, ECirc) => matches!(coda, "n" | "t"),
                (I, ECirc, U)
                | (Y, ECirc, U)
                | (O, A, I)
                | (O, A, Y)
                | (O, E, O)
                | (U, A, Y)
                | (U, ACirc, Y)
                | (U, OCirc, I)
                | (UHorn, OHorn, I)
                | (UHorn, OHorn, U)
                | (U, Y, A)
                | (U, Y, U)
                | (U, ECirc, U)
                | (O, A, O) => !has_coda,
                _ => false,
            }
        }
        _ => false,
    }
}

/// Full strict Vietnamese syllable validation for completed words (enforces stop-coda tone rules).
pub fn is_valid_vietnamese(word: &str, allow_teencode: bool) -> bool {
    is_valid_vietnamese_impl(word, allow_teencode, true)
}

/// Lenient Vietnamese syllable validation for in-progress composition (does not require stop-coda tone yet).
pub fn is_valid_vietnamese_in_progress(word: &str, allow_teencode: bool) -> bool {
    is_valid_vietnamese_impl(word, allow_teencode, false)
}

fn is_valid_vietnamese_impl(word: &str, allow_teencode: bool, check_stop_tone: bool) -> bool {
    if word.is_empty() {
        return false;
    }
    let lower = word.to_lowercase();
    if matches!(lower.as_str(), "đắk" | "lắk" | "krông") {
        return true;
    }
    if allow_teencode && is_teencode_word(&lower) {
        return true;
    }
    let Some(parsed) = parse_syllable(word) else {
        return false;
    };
    if !is_valid_onset_with(&parsed.onset, allow_teencode) {
        return false;
    }
    if !is_valid_orthography(&parsed.onset, parsed.vowels[0]) {
        return false;
    }
    // Labial onsets (b, m, p, ph, v) do not pair with rounded medial `oe` in Vietnamese (blocks `more` -> `mỏe`).
    if matches!(parsed.onset.as_str(), "b" | "m" | "p" | "ph" | "v")
        && parsed.vowels.len() == 2
        && parsed.vowels[0] == BaseVowel::O
        && parsed.vowels[1] == BaseVowel::E
    {
        return false;
    }
    is_valid_rhyme(
        &parsed.onset,
        &parsed.vowels,
        &parsed.coda,
        parsed.tone,
        check_stop_tone,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_syllables_pass() {
        for w in [
            "trường", "được", "người", "nước", "tưởng", "chừng", "hòa", "thúy", "hoà", "thuý",
            "quả", "quá", "quần", "quyền", "quỳ", "già", "gì", "giời", "giòi", "giường",
            "thuyền", "hoặc", "xoắn", "ngoặc", "miếng", "sạch", "thuở", "huơ", "khuỷu",
            "nghĩ", "ghế", "kiến", "cá",
        ] {
            assert!(is_valid_vietnamese(w, true), "expected valid: {w}");
        }
    }

    #[test]
    fn invalid_syllables_and_english_rejected() {
        for w in [
            "sign", "align", "design", "john", "tech", "such", "switch", "branch", "more",
            "this", "makes", "sense", "server", "firewall", "git", "docker", "stop", "chat",
            "nuoc", "mươc", "cảt", "màc", "cing", "kà", "gha", "ngi", "qu", "thuyèn",
        ] {
            assert!(!is_valid_vietnamese(w, false), "expected invalid: {w}");
        }
    }
}
