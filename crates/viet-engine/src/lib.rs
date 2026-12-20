#![forbid(unsafe_code)]

//! Core Vietnamese Telex processing engine for VietRustIME.
//!
//! Features:
//! - Free-order Telex (Telex-only, no VNI)
//! - Mức 2 fast-typing final digraph transposition repair (`gn`/`hn`/`hc`)
//! - Strict Vietnamese phonology validation
//! - IT/Code Shield (protects identifiers, paths, URLs, CLI/infra keywords)
//! - Context-aware EN ↔ VI auto-switching with 5s manual pause and instant Backspace Undo
//! - Custom macro expansion

pub mod bigram;
pub mod cf_html;
pub mod fst_dict;
pub mod phonology;
pub mod predict;
pub mod proofread;
pub mod shield;
pub mod telex;
pub mod typo;

use std::collections::{BTreeMap, BTreeSet};

use bigram::{disambiguate_bilingual, retroactive_bilingual_pair, BilingualDecision};
use fst_dict::is_fst_english_word;
use phonology::{has_vietnamese_diacritic, is_teencode_word, is_valid_vietnamese};
use shield::{
    has_english_cluster, has_post_vowel_non_vi_consonant, is_ambiguous_short_word,
    is_en_mode_protected_word, is_english_context_function_word, is_it_keyword,
    is_it_structural_char, is_known_english_word, is_structural_it_token,
};
pub use telex::{apply_telex_with_options, reconstruct_telex_from_unicode, InputMethod, TelexOptions};
use typo::repair_fast_typo_with_method;

pub fn engine_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LangMode {
    Vi,
    En,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineConfig {
    pub enabled: bool,
    pub input_method: InputMethod,
    /// `false` = old style (`hòa, thúy`), `true` = new style (`hoà, thuý`).
    pub modern_orthography: bool,
    pub spell_check: bool,
    pub restore_on_invalid: bool,
    pub auto_switch: bool,
    pub typo_repair: bool,
    pub teencode: bool,
    pub w_to_u_horn: bool,
    pub smart_predict: bool,
    pub pause_auto_secs: u64,
    pub macros: BTreeMap<String, String>,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            input_method: InputMethod::Telex,
            modern_orthography: false,
            spell_check: true,
            restore_on_invalid: true,
            auto_switch: true,
            typo_repair: true,
            teencode: true,
            w_to_u_horn: true,
            smart_predict: false,
            pause_auto_secs: 5,
            macros: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommitReason {
    Normal,
    AutoSwitchToEn,
    AutoSwitchToVi,
    TypoRepaired,
    RestoredInvalid,
    ItShield,
    MacroExpanded,
    ManualEscape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WordState {
    Empty,
    ComposingVi,
    RawPassThrough,
    ItProtected,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyAction {
    /// Let host app handle the key normally (used when disabled, or boundary on empty buffer).
    PassThrough,
    /// Replace active composition with `text` (`raw` is the raw typed ASCII sequence).
    UpdateComposition {
        text: String,
        raw: String,
        state: WordState,
    },
    /// Commit final word (with trailing `boundary` char appended if `boundary` was `Some(c)`).
    Commit {
        text: String,
        switch_mode: Option<LangMode>,
        reason: CommitReason,
    },
    /// Undo the immediately preceding auto-switch / typo repair / macro expansion on Backspace.
    UndoLast {
        replace_len_utf16: usize,
        replacement: String,
        restored_mode: Option<LangMode>,
    },
}

pub struct TelexEngine {
    config: EngineConfig,
    mode: LangMode,
    pause_until_ms: u64,
    raw: String,
    it_protected: bool,
    consecutive_en_words: u8,
    recent_words: Vec<String>,
    /// Exact cased text of the immediately preceding word if followed by a single space (`' '`),
    /// enabling atomic retroactive 2-word fixes (`đặt biết ` -> `đặc biệt `).
    prev_word_for_pair: Option<String>,
    /// Length in UTF-16 code units of the active composition on screen when committing via `UndoLast`.
    prev_word_sep_len: usize,
    /// Optional external lookback words injected by TSF `ITfRange` or line ring-buffer before a new word.
    lookback_prev1: Option<String>,
    lookback_prev2: Option<String>,
    /// Zero-cloud learned whitelist of user-protected words (`%LOCALAPPDATA%\VNKR\learned_whitelist.toml`).
    learned_whitelist: BTreeSet<String>,
}

impl TelexEngine {
    const MAX_TOKEN_LEN: usize = 256;

    pub fn new(config: EngineConfig) -> Self {
        Self {
            config,
            mode: LangMode::Vi,
            pause_until_ms: 0,
            raw: String::with_capacity(32),
            it_protected: false,
            consecutive_en_words: 0,
            recent_words: Vec::with_capacity(4),
            prev_word_for_pair: None,
            prev_word_sep_len: 0,
            lookback_prev1: None,
            lookback_prev2: None,
            learned_whitelist: BTreeSet::new(),
        }
    }

    pub fn set_learned_whitelist(&mut self, words: BTreeSet<String>) {
        self.learned_whitelist = words;
    }

    pub fn add_learned_word(&mut self, word: &str) {
        let lower = word.trim().to_ascii_lowercase();
        if !lower.is_empty() && lower.len() <= 48 && lower.bytes().all(|b| b.is_ascii_alphabetic()) {
            self.learned_whitelist.insert(lower);
        }
    }

    pub fn is_learned_whitelisted(&self, word_lower: &str) -> bool {
        self.learned_whitelist.contains(word_lower)
    }

    /// Inject 1–2 preceding words read from TSF lookback (`ITfRange`) or internal line ring-buffer.
    pub fn set_lookback_context(&mut self, prev2: Option<&str>, prev1: Option<&str>) {
        self.lookback_prev2 = prev2.map(|s| s.to_lowercase());
        self.lookback_prev1 = prev1.map(|s| s.to_lowercase());
    }

    fn effective_prev_lower(&self) -> Option<&str> {
        self.recent_words
            .last()
            .map(String::as_str)
            .or(self.lookback_prev1.as_deref())
    }

    #[inline]
    fn telex_opts(&self) -> TelexOptions {
        TelexOptions {
            modern_orthography: self.config.modern_orthography,
            w_to_u_horn: self.config.w_to_u_horn,
            input_method: self.config.input_method,
        }
    }

    pub fn config(&self) -> &EngineConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: EngineConfig) {
        self.config = config;
        if !self.config.enabled {
            self.reset();
        }
    }

    pub fn mode(&self) -> LangMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: LangMode) {
        self.mode = mode;
        self.consecutive_en_words = 0;
    }

    pub fn set_manual_mode(&mut self, mode: LangMode, now_ms: u64) {
        self.mode = mode;
        let pause_ms = self.config.pause_auto_secs.saturating_mul(1_000);
        self.pause_until_ms = now_ms.saturating_add(pause_ms);
        self.consecutive_en_words = 0;
    }

    pub fn is_auto_switch_paused(&self, now_ms: u64) -> bool {
        now_ms < self.pause_until_ms
    }

    pub fn has_pending_undo(&self) -> bool {
        false
    }

    pub fn clear_pending_undo(&mut self) {}

    pub fn current_raw(&self) -> &str {
        &self.raw
    }

    pub fn current_text(&self) -> String {
        if self.raw.is_empty() {
            return String::new();
        }
        if self.it_protected || self.mode == LangMode::En {
            return self.raw.clone();
        }
        let lower = self.raw.to_ascii_lowercase();
        let prev_lower = self.effective_prev_lower();
        let decision = disambiguate_bilingual(prev_lower, &lower);
        if decision == BilingualDecision::KeepEnglish
            || self.is_learned_whitelisted(&lower)
            || is_it_keyword(&lower)
            || (decision != BilingualDecision::ForceVietnamese
                && is_known_english_word(&lower)
                && !is_ambiguous_short_word(&lower))
            || has_post_vowel_non_vi_consonant(&lower, self.config.teencode)
        {
            return self.raw.clone();
        }
        apply_telex_with_options(&self.raw, self.telex_opts()).text
    }

    pub fn reset(&mut self) {
        self.raw.clear();
        self.it_protected = false;
        self.consecutive_en_words = 0;
        self.recent_words.clear();
        self.prev_word_for_pair = None;
        self.prev_word_sep_len = 0;
        self.lookback_prev1 = None;
        self.lookback_prev2 = None;
    }

    pub fn process_char(&mut self, ch: char, now_ms: u64) -> KeyAction {
        if !self.config.enabled {
            return KeyAction::PassThrough;
        }

        // Handle non-ASCII / control characters safely.
        if ch.is_control() {
            if matches!(ch, '\n' | '\r' | '\t') {
                return self.commit_boundary(Some(ch), now_ms);
            }
            if !self.raw.is_empty() {
                let act = self.commit_boundary(None, now_ms);
                return act;
            }
            return KeyAction::PassThrough;
        }

        if !ch.is_ascii() {
            if !self.raw.is_empty() {
                return self.commit_boundary(Some(ch), now_ms);
            }
            return KeyAction::PassThrough;
        }

        // Token continuation vs boundary check:
        let vni_digit_cont = self.config.input_method == InputMethod::Vni
            && self.mode == LangMode::Vi
            && !self.it_protected
            && ch.is_ascii_digit()
            && self.raw.chars().next().is_some_and(|c| c.is_ascii_alphabetic());
        if ch.is_ascii_alphabetic() || vni_digit_cont {
            if self.raw.len() >= Self::MAX_TOKEN_LEN {
                self.it_protected = true;
            }
            self.raw.push(ch);
            return self.build_update_action();
        }

        if self.can_continue_it_token(ch) {
            if self.raw.len() >= Self::MAX_TOKEN_LEN {
                self.it_protected = true;
            }
            self.raw.push(ch);
            self.it_protected = true;
            return KeyAction::UpdateComposition {
                text: self.raw.clone(),
                raw: self.raw.clone(),
                state: WordState::ItProtected,
            };
        }

        // Standalone leading IT char (digits, paths, flags like `--raw`, dotfiles like `.env`, `$var`, `#def`, `_id`, inline code `` `id` ``)
        if self.raw.is_empty()
            && (ch.is_ascii_digit()
                || matches!(ch, '/' | '\\' | '~' | '@' | '-' | '.' | '_' | '$' | '#' | '`'))
        {
            self.raw.push(ch);
            self.it_protected = true;
            return KeyAction::UpdateComposition {
                text: self.raw.clone(),
                raw: self.raw.clone(),
                state: WordState::ItProtected,
            };
        }

        // Word boundary character
        self.commit_boundary(Some(ch), now_ms)
    }

    pub fn process_backspace(&mut self) -> KeyAction {
        if !self.config.enabled {
            return KeyAction::PassThrough;
        }

        if self.raw.is_empty() {
            // Method A (UniKey/EVKey standard): once a word is committed, Backspace only deletes normal chars.
            self.consecutive_en_words = 0;
            self.prev_word_for_pair = None;
            self.prev_word_sep_len = 0;
            return KeyAction::PassThrough;
        }

        self.raw.pop();
        if self.raw.is_empty() {
            self.it_protected = false;
            return KeyAction::UpdateComposition {
                text: String::new(),
                raw: String::new(),
                state: WordState::Empty,
            };
        }
        self.it_protected = is_structural_it_for_method(&self.raw, self.config.input_method)
            || self.raw.chars().all(|c| !c.is_ascii_alphabetic());
        self.build_update_action()
    }

    /// Re-hydrate an already committed Vietnamese word immediately before the caret when the user
    /// moves back / deletes a trailing space and presses a Telex modifier or tone key (`sữa` + `r` -> `sửa`).
    pub fn try_recompose_word(&mut self, left_word: &str, ch: char) -> Option<KeyAction> {
        if !self.config.enabled || self.mode != LangMode::Vi || !self.raw.is_empty() {
            return None;
        }
        let lower_ch = ch.to_ascii_lowercase();
        let valid_recompose_key = match self.config.input_method {
            InputMethod::Telex => matches!(
                lower_ch,
                's' | 'f' | 'r' | 'x' | 'j' | 'z' | 'w' | 'a' | 'e' | 'o' | 'd'
            ),
            InputMethod::Vni => ch.is_ascii_digit(),
        };
        if !valid_recompose_key {
            return None;
        }
        if left_word.is_empty() || left_word.chars().count() > 12 {
            return None;
        }
        if !left_word.chars().all(|c| c.is_alphabetic()) {
            return None;
        }

        let left_lower = left_word.to_lowercase();
        if is_known_english_word(&left_lower)
            || is_it_keyword(&left_lower)
            || has_english_cluster(&left_lower)
        {
            return None;
        }

        let base_raw = reconstruct_telex_from_unicode(left_word, self.telex_opts())?;
        let mut next_raw = String::with_capacity(base_raw.len() + 1);
        next_raw.push_str(&base_raw);
        next_raw.push(ch);

        let out = apply_telex_with_options(&next_raw, self.telex_opts());
        let mut unchanged = String::with_capacity(left_word.len() + 1);
        unchanged.push_str(left_word);
        unchanged.push(ch);
        if out.text == unchanged {
            return None;
        }

        if (self.config.input_method == InputMethod::Telex && lower_ch != 'z'
            || self.config.input_method == InputMethod::Vni && lower_ch != '0')
            && !is_valid_vietnamese(&out.text, self.config.teencode)
        {
            return None;
        }

        self.raw = next_raw;
        self.it_protected = false;
        self.consecutive_en_words = 0;
        Some(KeyAction::UpdateComposition {
            text: out.text,
            raw: self.raw.clone(),
            state: WordState::ComposingVi,
        })
    }

    pub fn escape_restore(&mut self) -> KeyAction {
        if self.raw.is_empty() {
            return KeyAction::PassThrough;
        }
        let raw = std::mem::take(&mut self.raw);
        self.it_protected = false;
        self.consecutive_en_words = 0;
        KeyAction::Commit {
            text: raw,
            switch_mode: None,
            reason: CommitReason::ManualEscape,
        }
    }

    pub fn commit_boundary(&mut self, boundary: Option<char>, now_ms: u64) -> KeyAction {
        if self.raw.is_empty() {
            return KeyAction::PassThrough;
        }

        let raw = std::mem::take(&mut self.raw);
        let was_it_protected = std::mem::replace(&mut self.it_protected, false);
        let paused = self.is_auto_switch_paused(now_ms);
        let lower = raw.to_ascii_lowercase();

        let active_comp_utf16 = if was_it_protected || self.mode == LangMode::En {
            raw.encode_utf16().count()
        } else {
            let lower_tmp = raw.to_ascii_lowercase();
            if is_it_keyword(&lower_tmp)
                || (is_known_english_word(&lower_tmp) && !is_ambiguous_short_word(&lower_tmp))
                || has_post_vowel_non_vi_consonant(&lower_tmp, self.config.teencode)
            {
                raw.encode_utf16().count()
            } else {
                apply_telex_with_options(&raw, self.telex_opts())
                    .text
                    .encode_utf16()
                    .count()
            }
        };

        // 1. Check Macros first (including keys with digits, `_`, `-`, `.`, or camelCase)
        if let Some(mut text) = self.lookup_macro(&raw, &lower).cloned() {
            self.consecutive_en_words = 0;
            self.prev_word_for_pair = None;
            self.prev_word_sep_len = 0;
            if let Some(b) = boundary {
                text.push(b);
            }
            return KeyAction::Commit {
                text,
                switch_mode: None,
                reason: CommitReason::MacroExpanded,
            };
        }

        // 2. Structural IT/Code Shield, built-in IT keyword, learned whitelist, or bilingual KeepEnglish
        let prev_lower_owned = self.effective_prev_lower().map(str::to_string);
        let bilingual_decision = disambiguate_bilingual(prev_lower_owned.as_deref(), &lower);
        let force_en_by_shield = was_it_protected
            || is_structural_it_for_method(&raw, self.config.input_method)
            || self.is_learned_whitelisted(&lower)
            || (bilingual_decision != BilingualDecision::ForceVietnamese && is_it_keyword(&lower))
            || bilingual_decision == BilingualDecision::KeepEnglish;

        if force_en_by_shield {
            let mut switch_mode = None;
            if (is_it_keyword(&lower) || bilingual_decision == BilingualDecision::KeepEnglish)
                && self.mode == LangMode::Vi
            {
                self.consecutive_en_words = self.consecutive_en_words.saturating_add(1);
                if self.config.auto_switch && !paused && self.consecutive_en_words >= 2 {
                    switch_mode = Some(LangMode::En);
                    self.mode = LangMode::En;
                }
            } else {
                self.consecutive_en_words = 0;
            }

            // Retroactive bilingual pair fix when word 2 is an IT keyword (e.g. `bú` + `ram ` -> `bus ram `).
            if self.mode == LangMode::Vi && self.prev_word_sep_len == 1 {
                if let Some(prev) = self.prev_word_for_pair.clone() {
                    if let Some(fixed_prev_ascii) = retroactive_bilingual_pair(&prev, &lower) {
                        let fp = predict::apply_case_pattern(&prev, fixed_prev_ascii);
                        let replace_len_utf16 =
                            prev.encode_utf16().count() + 1 + active_comp_utf16;
                        let mut replacement =
                            String::with_capacity(fp.len() + 1 + raw.len() + 4);
                        replacement.push_str(&fp);
                        replacement.push(' ');
                        replacement.push_str(&raw);
                        if let Some(b) = boundary {
                            replacement.push(b);
                        }
                        if boundary == Some(' ') {
                            if self.recent_words.len() >= 4 {
                                self.recent_words.remove(0);
                            }
                            self.recent_words.push(lower.clone());
                            self.lookback_prev2 = self.lookback_prev1.take();
                            self.lookback_prev1 = Some(lower);
                        } else {
                            self.recent_words.clear();
                            self.lookback_prev1 = None;
                            self.lookback_prev2 = None;
                        }
                        self.prev_word_for_pair = None;
                        self.prev_word_sep_len = 0;
                        return KeyAction::UndoLast {
                            replace_len_utf16,
                            replacement,
                            restored_mode: switch_mode,
                        };
                    }
                }
            }

            if !matches!(boundary, Some('.' | '!' | '?' | ';' | ':' | '\n' | '\r'))
                && boundary.is_some()
                && raw.bytes().all(|b| b.is_ascii_alphabetic())
            {
                if self.recent_words.len() >= 4 {
                    self.recent_words.remove(0);
                }
                self.recent_words.push(lower.clone());
                self.lookback_prev2 = self.lookback_prev1.take();
                self.lookback_prev1 = Some(lower);
            } else {
                self.recent_words.clear();
                self.lookback_prev1 = None;
                self.lookback_prev2 = None;
            }
            self.prev_word_for_pair = None;
            self.prev_word_sep_len = 0;
            let mut text = raw;
            if let Some(b) = boundary {
                text.push(b);
            }
            return KeyAction::Commit {
                text,
                switch_mode,
                reason: CommitReason::ItShield,
            };
        }

        // 3. Mode-specific evaluation
        let (final_word, switch_mode, reason, next_en_streak) = match self.mode {
            LangMode::Vi => self.evaluate_vi_commit(&raw, &lower, paused),
            LangMode::En => self.evaluate_en_commit(&raw, &lower, paused),
        };
        self.consecutive_en_words = next_en_streak;

        if let Some(new_mode) = switch_mode {
            self.mode = new_mode;
            self.consecutive_en_words = 0;
        }

        // 4. Retroactive 2-word bilingual / Vietnamese context repair
        // (`bú ram ` -> `bus ram `, `đặt biết ` -> `đặc biệt `, `bửa nay ` -> `bữa nay `, `sữa lỗi ` -> `sửa lỗi `).
        let retro_pair = if self.mode == LangMode::Vi
            && switch_mode.is_none()
            && self.prev_word_sep_len == 1
        {
            self.prev_word_for_pair.as_deref().and_then(|prev| {
                if let Some(fixed_prev_ascii) = retroactive_bilingual_pair(prev, &final_word.to_lowercase()) {
                    let fp = predict::apply_case_pattern(prev, fixed_prev_ascii);
                    return Some((prev.to_string(), fp, final_word.clone()));
                }
                if self.config.smart_predict {
                    predict::predict_vi_context_pair(prev, &final_word, self.config.modern_orthography)
                        .map(|(fp, fc)| (prev.to_string(), fp, fc))
                } else {
                    None
                }
            })
        } else {
            None
        };

        if let Some((orig_prev, fixed_prev, fixed_cur)) = retro_pair {
            let replace_len_utf16 = orig_prev.encode_utf16().count() + 1 + active_comp_utf16;
            let mut replacement = String::with_capacity(fixed_prev.len() + 1 + fixed_cur.len() + 4);
            replacement.push_str(&fixed_prev);
            replacement.push(' ');
            replacement.push_str(&fixed_cur);
            if let Some(b) = boundary {
                replacement.push(b);
            }

            let sentence_end = matches!(boundary, Some('.' | '!' | '?' | ';' | ':' | '\n' | '\r'));
            if sentence_end || boundary.is_none() {
                self.recent_words.clear();
                self.prev_word_for_pair = None;
                self.prev_word_sep_len = 0;
            } else {
                if self.recent_words.len() >= 4 {
                    self.recent_words.remove(0);
                }
                self.recent_words.push(fixed_cur.to_lowercase());
                if boundary == Some(' ') {
                    self.prev_word_for_pair = Some(fixed_cur);
                    self.prev_word_sep_len = 1;
                } else {
                    self.prev_word_for_pair = None;
                    self.prev_word_sep_len = 0;
                }
            }

            return KeyAction::UndoLast {
                replace_len_utf16,
                replacement,
                restored_mode: None,
            };
        }

        let sentence_end = matches!(boundary, Some('.' | '!' | '?' | ';' | ':' | '\n' | '\r'));
        if sentence_end || boundary.is_none() {
            self.recent_words.clear();
            self.prev_word_for_pair = None;
            self.prev_word_sep_len = 0;
        } else {
            let trimmed = final_word.trim();
            if !trimmed.is_empty() && trimmed.chars().all(|c| c.is_alphabetic()) {
                if self.recent_words.len() >= 4 {
                    self.recent_words.remove(0);
                }
                self.recent_words.push(trimmed.to_lowercase());
                if boundary == Some(' ') {
                    self.prev_word_for_pair = Some(trimmed.to_string());
                    self.prev_word_sep_len = 1;
                } else {
                    self.prev_word_for_pair = None;
                    self.prev_word_sep_len = 0;
                }
            } else {
                self.recent_words.clear();
                self.prev_word_for_pair = None;
                self.prev_word_sep_len = 0;
            }
        }

        let mut text = final_word;
        if let Some(b) = boundary {
            text.push(b);
        }

        KeyAction::Commit {
            text,
            switch_mode,
            reason,
        }
    }

    fn can_continue_it_token(&self, ch: char) -> bool {
        if self.raw.is_empty() {
            return false;
        }
        if ch.is_ascii_digit() {
            return true;
        }
        if matches!(ch, '-' | '.' | ':') {
            // `-`, `.`, or `:` acts as a boundary when the token is ALREADY a valid Vietnamese word
            // with diacritic (e.g., `học-sinh`, `Việt-Nam`, `trường.`, `ví dụ:`), while continuing
            // IT/kebab/domain tokens (`kebab-case`, `obj.dir`, `config.toml`, `raw.txt`, `core.rs`, `var:`).
            if self.it_protected || self.mode == LangMode::En {
                return true;
            }
            let lower = self.raw.to_ascii_lowercase();
            if is_it_keyword(&lower) || is_known_english_word(&lower) {
                return true;
            }
            let telex = apply_telex_with_options(&self.raw, self.telex_opts());
            return !(has_vietnamese_diacritic(&telex.text)
                && is_valid_vietnamese(&telex.text, self.config.teencode));
        }
        is_it_structural_char(ch)
    }

    fn build_update_action(&mut self) -> KeyAction {
        if self.it_protected || is_structural_it_for_method(&self.raw, self.config.input_method) {
            self.it_protected = true;
            return KeyAction::UpdateComposition {
                text: self.raw.clone(),
                raw: self.raw.clone(),
                state: WordState::ItProtected,
            };
        }

        if self.mode == LangMode::En {
            return KeyAction::UpdateComposition {
                text: self.raw.clone(),
                raw: self.raw.clone(),
                state: WordState::RawPassThrough,
            };
        }

        let lower = self.raw.to_ascii_lowercase();
        let prev_lower = self.effective_prev_lower();
        let decision = disambiguate_bilingual(prev_lower, &lower);
        if decision == BilingualDecision::KeepEnglish
            || self.is_learned_whitelisted(&lower)
            || (decision != BilingualDecision::ForceVietnamese && is_it_keyword(&lower))
        {
            return KeyAction::UpdateComposition {
                text: self.raw.clone(),
                raw: self.raw.clone(),
                state: WordState::ItProtected,
            };
        }

        if (decision != BilingualDecision::ForceVietnamese
            && is_known_english_word(&lower)
            && !is_ambiguous_short_word(&lower))
            || has_post_vowel_non_vi_consonant(&lower, self.config.teencode)
        {
            return KeyAction::UpdateComposition {
                text: self.raw.clone(),
                raw: self.raw.clone(),
                state: WordState::RawPassThrough,
            };
        }

        let out = apply_telex_with_options(&self.raw, self.telex_opts());
        KeyAction::UpdateComposition {
            text: out.text,
            raw: self.raw.clone(),
            state: WordState::ComposingVi,
        }
    }

    fn lookup_macro(&self, raw: &str, lower: &str) -> Option<&String> {
        self.config
            .macros
            .get(raw)
            .or_else(|| self.config.macros.get(lower))
    }

    fn evaluate_vi_commit(
        &self,
        raw: &str,
        lower: &str,
        paused: bool,
    ) -> (String, Option<LangMode>, CommitReason, u8) {
        // Continuation of an active English phrase (after >= 1 genuine English/IT word):
        // keep connector words (`is`, `of`, `as`, `or`, `in`, `to`, ...) as English and switch cleanly!
        if self.config.auto_switch
            && !paused
            && self.consecutive_en_words >= 1
            && is_english_context_function_word(lower)
        {
            return (
                raw.to_string(),
                Some(LangMode::En),
                CommitReason::AutoSwitchToEn,
                0,
            );
        }

        let prev_lower = self.effective_prev_lower();
        let bilingual = disambiguate_bilingual(prev_lower, lower);

        // Safety Invariant 1: Known unambiguous English word in Vi mode ALWAYS stays English
        // (even when auto_switch is off or paused), unless ForceVietnamese bigram overrides.
        if bilingual != BilingualDecision::ForceVietnamese
            && !is_ambiguous_short_word(lower)
            && (is_known_english_word(lower)
                || (is_fst_english_word(lower)
                    && self.consecutive_en_words >= 1
                    && bilingual == BilingualDecision::KeepEnglish))
        {
            if self.config.auto_switch && !paused {
                let next_streak = self.consecutive_en_words.saturating_add(1);
                let switch = if next_streak >= 2 {
                    Some(LangMode::En)
                } else {
                    None
                };
                let reason = if switch.is_some() {
                    CommitReason::AutoSwitchToEn
                } else {
                    CommitReason::Normal
                };
                return (raw.to_string(), switch, reason, next_streak);
            }
            return (raw.to_string(), None, CommitReason::Normal, 0);
        }

        let telex = apply_telex_with_options(raw, self.telex_opts());

        // Teencode check (`zui`, `zẻ`, `zậy`, `ziệc`, `dzô`, `đc`, `k`, `ko`, ...)
        if self.config.teencode && is_teencode_word(&telex.text.to_lowercase()) {
            return (telex.text, None, CommitReason::Normal, 0);
        }

        // Valid Vietnamese syllable?
        if is_valid_vietnamese(&telex.text, self.config.teencode) {
            if self.config.smart_predict {
                if let Some(predicted) = predict::predict_vi_context_word(
                    self.recent_words.last().map(String::as_str),
                    &telex.text,
                    self.config.modern_orthography,
                ) {
                    return (predicted, None, CommitReason::TypoRepaired, 0);
                }
                if let Some(predicted) =
                    predict::predict_vi_nonword_typo(&telex.text, self.config.modern_orthography)
                {
                    return (predicted, None, CommitReason::TypoRepaired, 0);
                }
            }
            return (telex.text, None, CommitReason::Normal, 0);
        }

        // Preserve genuine ASCII Telex double/triple-key escapes (`aaa`->`aa`, `caff`->`caf`, `www`->`ww`, `ass`->`as`),
        // unless it matches an English word/cluster, carries a broken Vietnamese diacritic (`raaast`->`raát`),
        // or forms a mid-word triple vowel inside a longer syllable (`khooong`->`không`).
        let has_mid_word_triple = raw.len() >= 5
            && (lower.contains("aaa") || lower.contains("eee") || lower.contains("ooo"));
        if telex.escaped
            && !has_vietnamese_diacritic(&telex.text)
            && !has_mid_word_triple
            && !is_known_english_word(lower)
            && !has_english_cluster(lower)
        {
            return (telex.text, None, CommitReason::Normal, 0);
        }

        // Mức 2 fast-typing typo transposition & missing-circumflex repair
        if self.config.typo_repair {
            if let Some(repaired) = repair_fast_typo_with_method(
                raw,
                &telex.text,
                self.config.modern_orthography,
                self.config.teencode,
                self.config.input_method,
            ) {
                return (repaired, None, CommitReason::TypoRepaired, 0);
            }
        }

        // Safety Invariant 1: Never delete/mutate known English/IT words or protected chat abbreviations.
        if self.config.smart_predict
            && !is_known_english_word(lower)
            && !is_it_keyword(lower)
            && !predict::is_protected_chat_abbrev(&telex.text.to_lowercase())
        {
            if let Some(predicted) = predict::predict_vi_context_word(
                self.recent_words.last().map(String::as_str),
                &telex.text,
                self.config.modern_orthography,
            ) {
                return (predicted, None, CommitReason::TypoRepaired, 0);
            }
            if let Some(predicted) =
                predict::predict_vi_nonword_typo(&telex.text, self.config.modern_orthography)
            {
                return (predicted, None, CommitReason::TypoRepaired, 0);
            }
            if let Some(predicted) =
                predict::predict_vi_missing_letter(&telex.text, self.config.modern_orthography)
            {
                return (predicted, None, CommitReason::TypoRepaired, 0);
            }
            if let Some(predicted) = predict::predict_en_typo(raw) {
                return (predicted, None, CommitReason::TypoRepaired, 0);
            }
        }

        // Only count as English if it matches an English dictionary word or a real English consonant cluster
        // (NEVER jump to En mode merely because a mistyped Vietnamese word used `f/j/w/z`!)
        if self.config.auto_switch
            && !paused
            && !is_ambiguous_short_word(lower)
            && (is_known_english_word(lower) || has_english_cluster(lower))
        {
            let next_streak = self.consecutive_en_words.saturating_add(1);
            let switch = if next_streak >= 2 {
                Some(LangMode::En)
            } else {
                None
            };
            let reason = if switch.is_some() {
                CommitReason::AutoSwitchToEn
            } else {
                CommitReason::Normal
            };
            return (raw.to_string(), switch, reason, next_streak);
        }

        if self.config.spell_check && self.config.restore_on_invalid && telex.transformed {
            return (raw.to_string(), None, CommitReason::RestoredInvalid, 0);
        }

        (telex.text, None, CommitReason::Normal, 0)
    }

    fn evaluate_en_commit(
        &self,
        raw: &str,
        lower: &str,
        paused: bool,
    ) -> (String, Option<LangMode>, CommitReason, u8) {
        if !self.config.auto_switch || paused || is_ambiguous_short_word(lower) {
            return (raw.to_string(), None, CommitReason::Normal, 0);
        }

        if is_en_mode_protected_word(lower) {
            return (raw.to_string(), None, CommitReason::Normal, 0);
        }

        if self.config.smart_predict && !is_known_english_word(lower) {
            if let Some(predicted) = predict::predict_en_typo(raw) {
                return (predicted, None, CommitReason::TypoRepaired, 0);
            }
        }

        let telex = apply_telex_with_options(raw, self.telex_opts());
        if telex.transformed
            && has_vietnamese_diacritic(&telex.text)
            && is_valid_vietnamese(&telex.text, self.config.teencode)
        {
            return (
                telex.text,
                Some(LangMode::Vi),
                CommitReason::AutoSwitchToVi,
                0,
            );
        }

        if self.config.typo_repair {
            if let Some(repaired) = repair_fast_typo_with_method(
                raw,
                &telex.text,
                self.config.modern_orthography,
                self.config.teencode,
                self.config.input_method,
            ) {
                if has_vietnamese_diacritic(&repaired) {
                    return (
                        repaired,
                        Some(LangMode::Vi),
                        CommitReason::AutoSwitchToVi,
                        0,
                    );
                }
            }
        }

        (raw.to_string(), None, CommitReason::Normal, 0)
    }
}

#[inline]
fn is_structural_it_for_method(raw: &str, method: InputMethod) -> bool {
    if method == InputMethod::Telex {
        return is_structural_it_token(raw);
    }
    if raw.is_empty() {
        return false;
    }
    if raw.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        return true;
    }
    let mut has_lower = false;
    let mut saw_lower_then_upper = false;
    for ch in raw.chars() {
        if is_it_structural_char(ch) || ch == '.' || ch == '-' {
            return true;
        }
        if ch.is_ascii_lowercase() {
            has_lower = true;
        } else if ch.is_ascii_uppercase() && has_lower {
            saw_lower_then_upper = true;
        }
    }
    saw_lower_then_upper
}

#[cfg(test)]
mod tests {
    use super::*;

    fn type_seq(engine: &mut TelexEngine, input: &str, now_ms: u64) -> String {
        let mut doc = String::new();
        let mut comp_len_chars = 0usize;

        for ch in input.chars() {
            match engine.process_char(ch, now_ms) {
                KeyAction::PassThrough => {
                    comp_len_chars = 0;
                    doc.push(ch);
                }
                KeyAction::UpdateComposition { text, .. } => {
                    let keep = doc.chars().count().saturating_sub(comp_len_chars);
                    doc = doc.chars().take(keep).collect();
                    doc.push_str(&text);
                    comp_len_chars = text.chars().count();
                }
                KeyAction::Commit { text, .. } => {
                    let keep = doc.chars().count().saturating_sub(comp_len_chars);
                    doc = doc.chars().take(keep).collect();
                    doc.push_str(&text);
                    comp_len_chars = 0;
                }
                KeyAction::UndoLast {
                    replace_len_utf16,
                    replacement,
                    ..
                } => {
                    let mut utf16_units: Vec<u16> = doc.encode_utf16().collect();
                    let new_len = utf16_units.len().saturating_sub(replace_len_utf16);
                    utf16_units.truncate(new_len);
                    doc = String::from_utf16_lossy(&utf16_units);
                    doc.push_str(&replacement);
                    comp_len_chars = 0;
                }
            }
        }
        doc
    }

    #[test]
    fn smoke_version() {
        assert!(!engine_version().is_empty());
    }

    #[test]
    fn mixed_infra_sentence_and_autoswitch() {
        let mut eng = TelexEngine::new(EngineConfig::default());
        assert_eq!(
            type_seq(&mut eng, "check laij server proxmox giups minhf vowis ", 100),
            "check lại server proxmox giúp mình với "
        );

        let mut eng2 = TelexEngine::new(EngineConfig::default());
        assert_eq!(
            type_seq(&mut eng2, "this makes sense ", 100),
            "this makes sense "
        );
        assert_eq!(eng2.mode(), LangMode::En);
        assert_eq!(type_seq(&mut eng2, "xin chafo ", 200), "xin chào ");
        assert_eq!(eng2.mode(), LangMode::Vi);
    }

    #[test]
    fn backspace_and_manual_pause_work() {
        let mut eng = TelexEngine::new(EngineConfig::default());
        assert_eq!(type_seq(&mut eng, "this makes ", 100), "this makes ");
        assert_eq!(eng.mode(), LangMode::En);

        // Method A: Backspace after Space passes through (does not rewrite prior word).
        assert_eq!(eng.process_backspace(), KeyAction::PassThrough);
        assert_eq!(eng.mode(), LangMode::En);

        eng.set_manual_mode(LangMode::Vi, 1_000);
        assert!(eng.is_auto_switch_paused(4_000));
        assert!(!eng.is_auto_switch_paused(6_000));
    }

    #[test]
    fn macro_expansion_and_escape_work() {
        let mut cfg = EngineConfig::default();
        cfg.macros.insert("vn".to_string(), "Việt Nam".to_string());
        let mut eng = TelexEngine::new(cfg);

        assert_eq!(type_seq(&mut eng, "vn ", 100), "Việt Nam ");
        assert_eq!(eng.process_backspace(), KeyAction::PassThrough);

        // Esc mid-word restores raw ASCII cleanly.
        assert_eq!(type_seq(&mut eng, "truongwf", 200), "trường");
        assert_eq!(
            eng.escape_restore(),
            KeyAction::Commit {
                text: "truongwf".to_string(),
                switch_mode: None,
                reason: CommitReason::ManualEscape,
            }
        );
    }

    #[test]
    fn recompose_committed_word_changes_tone_cleanly() {
        let mut eng = TelexEngine::new(EngineConfig::default());

        assert_eq!(
            eng.try_recompose_word("sữa", 'r'),
            Some(KeyAction::UpdateComposition {
                text: "sửa".to_string(),
                raw: "suwaxr".to_string(),
                state: WordState::ComposingVi,
            })
        );
        // Subsequent edits continue inside the active composition seamlessly
        assert_eq!(
            eng.process_char('s', 100),
            KeyAction::UpdateComposition {
                text: "sứa".to_string(),
                raw: "suwaxrs".to_string(),
                state: WordState::ComposingVi,
            }
        );
        assert_eq!(
            eng.process_char('z', 110),
            KeyAction::UpdateComposition {
                text: "sưa".to_string(),
                raw: "suwaxrsz".to_string(),
                state: WordState::ComposingVi,
            }
        );
        assert_eq!(
            eng.process_char(' ', 120),
            KeyAction::Commit {
                text: "sưa ".to_string(),
                switch_mode: None,
                reason: CommitReason::Normal,
            }
        );

        assert_eq!(
            eng.try_recompose_word("trường", 's'),
            Some(KeyAction::UpdateComposition {
                text: "trướng".to_string(),
                raw: "truowngfs".to_string(),
                state: WordState::ComposingVi,
            })
        );
        eng.reset();

        assert_eq!(
            eng.try_recompose_word("công", 'f'),
            Some(KeyAction::UpdateComposition {
                text: "cồng".to_string(),
                raw: "coongf".to_string(),
                state: WordState::ComposingVi,
            })
        );
        eng.reset();

        assert_eq!(
            eng.try_recompose_word("đẹp", 's'),
            Some(KeyAction::UpdateComposition {
                text: "đép".to_string(),
                raw: "ddepjs".to_string(),
                state: WordState::ComposingVi,
            })
        );
        eng.reset();

        assert_eq!(
            eng.try_recompose_word("sữa", 'z'),
            Some(KeyAction::UpdateComposition {
                text: "sưa".to_string(),
                raw: "suwaxz".to_string(),
                state: WordState::ComposingVi,
            })
        );
        eng.reset();

        assert_eq!(
            eng.try_recompose_word("sua", 'w'),
            Some(KeyAction::UpdateComposition {
                text: "sưa".to_string(),
                raw: "suaw".to_string(),
                state: WordState::ComposingVi,
            })
        );
        eng.reset();

        // English words and non-modifier keys must never recompose
        assert_eq!(eng.try_recompose_word("hello", 's'), None);
        assert_eq!(eng.try_recompose_word("use", 's'), None);
        assert_eq!(eng.try_recompose_word("sữa", 't'), None);
    }
}
