# AV1 encoding of anime Blu-ray remuxes

Settings and measurements for re-encoding `BDMV_Mux` remuxes (1080p H.264) to AV1 for LAN streaming, encoded on the NAS's CPU.
The data was collected on 2026-12-19/20.

## Presets

Both presets share these settings:

| Setting | Value | Reason |
|---|---|---|
| Encoder | `libsvtav1`, `-preset 6` | the SVT-AV1 default is preset 8; preset 6 favors quality |
| Bit depth | `-pix_fmt yuv420p10le` | less banding in anime gradients |
| Tune | `-svtav1-params tune=0` (VQ) | the SVT-AV1 default tunes for PSNR |
| Color tags | `-vf setparams=range=tv:color_primaries=bt709:color_trc=bt709:colorspace=bt709` | the sources are untagged; ffmpeg 9 ignores the `-color_primaries`/`-color_trc` output flags for untagged input, and only this filter tags all three |
| Audio | `-c:a copy` | lossless tracks are kept as they are |

### Anime Default

CRF 25, variance boost off.

```sh
ffmpeg -i "$src" -map 0:v:0 -map 0:a:<track> -c:a copy \
  -vf setparams=range=tv:color_primaries=bt709:color_trc=bt709:colorspace=bt709 \
  -c:v libsvtav1 -preset 6 -crf 25 -pix_fmt yuv420p10le -svtav1-params tune=0 \
  "$out"
```

### High Quality Anime

CRF 20, variance boost on.
This preset looked best in the chapter 4 comparison of 超かぐや姫！.

```sh
ffmpeg -i "$src" -map 0:v:0 -map 0:a:<track> -c:a copy \
  -vf setparams=range=tv:color_primaries=bt709:color_trc=bt709:colorspace=bt709 \
  -c:v libsvtav1 -preset 6 -crf 20 -pix_fmt yuv420p10le -svtav1-params tune=0:enable-variance-boost=1 \
  "$out"
```

The encoder log confirms variance boost as `AQ mode / Variance Boost strength / octile / curve : 2 / 2 / 5 / 0` (strength 2 is the default).

### Why CRF 25 alone is not enough for complex anime

At CRF 25, flat areas look noisier than the source, although AV1 adds no grain (`film_grain_params_present = 0`).
The noise is compression error, measured as the luma error σ against the source, in 8-bit levels, on frames of 超かぐや姫！:

| Time | Cel fills | Soft gradients / glows | Next to line art |
|---|---|---|---|
| 30:32 | 0.77 | 1.30 | 2.60 |
| 30:53 | 0.79 | 1.67 | 3.29 |
| 30:56 | 0.90 | 1.18 | 1.87 |
| 31:05 | 0.82 | 1.41 | 2.72 |
| 31:18 | 1.03 | 1.70 | 2.66 |

- Ringing next to line art is the largest error, and it spills into the flat fills those lines enclose.
- Inside cel fills, AV1 removes the source's fine dither (fine-noise σ 0.37–0.58 → 0.10–0.34) and leaves a slightly patchy texture in its place.
- In gradients and glows, AV1 adds a little fine noise (e.g. 0.90 → 1.13 at 31:18) and blotches.

SVT-AV1 leaves variance boost off by default (`Variance Boost: 0`); it gives low-contrast, flat blocks more bits.
A lower CRF reduces the ringing.

## Environment

| | |
|---|---|
| CPU | AMD EPYC 7302P, 16 cores / 32 threads, Zen 2, AVX2 only (no AVX-512), max 3311 MHz |
| Software | ffmpeg 9.0.2, SVT-AV1 v4.1.0 |
| SVT-AV1 defaults | preset 8, tune PSNR, 8-bit, GOP 161 (about 6.7 s), variance boost off |
| Reference | Ryzen 7950X: 冴えない彼女の育てかた Fine in about 9 min, most likely at the preset 8 default |

## Thermals and speed

The CPU has no thermal problem with AV1 encoding: the highest Tctl in every run was 65 °C and the clock stayed at boost.
The CPU fan was reconnected on 2026-12-18; all runs below happened after that.

| Run | Speed | Tctl mean / max | Mean clock |
|---|---|---|---|
| 冴えない彼女の育てかた Fine, full, CRF 25 | 107.6 fps (4.49×) | 59.9 / 62 °C | 3219 MHz |
| 超かぐや姫！, full, CRF 25 | 116 fps (4.86×) | 62.4 / 65 °C | 3256 MHz |
| 超かぐや姫！, chapter 4, three settings | 76–100 fps | 60.6 / 62 °C | 3233 MHz |

At 1080p preset 6, SVT-AV1 kept about 19 of the 32 threads busy (8 h 01 min CPU time in 25 min 36 s), with a 6.3–6.5 GB memory peak.

On the same 5-minute section of 冴えない彼女の育てかた Fine (from 30:00):

| Settings | Speed | Max Tctl |
|---|---|---|
| preset 8, 8-bit, tune PSNR (SVT-AV1 defaults) | 238 fps | 59 °C |
| preset 6, 10-bit, tune VQ | 157 fps | 62 °C |

That puts the NAS at roughly 17 min at preset 8 for that film, about 1.9× slower than the 7950X (extrapolated from the clip ratio, not a full run).

## Size measurements

Sizes are in decimal units (1 GB = 10⁹ bytes); video bitrates are averages over the whole stream.

### 冴えない彼女の育てかた Fine (Anime Default, without color tags)

Source: 33,858,307,843 bytes, 1:54:49.8 (165,190 frames, 23.976 fps).

| Track | Source | AV1 output |
|---|---|---|
| Video, H.264 8-bit | ≈ 25.8 GB (30.0 Mb/s) | 586.6 MB (0.68 Mb/s) |
| DTS-HD MA 3.0, 24-bit | 2.05 GB (2.38 Mb/s) | 2.05 GB (copied) |
| PCM 24-bit stereo ×3 | ≈ 1.98 GB each (2.30 Mb/s) | not kept |
| PGS subtitles, cover.jpg | | not kept |
| Whole file | 33.86 GB | 2.64 GB (2,638,728,024 bytes) |

The audio is 78 % of the output file.
The 0.68 Mb/s video bitrate reflects simple content (flat fills, held drawings), not a size target: CRF sets quality, and the bitrate follows the content.

### 超かぐや姫！ (Anime Default, full film)

Source: 38,875,080,757 bytes, 2:22:55.7 (205,612 frames).

| Track | Source | AV1 output |
|---|---|---|
| Video, H.264 8-bit | ≈ 32.0 GB (29.9 Mb/s) | 3.04 GB (2.83 Mb/s) |
| TrueHD 5.1, 24-bit | 3.53 GB (3.29 Mb/s) | 3.53 GB (copied) |
| PCM 24-bit stereo | 2.30 Mb/s | not kept |
| AC-3 5.1 | 640 kb/s | not kept |
| PGS subtitles, cover.jpg | 0.24 Mb/s | not kept |
| Whole file | 38.88 GB | 6.64 GB (6,637,175,999 bytes) |

The audio is 53 % of the output file.
CRF spends bits where the scene needs them; around the hardest shots the AV1 video bitrate (Mb/s) was:

| Time | Source | AV1, CRF 25 |
|---|---|---|
| 30:32 | 38.5 | 10.9 |
| 30:53 | 37.1 | 33.9 |
| 30:56 | 37.7 | 24.0 |
| 31:05 | 37.5 | 18.1 |
| 31:18 | 37.2 | 40.4 |

### 超かぐや姫！ chapter 4 comparison

Chapter 4 runs 29:10.5–35:57.3 (406.8 s, 9,753 frames) and contains the hardest shots above.
The TrueHD 5.1 track is 188.4 MB (3.71 Mb/s) in this chapter, the same in every file.

| Settings | Video | vs. CRF 25 | File with audio | Speed |
|---|---|---|---|---|
| CRF 25 (Anime Default) | 250.2 MB (4.92 Mb/s) | 1.00× | (cut from the full encode) | 116 fps (full-film average) |
| CRF 25 + variance boost | 313.4 MB (6.16 Mb/s) | 1.25× | 505.3 MB | 79 fps |
| CRF 20 | 333.8 MB (6.56 Mb/s) | 1.33× | 525.7 MB | 100 fps |
| CRF 20 + variance boost (High Quality Anime) | 420.2 MB (8.26 Mb/s) | 1.68× | 612.1 MB | 76 fps |

Variance boost costs about 25 % of the encoding speed; lowering the CRF from 25 to 20 costs almost none.

Full-film estimates for 超かぐや姫！, scaling the 3.04 GB CRF 25 video by the chapter 4 ratios:

| Preset | Video | With TrueHD 5.1 (3.53 GB) | Audio share |
|---|---|---|---|
| Anime Default | 3.04 GB (2.83 Mb/s), measured | 6.64 GB | 53 % |
| High Quality Anime | ≈ 5.10 GB (4.76 Mb/s) | ≈ 8.63 GB | 41 % |

With either preset, which audio tracks are kept affects the library size as much as the video settings.
