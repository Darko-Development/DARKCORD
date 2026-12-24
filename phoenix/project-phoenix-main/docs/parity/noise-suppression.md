# Noise suppression (Krisp / Standard / None)

User decision, 2 December 2026: the Krisp mode should sound as close as possible to Krisp in the official client. The three official settings stay: Krisp, Standard, None.

## Current state

| Setting | Phoenix | Official client |
| --- | --- | --- |
| Krisp | RNNoise (`nnnoiseless` 0.5), its voice probability drives the Advanced Voice Activity gate | Krisp SDK in `modules/discord_krisp-1/discord_krisp/discord_krisp.node` with `krisp-nc-o-med-v7.kef` (and `-lite-v1`, `-nb-v2`, VAD `krisp-vad-o-v2`) |
| Standard | WebRTC NS (sonora, level High) | WebRTC NS |
| None | bypass | bypass |

## Loading the official Krisp module

Technically possible: `discord_krisp.node` is a Node addon (62 MB) that also exports the Krisp audio SDK C API (`krispGlobalInit`, `krispCreateNcFloat`, `krispProcessNcFloat`, `krispDestroyNc`, `KrispInitializeExternal`, …). Its only unresolved symbols besides libc/libstdc++ are `napi_*`, so a lazy `dlopen` from Phoenix would load.

Not done, and not recommended:
- the C header is not public and the SDK is licensed by Krisp to Discord per product; initialization goes through Discord's own license step (`KrispInitializeExternal`, log line "Failed to setup Krisp module, error code: -4" when it is refused). Using it from another program would reuse Discord's license outside the official client, which neither Krisp's SDK terms nor Discord's terms allow. This is different from CSS, icons or sounds: it is licensed executable code.
- the signatures would have to be recovered by disassembly, and any client update can change them.

The user decides whether to accept this risk. Without that decision Phoenix keeps an open model.

## Measurements

Test set: VCTK/Valentini noisy test set (48 kHz), 103 pairs (every 8th file), stored in `/mnt/windata/project-phoenix/audio-bench`. Processing: `cargo run --release -p phoenix-voice --features deepfilter --example ns_bench <noisy dir> <out dir> <off|standard|rnnoise|deepfilter>`, 10 ms blocks as in the call path. Metrics: PESQ wideband (16 kHz), STOI, SI-SDR, after alignment by cross-correlation. CPU is the average time per 10 ms block on this machine at idle priority with other builds running, so only the ratios matter.

| Mode | PESQ-WB | STOI | SI-SDR | Latency | CPU per block |
| --- | --- | --- | --- | --- | --- |
| None (noisy input) | 1.958 | 0.907 | 7.86 dB | 0 | 0.1 µs |
| Standard (WebRTC NS) | 2.239 | 0.874 | -4.35 dB | 6.9 ms | 21 µs (0.2 %) |
| Krisp mode, RNNoise | **2.342** | 0.901 | -4.98 dB | 10.9 ms | 105 µs (1.1 %) |
| DeepFilterNet3 (`deep-filter-rt` 0.2.0) | 2.001 | 0.820 | 9.39 dB | 30 ms | 1.5–1.9 ms (15–19 %) |

On a 20-file subset, `deep-filter-rt` with attenuation disabled passes the signal through (PESQ 2.858, STOI 0.965 = input), but with the model on it lowers both (PESQ 2.489, STOI 0.808), even on nearly clean files (STOI 0.999 → 0.81). FTZ/DAZ does not change the output. Published DeepFilterNet3 figures on the full set are PESQ 3.17, so this crate (released 7 November 2026, model embedded, tract 0.23) does not reproduce the model and is not used. The negative SI-SDR of WebRTC NS and RNNoise comes from their level and spectral changes, not from a delay (aligned).

No Krisp output could be measured: it would need the official client's mic test on a virtual input device, which changes the client's settings (forbidden on the real account), or loading the SDK (see above).

## Decision

The Krisp mode stays on RNNoise, the best measured open option here (PESQ +0.38 over the input, STOI kept, 1 % CPU, 11 ms). Next candidate, as its own lot: upstream DeepFilterNet `libDF` from git (tract 0.21) to check whether the 3.1 PESQ figures hold in the 10 ms streaming path before adding a 15 % CPU stage.
