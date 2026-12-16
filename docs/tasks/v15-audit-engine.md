# Read-Only Engine & Config Audit — VietRustIME v1.5

Perform a strict **READ-ONLY** audit of `crates/viet-engine/src/` and `crates/viet-config/src/`. Do NOT modify any files.

## Checklist to verify
1. **Free-order Telex (`telex.rs`)**:
   - Check `d -> đ` (`daayd -> đây`, `ddd -> dd`), `aa/ee/oo` free-order (`ddaya -> đây`, `daysa -> dấy`, `ddiemer -> điểm`, `ziecej -> ziệc`, `tiengse -> tiếng`, `toio -> tôi`, `vietej -> việt`, `khongo -> không`), triphthong `oeo` preservation (`ngoefo -> ngoèo`, `khoefo -> khoèo`), and `w_to_u_horn` toggle (`w -> ư` vs `w -> w`).
   - Hunt for any valid Vietnamese syllable or English/IT word broken by the new `d` or circumflex scan!
2. **Phonology & Teencode (`phonology.rs`)**:
   - Verify `allow_teencode` (`z`/`dz` onsets, `k` coda with stop-tone rule, `(O, Y)` diphthong, expanded abbreviations) cannot cause ordinary English words (`zero`, `zone`, `zoom`, `zip`, `dev`, `dock`) to misclassify as valid Vietnamese!
3. **Typo repair (`typo.rs`) & Shield (`shield.rs`) & Engine (`lib.rs`)**:
   - Verify `try_upgrade_ie_circumflex` (`ddiemr -> điểm`, `tiengs -> tiếng`, `vietj -> việt`, `nhieuf -> nhiều`) does NOT corrupt English words (`client`, `friend`, `quiet`, `diet`, `field`, `view`, `piece`, `brief`, `chief`).
   - Verify `as -> á` works in Vietnamese prose, while `"list of servers as backup"` stays English.
   - Verify mistyped Vietnamese (`nhuingw`, `truwong`, `quas`, etc.) never falsely flips `mode` to `LangMode::En`.
   - Verify Method A Backspace (`process_backspace` on empty `raw` returns `PassThrough` and never rewrites previous committed words).
4. **Config (`viet-config/src/lib.rs`)**:
   - Verify `w_to_u_horn` defaults to `true`, parses/serializes cleanly, and stays backward-compatible with older `config.toml` lacking `w_to_u_horn`.
5. Run `. scripts/env.ps1; cargo test -p viet-engine -p viet-config --release` and report exact output.

Return standard 9-field handoff JSON (`STATUS`, `SUMMARY`, `FACTS`, `EVIDENCE`, `RESULT`, `ARTIFACTS`, `RISKS`, `UNCERTAINTIES`, `NEXT_ACTION_IF_FAILED`).
