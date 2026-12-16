//! Free-order Vietnamese Telex engine (Telex-only, no VNI).
//!
//! Reconstructs the composed Vietnamese syllable cleanly from the raw ASCII keystroke
//! history so out-of-order modifiers (`w`, `d`, `aa/ee/oo`) and tone marks (`s/f/r/x/j/z`)
//! behave consistently during fast typing and backspace editing.

use crate::phonology::{
    choose_tone_index, compose_vowel, decompose_vowel, is_ascii_vowel, BaseVowel, Tone, VowelMod,
};

#[derive(Debug, Clone, Copy)]
struct Cell {
    /// Lowercase ASCII base letter ('a'..'z').
    ch: char,
    upper: bool,
    vmod: VowelMod,
    stroke_d: bool,
    from_standalone_w: bool,
}

impl Cell {
    fn plain(ch: char) -> Self {
        Self {
            ch: ch.to_ascii_lowercase(),
            upper: ch.is_ascii_uppercase(),
            vmod: VowelMod::None,
            stroke_d: false,
            from_standalone_w: false,
        }
    }

    fn is_vowel_cell(&self) -> bool {
        self.vmod != VowelMod::None || is_ascii_vowel(self.ch)
    }

    fn to_base_vowel(self) -> Option<BaseVowel> {
        BaseVowel::from_ascii_and_mod(self.ch, self.vmod)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InputMethod {
    #[default]
    Telex,
    Vni,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TelexOptions {
    pub modern_orthography: bool,
    pub w_to_u_horn: bool,
    pub input_method: InputMethod,
}

impl Default for TelexOptions {
    fn default() -> Self {
        Self {
            modern_orthography: false,
            w_to_u_horn: true,
            input_method: InputMethod::Telex,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelexOutput {
    pub text: String,
    pub tone: Tone,
    /// True if any Vietnamese diacritic or stroke was applied (not plain raw ASCII).
    pub transformed: bool,
    /// True if a double/triple-key Telex escape occurred (`aaa`->`aa`, `ddd`->`dd`, `www`->`ww`, `ass`->`as`, `caff`->`caf`, `aww`->`aw`).
    pub escaped: bool,
}

fn is_qu_u_at(cells: &[Cell], idx: usize) -> bool {
    idx == 1
        && cells.len() > 2
        && cells[0].ch == 'q'
        && cells[1].ch == 'u'
        && cells[1].vmod == VowelMod::None
        && cells[2].is_vowel_cell()
}

fn is_gi_i_at(cells: &[Cell], idx: usize) -> bool {
    idx == 1
        && cells.len() > 2
        && cells[0].ch == 'g'
        && cells[1].ch == 'i'
        && cells[1].vmod == VowelMod::None
        && cells[2].is_vowel_cell()
}

fn has_following_letter_after(cells: &[Cell], idx: usize) -> bool {
    idx + 1 < cells.len()
}

fn can_double_circumflex_across(vowel: char, between: &[Cell]) -> bool {
    match between {
        [] => true,
        [a] if matches!(a.ch, 'c' | 'm' | 'n' | 'p' | 't') => true,
        [a] if a.ch == 'u' => matches!(vowel, 'a' | 'e'),
        [a] if a.ch == 'y' => vowel == 'a',
        [a] if a.ch == 'i' => vowel == 'o',
        [a, b]
            if matches!(
                (a.ch, b.ch),
                ('c', 'h') | ('n', 'g') | ('g', 'n') | ('n', 'h') | ('h', 'n')
            ) =>
        {
            true
        }
        _ => false,
    }
}

fn can_stroke_d_across(after_d: &[Cell]) -> bool {
    let mut saw_coda = false;
    for c in after_d {
        if matches!(c.ch, 'a' | 'e' | 'i' | 'o' | 'u' | 'y') {
            if saw_coda {
                return false;
            }
        } else if matches!(c.ch, 'c' | 'g' | 'h' | 'm' | 'n' | 'p' | 't') {
            saw_coda = true;
        } else {
            return false;
        }
    }
    true
}

/// Apply free-order Telex transformation over a raw ASCII token using default `w -> ư` behavior.
pub fn apply_telex(raw: &str, modern_orthography: bool) -> TelexOutput {
    apply_telex_with_options(
        raw,
        TelexOptions {
            modern_orthography,
            w_to_u_horn: true,
            input_method: InputMethod::Telex,
        },
    )
}

/// Apply free-order Telex or VNI transformation over a raw ASCII token with explicit options.
pub fn apply_telex_with_options(raw: &str, opts: TelexOptions) -> TelexOutput {
    if opts.input_method == InputMethod::Vni {
        return apply_vni_with_options(raw, opts);
    }
    let modern_orthography = opts.modern_orthography;
    let mut cells: Vec<Cell> = Vec::with_capacity(raw.len());
    let mut active_tone = Tone::None;
    let mut last_tone_key: Option<char> = None;
    let mut d_escaped = false;
    let mut w_escaped = false;
    let mut escaped_circ: [bool; 3] = [false; 3]; // a, e, o
    let mut escaped_tone_key: Option<char> = None;
    let mut prev_raw_lower: Option<char> = None;

    for raw_ch in raw.chars() {
        let lower = raw_ch.to_ascii_lowercase();
        let is_upper = raw_ch.is_ascii_uppercase();

        // 1. Tone keys: s, f, r, x, j, z
        if let Some(tone) = Tone::from_telex_key(lower) {
            let has_vowel = cells.iter().any(|c| c.is_vowel_cell());
            if !has_vowel {
                cells.push(Cell::plain(raw_ch));
                prev_raw_lower = Some(lower);
                continue;
            }
            if escaped_tone_key == Some(lower) {
                cells.push(Cell::plain(raw_ch));
                prev_raw_lower = Some(lower);
                continue;
            }
            // Only treat same-key double-tap (`ass` -> `as`, `caff` -> `caf`) as an escape when
            // pressed ADJACENTLY; non-adjacent repeats (`uses`, `cases`, `lists`, `servers`) must NOT escape!
            if active_tone == tone
                && last_tone_key == Some(lower)
                && prev_raw_lower == Some(lower)
            {
                active_tone = Tone::None;
                last_tone_key = None;
                escaped_tone_key = Some(lower);
                cells.push(Cell::plain(raw_ch));
            } else {
                active_tone = tone;
                last_tone_key = Some(lower);
                escaped_tone_key = None;
            }
            prev_raw_lower = Some(lower);
            continue;
        }

        if lower == 'z' {
            if active_tone != Tone::None {
                active_tone = Tone::None;
                last_tone_key = None;
            } else {
                cells.push(Cell::plain(raw_ch));
            }
            prev_raw_lower = Some(lower);
            continue;
        }

        // 2. Stroke `d` -> `đ` (free-order anywhere across valid Vietnamese syllable, plus `ddd` -> `dd`)
        if lower == 'd' {
            if !d_escaped && !cells.is_empty() && cells[0].ch == 'd' {
                if !cells[0].stroke_d
                    && !cells[1..].iter().any(|c| c.ch == 'd')
                    && can_stroke_d_across(&cells[1..])
                {
                    cells[0].stroke_d = true;
                    prev_raw_lower = Some(lower);
                    continue;
                }
                if cells[0].stroke_d && cells.len() == 1 {
                    // Undo `đ` back to `dd` only when pressing `d` right after initial `đ` (`ddd` -> `dd`)
                    cells[0].stroke_d = false;
                    cells.push(Cell::plain(raw_ch));
                    d_escaped = true;
                    prev_raw_lower = Some(lower);
                    continue;
                }
            }
            cells.push(Cell::plain(raw_ch));
            prev_raw_lower = Some(lower);
            continue;
        }

        // 3. Circumflex doubling: aa -> â, ee -> ê, oo -> ô (free-order + `aaa`/`eee`/`ooo` escape)
        if matches!(lower, 'a' | 'e' | 'o') {
            let circ_idx = match lower {
                'a' => 0,
                'e' => 1,
                _ => 2,
            };

            if !escaped_circ[circ_idx] {
                let has_horn_breve = cells.iter().any(|c| c.vmod == VowelMod::HornBreve);
                // Keep `o` + `e` + `o` (`ngoefo` -> `ngoèo`) and `o` + `a` + `o` (`ngoaof` -> `ngoào`)
                // as triphthongs, because `ôe` and `ôa` do not exist in Vietnamese.
                let forming_o_triphthong = lower == 'o'
                    && cells.len() >= 2
                    && cells[cells.len() - 2].ch == 'o'
                    && cells[cells.len() - 2].vmod == VowelMod::None
                    && matches!(cells[cells.len() - 1].ch, 'e' | 'a')
                    && cells[cells.len() - 1].vmod == VowelMod::None;

                if !forming_o_triphthong {
                    if let Some(pos) = cells
                        .iter()
                        .rposition(|c| c.ch == lower && !c.from_standalone_w)
                    {
                        match cells[pos].vmod {
                            VowelMod::None
                                if !has_horn_breve
                                    && can_double_circumflex_across(lower, &cells[pos + 1..]) =>
                            {
                                cells[pos].vmod = VowelMod::Circumflex;
                                prev_raw_lower = Some(lower);
                                continue;
                            }
                            VowelMod::Circumflex if pos + 1 == cells.len() => {
                                // Triple vowel immediately after circumflex (aaa, eee, ooo): undo to double ASCII
                                cells[pos].vmod = VowelMod::None;
                                escaped_circ[circ_idx] = true;
                                cells.push(Cell::plain(raw_ch));
                                prev_raw_lower = Some(lower);
                                continue;
                            }
                            _ => {}
                        }
                    }
                }
            }

            cells.push(Cell::plain(raw_ch));
            prev_raw_lower = Some(lower);
            continue;
        }

        // 4. Horn / Breve `w` (free-order anywhere)
        if lower == 'w' {
            if w_escaped {
                cells.push(Cell::plain(raw_ch));
                prev_raw_lower = Some(lower);
                continue;
            }

            // Case 4a: Empty buffer -> standalone `ư` (only when `w_to_u_horn` is enabled)
            if cells.is_empty() {
                if opts.w_to_u_horn {
                    cells.push(Cell {
                        ch: 'u',
                        upper: is_upper,
                        vmod: VowelMod::HornBreve,
                        stroke_d: false,
                        from_standalone_w: true,
                    });
                } else {
                    cells.push(Cell::plain(raw_ch));
                }
                prev_raw_lower = Some(lower);
                continue;
            }

            // Case 4b: Immediate double-w on standalone `ư` (`ww` -> `w`)
            if cells.len() == 1 && cells[0].from_standalone_w {
                cells[0] = Cell::plain(if cells[0].upper { 'W' } else { 'w' });
                w_escaped = true;
                continue;
            }

            // Case 4c: Immediate undo `aww` -> `aw`, `oww` -> `ow`, `uww` -> `uw`
            if let Some(last) = cells.last_mut() {
                if last.vmod == VowelMod::HornBreve && matches!(last.ch, 'a' | 'o' | 'u') {
                    last.vmod = VowelMod::None;
                    w_escaped = true;
                    cells.push(Cell::plain(raw_ch));
                    continue;
                }
            }

            // Case 4d: Check `u` + `o` pair (not `qu` onset)
            let mut applied = false;
            for i in 0..cells.len().saturating_sub(1) {
                if cells[i].ch == 'u'
                    && cells[i + 1].ch == 'o'
                    && !is_qu_u_at(&cells, i)
                    && cells[i].vmod != VowelMod::Circumflex
                    && cells[i + 1].vmod != VowelMod::Circumflex
                {
                    if cells[i].vmod == VowelMod::HornBreve && cells[i + 1].vmod == VowelMod::None {
                        // e.g. `truw` + `o` + `w` -> `trươ`
                        cells[i + 1].vmod = VowelMod::HornBreve;
                        applied = true;
                        break;
                    } else if cells[i].vmod == VowelMod::None && cells[i + 1].vmod == VowelMod::None
                    {
                        // If followed by coda or another vowel (`truongw`, `duocw`, `nguoiw`, `ruouw`), turn BOTH into `ươ`.
                        // Otherwise (`huow`, `thuowr`) leave `u` plain and turn `o` into `ơ` (`uơ`).
                        if has_following_letter_after(&cells, i + 1) {
                            cells[i].vmod = VowelMod::HornBreve;
                        }
                        cells[i + 1].vmod = VowelMod::HornBreve;
                        applied = true;
                        break;
                    }
                }
            }
            if applied {
                continue;
            }

            // Case 4e: `oa` + `w` -> `oă` (only `a` gets breve, keep `o` plain)
            for i in 0..cells.len().saturating_sub(1) {
                if cells[i].ch == 'o'
                    && cells[i + 1].ch == 'a'
                    && cells[i].vmod == VowelMod::None
                    && cells[i + 1].vmod == VowelMod::None
                {
                    cells[i + 1].vmod = VowelMod::HornBreve;
                    applied = true;
                    break;
                }
            }
            if applied {
                continue;
            }

            // Case 4e2: `ua` + `w` -> `ưa` (`suawr` -> `sửa`, `muaw` -> `mưa`, skipping `qu` onset like `quặng`)
            for i in 0..cells.len().saturating_sub(1) {
                if cells[i].ch == 'u'
                    && cells[i + 1].ch == 'a'
                    && !is_qu_u_at(&cells, i)
                    && cells[i].vmod == VowelMod::None
                    && cells[i + 1].vmod == VowelMod::None
                {
                    cells[i].vmod = VowelMod::HornBreve;
                    applied = true;
                    break;
                }
            }
            if applied {
                continue;
            }

            // Case 4f: Rightmost modifiable vowel (`a`, `o`, `u`), skipping `u` in `qu` onset
            for i in (0..cells.len()).rev() {
                if is_qu_u_at(&cells, i) {
                    continue;
                }
                if matches!(cells[i].ch, 'a' | 'o' | 'u') && cells[i].vmod == VowelMod::None {
                    cells[i].vmod = VowelMod::HornBreve;
                    applied = true;
                    break;
                }
            }
            if applied {
                continue;
            }

            // No modifiable vowel found -> literal `w`
            cells.push(Cell::plain(raw_ch));
            prev_raw_lower = Some(lower);
            continue;
        }

        // 5. Any other letter (consonants or `i`/`u`/`y`)
        cells.push(Cell::plain(raw_ch));
        prev_raw_lower = Some(lower);

        // Retroactive fix: if `uơ` was formed while typing (`truow` -> `truo` + `w` = `truơ`)
        // and now a consonant or `i`/`u` just arrived after `ơ`, upgrade `u` -> `ư` (`trươ...`),
        // EXCEPT when `q` is the initial (`quơ` stays `quơ`).
        let len = cells.len();
        if len >= 3 {
            for i in 0..len - 2 {
                if cells[i].ch == 'u'
                    && cells[i].vmod == VowelMod::None
                    && cells[i + 1].ch == 'o'
                    && cells[i + 1].vmod == VowelMod::HornBreve
                    && !is_qu_u_at(&cells, i)
                {
                    cells[i].vmod = VowelMod::HornBreve;
                }
            }
        }
    }

    // Determine vowel nucleus indices (excluding `u` of `qu` and `i` of `gi` when followed by another vowel)
    let mut vowel_indices: Vec<usize> = Vec::with_capacity(3);
    for (idx, cell) in cells.iter().enumerate() {
        if !cell.is_vowel_cell() {
            continue;
        }
        if is_qu_u_at(&cells, idx) || is_gi_i_at(&cells, idx) {
            continue;
        }
        // Only collect contiguous vowel cluster (stop if a consonant already appeared after vowels)
        if let Some(&last_v) = vowel_indices.last() {
            if idx != last_v + 1 {
                continue;
            }
        }
        vowel_indices.push(idx);
    }

    let tone_target_cell = if !vowel_indices.is_empty() && active_tone != Tone::None {
        let bases: Vec<BaseVowel> = vowel_indices
            .iter()
            .filter_map(|&idx| cells[idx].to_base_vowel())
            .collect();
        if bases.len() == vowel_indices.len() {
            let last_v_idx = *vowel_indices.last().unwrap_or(&0);
            let has_coda = last_v_idx + 1 < cells.len();
            let rel = choose_tone_index(&bases, has_coda, modern_orthography);
            Some(vowel_indices[rel])
        } else {
            None
        }
    } else {
        None
    };

    let mut text = String::with_capacity(cells.len() * 2);
    for (idx, cell) in cells.iter().enumerate() {
        if cell.stroke_d {
            text.push(if cell.upper { 'Đ' } else { 'đ' });
        } else if let Some(bv) = cell.to_base_vowel() {
            let t = if tone_target_cell == Some(idx) {
                active_tone
            } else {
                Tone::None
            };
            text.push(compose_vowel(bv, t, cell.upper));
        } else {
            text.push(if cell.upper {
                cell.ch.to_ascii_uppercase()
            } else {
                cell.ch
            });
        }
    }

    let transformed = text != raw;
    let escaped = d_escaped
        || w_escaped
        || escaped_circ.iter().any(|&b| b)
        || escaped_tone_key.is_some();
    TelexOutput {
        text,
        tone: if tone_target_cell.is_some() {
            active_tone
        } else {
            Tone::None
        },
        transformed,
        escaped,
    }
}

fn vni_tone_from_digit(d: char) -> Option<Tone> {
    match d {
        '1' => Some(Tone::Sac),
        '2' => Some(Tone::Huyen),
        '3' => Some(Tone::Hoi),
        '4' => Some(Tone::Nga),
        '5' => Some(Tone::Nang),
        _ => None,
    }
}

fn tone_to_vni_char(tone: Tone) -> Option<char> {
    match tone {
        Tone::None => None,
        Tone::Sac => Some('1'),
        Tone::Huyen => Some('2'),
        Tone::Hoi => Some('3'),
        Tone::Nga => Some('4'),
        Tone::Nang => Some('5'),
    }
}

fn apply_vni_with_options(raw: &str, opts: TelexOptions) -> TelexOutput {
    let modern_orthography = opts.modern_orthography;
    let mut cells: Vec<Cell> = Vec::with_capacity(raw.len());
    let mut active_tone = Tone::None;
    let mut last_tone_key: Option<char> = None;
    let mut escaped_tone_key: Option<char> = None;
    let mut d_escaped = false;
    let mut circ_escaped = false;
    let mut horn_escaped = false;
    let mut breve_escaped = false;
    let mut prev_raw_lower: Option<char> = None;

    for raw_ch in raw.chars() {
        let lower = raw_ch.to_ascii_lowercase();

        // 1. VNI tone digits: 1-5, plus 0 to clear active tone
        if let Some(tone) = vni_tone_from_digit(lower) {
            let has_vowel = cells.iter().any(|c| c.is_vowel_cell());
            if !has_vowel || escaped_tone_key == Some(lower) {
                cells.push(Cell::plain(raw_ch));
                prev_raw_lower = Some(lower);
                continue;
            }
            if active_tone == tone
                && last_tone_key == Some(lower)
                && prev_raw_lower == Some(lower)
            {
                active_tone = Tone::None;
                last_tone_key = None;
                escaped_tone_key = Some(lower);
                cells.push(Cell::plain(raw_ch));
            } else {
                active_tone = tone;
                last_tone_key = Some(lower);
                escaped_tone_key = None;
            }
            prev_raw_lower = Some(lower);
            continue;
        }

        if lower == '0' {
            if active_tone != Tone::None {
                active_tone = Tone::None;
                last_tone_key = None;
            } else {
                cells.push(Cell::plain(raw_ch));
            }
            prev_raw_lower = Some(lower);
            continue;
        }

        // 2. VNI `9`: `d` -> `đ`
        if lower == '9' {
            if !d_escaped && !cells.is_empty() && cells[0].ch == 'd' {
                if !cells[0].stroke_d
                    && !cells[1..].iter().any(|c| c.ch == 'd')
                    && can_stroke_d_across(&cells[1..])
                {
                    cells[0].stroke_d = true;
                    prev_raw_lower = Some(lower);
                    continue;
                }
                if cells[0].stroke_d && prev_raw_lower == Some('9') {
                    cells[0].stroke_d = false;
                    cells.push(Cell::plain(raw_ch));
                    d_escaped = true;
                    prev_raw_lower = Some(lower);
                    continue;
                }
            }
            cells.push(Cell::plain(raw_ch));
            prev_raw_lower = Some(lower);
            continue;
        }

        // 3. VNI `6`: circumflex `â`, `ê`, `ô`
        if lower == '6' {
            if !circ_escaped {
                if prev_raw_lower == Some('6') {
                    if let Some(pos) = cells.iter().rposition(|c| c.vmod == VowelMod::Circumflex) {
                        cells[pos].vmod = VowelMod::None;
                        circ_escaped = true;
                        cells.push(Cell::plain(raw_ch));
                        prev_raw_lower = Some(lower);
                        continue;
                    }
                } else {
                    let has_horn_breve = cells.iter().any(|c| c.vmod == VowelMod::HornBreve);
                    if !has_horn_breve {
                        if let Some(pos) = cells.iter().rposition(|c| {
                            matches!(c.ch, 'a' | 'e' | 'o') && c.vmod == VowelMod::None
                        }) {
                            if can_double_circumflex_across(cells[pos].ch, &cells[pos + 1..]) {
                                cells[pos].vmod = VowelMod::Circumflex;
                                prev_raw_lower = Some(lower);
                                continue;
                            }
                        }
                    }
                }
            }
            cells.push(Cell::plain(raw_ch));
            prev_raw_lower = Some(lower);
            continue;
        }

        // 4. VNI `7`: horn `ơ`, `ư`, `ươ`
        if lower == '7' {
            if !horn_escaped {
                if prev_raw_lower == Some('7')
                    && cells
                        .iter()
                        .any(|c| c.vmod == VowelMod::HornBreve && matches!(c.ch, 'o' | 'u'))
                {
                    for c in &mut cells {
                        if matches!(c.ch, 'o' | 'u') && c.vmod == VowelMod::HornBreve {
                            c.vmod = VowelMod::None;
                        }
                    }
                    horn_escaped = true;
                    cells.push(Cell::plain(raw_ch));
                    prev_raw_lower = Some(lower);
                    continue;
                }

                let mut applied = false;
                for i in 0..cells.len().saturating_sub(1) {
                    if cells[i].ch == 'u'
                        && cells[i + 1].ch == 'o'
                        && !is_qu_u_at(&cells, i)
                        && cells[i].vmod == VowelMod::None
                        && cells[i + 1].vmod == VowelMod::None
                    {
                        if has_following_letter_after(&cells, i + 1) {
                            cells[i].vmod = VowelMod::HornBreve;
                        }
                        cells[i + 1].vmod = VowelMod::HornBreve;
                        applied = true;
                        break;
                    }
                }
                if !applied {
                    for i in 0..cells.len().saturating_sub(1) {
                        if cells[i].ch == 'u'
                            && cells[i + 1].ch == 'a'
                            && !is_qu_u_at(&cells, i)
                            && cells[i].vmod == VowelMod::None
                            && cells[i + 1].vmod == VowelMod::None
                        {
                            cells[i].vmod = VowelMod::HornBreve;
                            applied = true;
                            break;
                        }
                    }
                }
                if !applied {
                    for i in (0..cells.len()).rev() {
                        if is_qu_u_at(&cells, i) {
                            continue;
                        }
                        if matches!(cells[i].ch, 'o' | 'u') && cells[i].vmod == VowelMod::None {
                            cells[i].vmod = VowelMod::HornBreve;
                            applied = true;
                            break;
                        }
                    }
                }
                if applied {
                    prev_raw_lower = Some(lower);
                    continue;
                }
            }
            cells.push(Cell::plain(raw_ch));
            prev_raw_lower = Some(lower);
            continue;
        }

        // 5. VNI `8`: breve `ă`, `oă`
        if lower == '8' {
            if !breve_escaped {
                if prev_raw_lower == Some('8') {
                    if let Some(pos) = cells
                        .iter()
                        .rposition(|c| c.ch == 'a' && c.vmod == VowelMod::HornBreve)
                    {
                        cells[pos].vmod = VowelMod::None;
                        breve_escaped = true;
                        cells.push(Cell::plain(raw_ch));
                        prev_raw_lower = Some(lower);
                        continue;
                    }
                } else {
                    let mut applied = false;
                    for i in 0..cells.len().saturating_sub(1) {
                        if cells[i].ch == 'o'
                            && cells[i + 1].ch == 'a'
                            && cells[i].vmod == VowelMod::None
                            && cells[i + 1].vmod == VowelMod::None
                        {
                            cells[i + 1].vmod = VowelMod::HornBreve;
                            applied = true;
                            break;
                        }
                    }
                    if !applied {
                        if let Some(pos) = cells
                            .iter()
                            .rposition(|c| c.ch == 'a' && c.vmod == VowelMod::None)
                        {
                            cells[pos].vmod = VowelMod::HornBreve;
                            applied = true;
                        }
                    }
                    if applied {
                        prev_raw_lower = Some(lower);
                        continue;
                    }
                }
            }
            cells.push(Cell::plain(raw_ch));
            prev_raw_lower = Some(lower);
            continue;
        }

        cells.push(Cell::plain(raw_ch));
        prev_raw_lower = Some(lower);
    }

    let base_vowels: Vec<Option<BaseVowel>> = cells.iter().map(|c| c.to_base_vowel()).collect();
    let mut tone_target_cell: Option<usize> = None;
    if active_tone != Tone::None {
        let mut syllable_vowels: Vec<(usize, BaseVowel)> = Vec::new();
        for (i, bv_opt) in base_vowels.iter().enumerate() {
            if let Some(bv) = *bv_opt {
                if is_qu_u_at(&cells, i) || is_gi_i_at(&cells, i) {
                    continue;
                }
                syllable_vowels.push((i, bv));
            }
        }
        if syllable_vowels.is_empty() {
            for (i, bv_opt) in base_vowels.iter().enumerate() {
                if let Some(bv) = *bv_opt {
                    syllable_vowels.push((i, bv));
                }
            }
        }
        if !syllable_vowels.is_empty() {
            let vowels_only: Vec<BaseVowel> = syllable_vowels.iter().map(|&(_, b)| b).collect();
            let has_trailing_coda = syllable_vowels
                .last()
                .map(|&(last_idx, _)| last_idx + 1 < cells.len())
                .unwrap_or(false);
            let rel_idx = choose_tone_index(&vowels_only, has_trailing_coda, modern_orthography);
            tone_target_cell = Some(syllable_vowels[rel_idx].0);
        }
    }

    let mut text = String::with_capacity(cells.len() * 3);
    for (i, cell) in cells.iter().enumerate() {
        if cell.stroke_d {
            text.push(if cell.upper { 'Đ' } else { 'đ' });
        } else if let Some(bv) = base_vowels[i] {
            let t = if tone_target_cell == Some(i) {
                active_tone
            } else {
                Tone::None
            };
            text.push(compose_vowel(bv, t, cell.upper));
        } else {
            text.push(if cell.upper {
                cell.ch.to_ascii_uppercase()
            } else {
                cell.ch
            });
        }
    }

    let transformed = text != raw;
    let escaped = d_escaped
        || circ_escaped
        || horn_escaped
        || breve_escaped
        || escaped_tone_key.is_some();
    TelexOutput {
        text,
        tone: if tone_target_cell.is_some() {
            active_tone
        } else {
            Tone::None
        },
        transformed,
        escaped,
    }
}

fn tone_to_telex_char(tone: Tone, all_upper: bool) -> Option<char> {
    let ch = match tone {
        Tone::None => return None,
        Tone::Sac => 's',
        Tone::Huyen => 'f',
        Tone::Hoi => 'r',
        Tone::Nga => 'x',
        Tone::Nang => 'j',
    };
    Some(if all_upper { ch.to_ascii_uppercase() } else { ch })
}

/// Reconstruct a canonical ASCII Telex input sequence that reproduces `word` via
/// [`apply_telex_with_options`]. Used to re-hydrate committed Vietnamese words on caret re-edit.
pub fn reconstruct_telex_from_unicode(word: &str, opts: TelexOptions) -> Option<String> {
    let chars: Vec<char> = word.chars().collect();
    if chars.is_empty() || chars.len() > 12 {
        return None;
    }

    let all_upper = chars.iter().all(|c| !c.is_lowercase());
    let mut raw = String::with_capacity(chars.len() + 4);
    let mut word_tone = Tone::None;
    let mut idx = 0usize;

    while idx < chars.len() {
        let ch = chars[idx];
        if ch == 'đ' {
            raw.push_str(if opts.input_method == InputMethod::Vni {
                "d9"
            } else {
                "dd"
            });
            idx += 1;
            continue;
        }
        if ch == 'Đ' {
            raw.push_str(if opts.input_method == InputMethod::Vni {
                "D9"
            } else if all_upper {
                "DD"
            } else {
                "Dd"
            });
            idx += 1;
            continue;
        }
        if ch.is_ascii_alphabetic() {
            raw.push(ch);
            idx += 1;
            continue;
        }

        let (bv, t, is_upper) = decompose_vowel(ch)?;
        if t != Tone::None {
            if word_tone != Tone::None {
                return None;
            }
            word_tone = t;
        }

        // Handle `ươ` pair together: emit `u`, `o`, `w` (Telex) or `7` (VNI).
        if bv == BaseVowel::UHorn && idx + 1 < chars.len() {
            if let Some((next_bv, next_t, next_upper)) = decompose_vowel(chars[idx + 1]) {
                if next_bv == BaseVowel::OHorn {
                    if next_t != Tone::None {
                        if word_tone != Tone::None {
                            return None;
                        }
                        word_tone = next_t;
                    }
                    raw.push(if is_upper { 'U' } else { 'u' });
                    raw.push(if next_upper { 'O' } else { 'o' });
                    raw.push(if opts.input_method == InputMethod::Vni {
                        '7'
                    } else if all_upper {
                        'W'
                    } else {
                        'w'
                    });
                    idx += 2;
                    continue;
                }
            }
        }

        let base = bv.to_ascii_base();
        let base_out = if is_upper { base.to_ascii_uppercase() } else { base };
        let mod_upper = if all_upper { 'W' } else { 'w' };

        match bv.modifier() {
            VowelMod::None => raw.push(base_out),
            VowelMod::Circumflex => {
                raw.push(base_out);
                if opts.input_method == InputMethod::Vni {
                    raw.push('6');
                } else {
                    raw.push(if all_upper {
                        base.to_ascii_uppercase()
                    } else {
                        base
                    });
                }
            }
            VowelMod::HornBreve => {
                raw.push(base_out);
                if opts.input_method == InputMethod::Vni {
                    raw.push(if base == 'a' { '8' } else { '7' });
                } else {
                    raw.push(mod_upper);
                }
            }
        }
        idx += 1;
    }

    if opts.input_method == InputMethod::Vni {
        if let Some(tone_ch) = tone_to_vni_char(word_tone) {
            raw.push(tone_ch);
        }
    } else if let Some(tone_ch) = tone_to_telex_char(word_tone, all_upper) {
        raw.push(tone_ch);
    }

    if apply_telex_with_options(&raw, opts).text == word {
        return Some(raw);
    }
    let flipped = TelexOptions {
        modern_orthography: !opts.modern_orthography,
        w_to_u_horn: opts.w_to_u_horn,
        input_method: opts.input_method,
    };
    if apply_telex_with_options(&raw, flipped).text == word {
        return Some(raw);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_order_telex_cases() {
        let cases = [
            ("truongwf", "trường"),
            ("truowngf", "trường"),
            ("truowfng", "trường"),
            ("truwowngf", "trường"),
            ("tuongwr", "tưởng"),
            ("chuwngf", "chừng"),
            ("chungwf", "chừng"),
            ("nuocws", "nước"),
            ("dduocwj", "được"),
            ("nguoiwf", "người"),
            ("nguoifw", "người"),
            ("cuoiws", "cưới"),
            ("muonws", "mướn"),
            ("muoons", "muốn"),
            ("quyeenf", "quyền"),
            ("quyeenrf", "quyền"),
            ("giuongwf", "giường"),
            ("thuyeefn", "thuyền"),
            ("hoacwj", "hoặc"),
            ("xoanws", "xoắn"),
            ("ngoacwj", "ngoặc"),
            ("thuowr", "thuở"),
            ("huow", "huơ"),
        ];
        for (raw, expected) in cases {
            assert_eq!(apply_telex(raw, false).text, expected, "raw={raw}");
        }
    }

    #[test]
    fn tone_placement_and_qu_gi() {
        assert_eq!(apply_telex("hoaf", false).text, "hòa");
        assert_eq!(apply_telex("thuys", false).text, "thúy");
        assert_eq!(apply_telex("khoer", false).text, "khỏe");
        assert_eq!(apply_telex("hoaf", true).text, "hoà");
        assert_eq!(apply_telex("thuys", true).text, "thuý");
        assert_eq!(apply_telex("khoer", true).text, "khoẻ");

        assert_eq!(apply_telex("quar", false).text, "quả");
        assert_eq!(apply_telex("quas", false).text, "quá");
        assert_eq!(apply_telex("quaanf", false).text, "quần");
        assert_eq!(apply_telex("giaf", false).text, "già");
        assert_eq!(apply_telex("gif", false).text, "gì");
        assert_eq!(apply_telex("giowif", false).text, "giời");
        assert_eq!(apply_telex("gioif", false).text, "giòi");
    }

    #[test]
    fn capitalization_and_double_key_undo() {
        assert_eq!(apply_telex("Truongwf", false).text, "Trường");
        assert_eq!(apply_telex("TRUONGWF", false).text, "TRƯỜNG");
        assert_eq!(apply_telex("DDuocwj", false).text, "Được");
        assert_eq!(apply_telex("DDUOCWJ", false).text, "ĐƯỢC");

        assert_eq!(apply_telex("aaa", false).text, "aa");
        assert_eq!(apply_telex("eee", false).text, "ee");
        assert_eq!(apply_telex("ooo", false).text, "oo");
        assert_eq!(apply_telex("ddd", false).text, "dd");
        assert_eq!(apply_telex("www", false).text, "ww");
        assert_eq!(apply_telex("ass", false).text, "as");
        assert_eq!(apply_telex("caff", false).text, "caf");
        assert_eq!(apply_telex("aww", false).text, "aw");
        assert_eq!(apply_telex("lamfz", false).text, "lam");
    }

    #[test]
    fn english_words_do_not_double_circumflex_or_stroke_d_across_barriers() {
        for word in ["even", "evet", "level", "seven", "eleven", "tege"] {
            assert_eq!(apply_telex(word, false).text, word, "word={word}");
        }
        // Even with non-coda letters + tone keys, circumflex/stroke-d never trigger across barriers.
        for word in [
            "everyone",
            "everything",
            "together",
            "component",
            "developer",
            "decide",
            "download",
            "dashboard",
        ] {
            let out = apply_telex(word, false).text;
            assert!(
                !out.contains('â') && !out.contains('ê') && !out.contains('ô') && !out.contains('đ'),
                "word={word}, out={out}"
            );
        }
        assert!(!apply_telex("deleted", false).text.contains('đ'));

        // Vietnamese free-order Telex across codas/vowels must still work.
        assert_eq!(apply_telex("tieengs", false).text, "tiếng");
        assert_eq!(apply_telex("tiengse", false).text, "tiếng");
        assert_eq!(apply_telex("ddieemr", false).text, "điểm");
        assert_eq!(apply_telex("diemd", false).text, "điem");
        assert_eq!(apply_telex("duongwd", false).text, "đương");
        assert_eq!(apply_telex("caua", false).text, "câu");
        assert_eq!(apply_telex("caya", false).text, "cây");
        assert_eq!(apply_telex("toio", false).text, "tôi");
    }

    #[test]
    fn vni_typing_and_double_digit_undo_cases() {
        let vni = |raw: &str| {
            apply_telex_with_options(
                raw,
                TelexOptions {
                    modern_orthography: false,
                    w_to_u_horn: true,
                    input_method: InputMethod::Vni,
                },
            )
            .text
        };

        assert_eq!(vni("vie6t5"), "việt");
        assert_eq!(vni("truong72"), "trường");
        assert_eq!(vni("d9uoc75"), "được");
        assert_eq!(vni("hoa8c5"), "hoặc");
        assert_eq!(vni("tie6ng1"), "tiếng");
        assert_eq!(vni("nguoi72"), "người");
        assert_eq!(vni("sua73"), "sửa");
        assert_eq!(vni("D9UOC75"), "ĐƯỢC");
        assert_eq!(vni("a11"), "a1");
        assert_eq!(vni("a66"), "a6");
        assert_eq!(vni("u77"), "u7");
        assert_eq!(vni("a88"), "a8");
        assert_eq!(vni("d99"), "d9");
        assert_eq!(vni("123456"), "123456");
    }
}
