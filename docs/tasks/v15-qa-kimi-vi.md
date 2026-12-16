# Read-Only Adversarial Vietnamese & Teencode Torture Test (VietRustIME v1.5)

Perform a strict **READ-ONLY** audit + live Rust test-harness torture test against `crates/viet-engine/src/`. Do NOT modify any repository files!

Compile a temporary scratchpad test binary referencing `crates/viet-engine/src/lib.rs` (via `rustc --edition 2021 --crate-type lib` + test runner binary in `%TEMP%`) and exercise **at least 200 distinct tricky Vietnamese + Teencode + fast-typing cases**, including:
1. **Free-order Telex**: `daayd`->`đây`, `ddaya`->`đây`, `daysa`->`dấy`, `ddiemr`->`điểm`, `ddiemer`->`điểm`, `tiengs`->`tiếng`, `tiengse`->`tiếng`, `vietj`->`việt`, `vietej`->`việt`, `toio`->`tôi`, `khongo`->`không`, `truongwf`->`trường`, `truwongf`->`trường`, `dduocwj`->`được`, `dduwocj`->`được`, `nguoiwf`->`người`, `nguoifw`->`người`, `ngoefo`->`ngoèo`, `khoefo`->`khoèo`, `quas`->`quá`, `quar`->`quả`, `quyeenf`->`quyền`, `giuongwf`->`giường`, `gioif`->`giòi`, `giowif`->`giời`, `hoaf`->`hòa` (and `hoà` modern), `thuys`->`thúy`, `khoer`->`khỏe`.
2. **Case handling**: ALL-CAPS (`DDIEMR`, `TIENGS`, `TRUONGWF`, `AS`, `GOX`, `DDAAY`, `ZAAYJ`) and TitleCase (`Ddiemr`, `Tiengs`, `Truongwf`, `As`, `Gox`, `Ziecej`, `Hòa`/`Hoà`).
3. **Teencode**: `ziecej`->`ziệc`, `zaayj`->`zậy`, `zij`->`zị`, `zui`->`zui`, `zer`->`zẻ`, `zeef`->`zề`, `zowis`->`zới`, `dzoo`->`dzô`, `dzaayj`->`dzậy`, `dzui`->`dzui`, `ddc`->`đc`, `ddk`->`đk`, `thiks`->`thík`, `hokj`->`họk`, `hok` (should stay `hok` or check), `bits`->`bít`, `nhiuf`->`nhìu`, `xius`->`xíu`, `goyf`->`gòy`, `royf`->`ròy`, `ko`, `k`, `mng`, `bt`, `ntn`, `cx`, `vs`.
4. **Short Vietnamese Telex words & numbers/punctuation**: `as`->`á`, `af`->`à`, `ar`->`ả`, `ax`->`ã`, `aj`->`ạ`, `os`->`ó`, `of`->`ò`, `is`->`í`, `us`->`ú`, `w`->`ư` (`w_to_u_horn=true` vs `false`), digits `0-9`, `- = [ ] \ ; ' , . /`, mid-word Backspace editing (`truongf\x08\x08wf ` etc.), Method A Backspace after Space (`passThrough`), and `Esc` restore (`\x1b`).
5. **Hunt for bugs in ordinary real-world Vietnamese words** (`nước`, `bước`, `cười`, `rượu`, `khuỷu`, `khuynh`, `huỳnh`, `quỳnh`, `quýnh`, `quýt`, `giếng`, `giữ`, `giặt`, `đắk lắk`, `nghệ`, `nghiêng`, `thuyền`, `tuyết`, `tuyệt`, `nguyễn`, `huyền`, `uyên`, `yên`, `yêu`, `iêu` words).

Report EVERY actual mismatch with exact `raw -> actual vs expected` in `FACTS` and `RISKS`. Include standard 9-field JSON handoff.
