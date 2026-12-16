# Task: Deep Adversarial Audit of Vietnamese Phonology, Free-Order Telex & Fast-Typing Typo Repair

## Context & Strict Rules
- Repository root: `D:\AI\Antigravity\workspaces\VietRustIME`
- **READ-ONLY AUDIT:** Do NOT call `write_file` or `edit_file` (print mode rejects writes). You MAY use `read_file` and `powershell` (strictly for read-only `cargo test` / inspection).
- Toolchain in PowerShell if running checks: `. D:\AI\Antigravity\workspaces\VietRustIME\scripts\env.ps1`

## What to Audit
Inspect thoroughly:
- `crates/viet-engine/src/phonology.rs`
- `crates/viet-engine/src/telex.rs`
- `crates/viet-engine/src/typo.rs`
Compare against `docs/references/gonhanh-data-constants.rs`, `docs/references/gonhanh-engine-validation.rs`, `docs/references/gonhanh-engine-transform.rs`, and `docs/references/bamboo-bamboo.go`.

Hunt specifically for:
1. **Valid Vietnamese syllables wrongly rejected by `phonology.rs`:**
   - Test mentally and trace `parse_syllable` + `is_valid_rhyme` + `is_valid_orthography` for every tricky pattern:
     - `qu-` words (`quốc`, `quần`, `quỳnh`, `quýnh`, `quỵch`, `quên`, `quẹt`, `quả`, `quá`, `quơ`, `quặng`, `quanh`, `quẩn`, `quất`, `quít`/`quýt`)
     - `gi-` words (`gì`, `gìn`, `giữ`, `giũ`, `giết`, `giêng`, `giếng`, `giời`, `giòi`, `giường`, `giàu`, `giả`, `giặc`, `giặt`, `giọt`, `giọng`, `giống`, `giúp`, `giải`, `giấy`)
     - Complex diphthongs/triphthongs (`khuỷu`, `khuâng`, `thuở`, `huơ`, `hoặc`, `xoắn`, `ngoặc`, `tuyết`, `chuyện`, `người`, `rượu`, `cười`, `bưởi`, `mười`, `cuối`, `buổi`, `tuổi`, `suối`, `chuối`, `chuột`, `thuộc`, `trượt`, `vượt`, `lượt`, `khuấy`, `ngoằn`, `ngoèo`, `nguều`, `khuya`, `oanh`, `hoạch`, `tuýt`, `tuýp`, `suỵt`, `huỳnh`, `xuềnh`, `tuệch`, `kịch`, `bích`, `lịch`, `mạch`, `tách`, `đắk`, `krông`)
     - `k/c`, `g/gh`, `ng/ngh` edge cases (e.g., `kỹ`, `kỳ`, `ký`, `kẻ`, `kiến`, `ghế`, `ghi`, `ghém`, `nghĩ`, `nghệ`, `nghiêng`, `người`, `ngựa`).
2. **Free-order Telex & editing bugs in `telex.rs`:**
   - Delayed `w` / `aa/ee/oo` / `d->đ` / tone keys in unusual orders (`truongwf`, `truowfng`, `truwowngf`, `tuongwr`, `dduocwj`, `nguoifw`, `hoacwj`, `xoanws`, `quoocs`, `giowif`, `giuongwf`, `ruouwj`, `khuow`, `thuowr`).
   - Mixed uppercase (`TRuongwf`, `DDuocwj`, `QQuocws`, `GIUONGWF`).
   - `z` tone removal, double-key escapes (`aaa`, `eee`, `ooo`, `ddd`, `www`, `ass`, `caff`, `aww`), and whether `coffee`/`toffee`-style double-letter patterns or re-toning after escape misbehave.
   - Tone repositioning when adding letters incrementally (`chuyr` -> `chuỷ` -> `chuyeefn` -> `chuyền`, `toar` -> `tỏa` -> `toanf` -> `toàn`).
3. **Mức 2 fast-typing typo repair (`typo.rs`):**
   - Check if any common fast-typing transpositions (`gn/hn/hc`, or transposed modifier/vowel orders like `trưogn`, `đưògn`, `thàhn`, `sạhc`, `thíhc`, `tiếgn`, `miếgn`) fail or if any English word (`sign`, `align`, `design`, `assign`, `john`, `cohn`, `tech`, `watch`, `switch`, `branch`, `foreign`, `sovereign`, `campaign`, `champagne`, `reign`, `feign`) risks false repair.

## Deliverable in Compact JSON Handoff
Return compact JSON with:
- `STATUS`: `VERIFIED`
- `FACTS`: Concrete confirmed bugs (`file:line`, root cause, exact fix) — keep concise & exact.
- `EVIDENCE`: Exact files/lines audited and any read-only checks run.
- `RESULT`: A curated list of **40+ tricky Vietnamese `(raw, expected)` test pairs** covering all edge cases above (especially any bugs found).
- `RISKS` / `UNCERTAINTIES`: Any remaining subtle trade-offs.
