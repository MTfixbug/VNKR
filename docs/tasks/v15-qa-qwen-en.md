# Read-Only Adversarial English / IT / Mixed-Sentence Torture Test (VietRustIME v1.5)

Perform a strict **READ-ONLY** adversarial torture test against `crates/viet-engine/src/`. Do NOT modify any repository files!

Compile a temporary scratchpad Rust test binary in `%TEMP%` against `crates/viet-engine/src/lib.rs` and sweep **500+ English words, IT/CLI terms, inflected `-s/-ed/-ing` words, code tokens, and realistic mixed VI+EN sentences** while starting in `LangMode::Vi` (and testing `LangMode::En`):
1. Mixed developer/sysadmin Vietnamese+English sentences (`build app bằng rust`, `chạy git commit rồi push lên github`, `check firewall vlan subnet router switch`, `list of servers as backup`, `open readme.md and fix bugs in config.toml`, `update driver and reboot server`, `tạo file zip rồi deploy lên docker`).
2. English words with `ie`, `d`, `ee`, `oo`, `aa`, `w`, `z`, `s/f/r/x/j`, plus common plurals/past/verbs:
   - `client/clients`, `friend/friends`, `quiet`, `diet`, `field/fields`, `piece/pieces`, `brief`, `chief`, `view/views/review`, `tier`, `died`, `cried`, `tried`, `applied`, `copied`, `replied`, `verified`, `modified`, `specified`, `denied`
   - `dad/dads`, `dead`, `deed/deeds`, `did`, `dud/duds`, `dude/dudes`, `add/adds/added`, `odd`, `good`, `food`, `book/books`, `look/looks`, `room/rooms`, `tool/tools`, `root`, `door`, `pool`, `cool`, `web`, `win`, `work/works`, `word/words`, `warn/warns/warning`, `boy/boys`, `toy/toys`, `joy`, `zoo`, `zero`, `zone`, `zoom`, `zip`
   - Common daily prose & IT nouns/verbs/adjectives (~400+ words including `readme`, `driver`, `reboot`, `setup`, `install`, `uninstall`, `update`, `upgrade`, `fix`, `fixed`, `bugs`, `error`, `errors`, `check`, `test`, `tests`, `pass`, `fail`, `true`, `false`, `null`, `none`, `more`, `this`, `that`, `with`, `from`, `have`, `make`, `makes`, `sense`, `sign`, `design`, `align`, `branch`, `switch`, `status`, `mode`, `code`, `file`, `folder`, `window`, `windows`, `tray`, `menu`, `icon`, `button`, `theme`, `dark`, `light`, `font`, `scale`).
3. Verify:
   - Which genuine English words get corrupted into Vietnamese in `Vi` mode or cause accidental `En -> Vi` / `Vi -> En` flips!
   - Whether typing Vietnamese mistypes like `nhuingw` stays in `Vi` mode cleanly.

Report EVERY genuine corruption or mode-flip bug with exact `input -> actual vs expected` in `FACTS` and `RISKS`. Return standard 9-field JSON handoff.
