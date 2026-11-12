# Tooling probe results

## 1) `CARGO_TARGET_DIR=target-probe cargo test -p co_core | tail -3` — exit 0
```
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## 2) `cargo build -p co_game | tail -2` — exit 0
```
warning: the following packages contain code that will be rejected by a future version of Rust: block v0.1.6
note: to see what the problems were, use the option `--future-incompat-report`, or run `cargo report future-incompatibilities --id 1`
```

## 3) `./target/debug/combat_operation --scenario tour --shots artifacts/shots/probe --duration 4 | grep SUMMARY | cut -c1-300` — exit 0
```
[harness] SUMMARY {"duration":14.509256362915039,"frame_time":{"fps_mean":52.449256896972656,"frames":761,"ms_max":102.71220397949219,"ms_mean":19.06604766845703,"ms_p50":18.569623947143555,"ms_p95":20.341083526611328,"ms_p99":23.355623245239258,"over_16_8ms":702,"over_33ms":7},"frames_total":791,"s
```
Note: `--duration 4` was passed, but reported duration is ~14.5 s.

## 4) vision_analyze `artifacts/shots/w0-tour/small/002.png` — success
A low-poly 3D "Proving Ground 1965" test level showing a blue blocky humanoid dummy standing on a tan plane before scattered orange and gray obstacle blocks, with a shooter-style HUD in the bottom-left corner (HP 100/100, 9mm SMG 32/999, 53 fps).
