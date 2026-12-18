# DynaIS daemon performance

## Changes

- Load the bundled Wayland and X11 QML through Qt resources so Qt can reuse its on-disk bytecode cache on subsequent starts. [Qt QML disk cache](https://doc.qt.io/qt-6/qmldiskcache.html)
- Share a thumbnail between the expanded player and the control center. For large images in formats that support decoder-side scaling, read a smaller image for palette extraction.
- Reuse process-stat buffers and avoid redundant Task Manager polls and identical model updates. The Task Manager uses its 1.2-second refresh timer alongside the initial samples and sort updates.

## Measurement setup

Both builds used the same release profile and Rust toolchain. The baseline was the local source before these changes, including the existing audio watcher work. The benchmark ran on CachyOS with Qt 6.12.1 and a virtual KDE Wayland session at 1920 × 1080 and 60 Hz using OpenGL. The host CPU was a Ryzen 9 8940HX. The installed daemon and desktop session ran independently of the benchmark.

Each build ran twice in baseline, optimized, optimized, baseline order. Each cold run used an isolated XDG config, data and cache directory. Its warm restart reused those directories. The scenarios were idle, Task Manager open, repeated navigation across the five control-center tabs and app search, and synthetic MPRIS playback switching between distinct 4096 × 4096 cover URLs every 1.35 seconds. JPEG and PNG were measured separately.

RAM is in MiB. PSS is the daemon's proportional share of resident memory, including a proportion of shared pages. RSS counts all resident pages mapped into the daemon. Peak RSS comes from `VmHWM`, reset before each scenario. CPU is the daemon's `/proc/<pid>/stat` CPU time over that scenario, as a percentage of one logical core. All metrics are for the `dynais` daemon process.

## Before and after

The table shows the median of the two runs for each build. The steady RSS and PSS values summarize samples taken throughout each scenario.

| Scenario | PSS before → after | RSS before → after | Peak RSS before → after | CPU before → after |
| --- | ---: | ---: | ---: | ---: |
| Idle after cold start | 143.1 → 141.2 MiB | 266.7 → 264.9 MiB | 277.6 → 274.9 MiB | 0.26% → 0.17% |
| Idle after warm restart | 88.1 → 88.0 MiB | 200.6 → 200.5 MiB | 210.5 → 212.3 MiB | 0.12% → 0.00% |
| Task Manager | 156.0 → 152.8 MiB | 279.7 → 276.7 MiB | 297.3 → 292.4 MiB | 2.17% → 2.08% |
| Tab cycling and search | 161.2 → 158.0 MiB | 285.0 → 281.9 MiB | 306.1 → 301.0 MiB | 5.78% → 5.95% |
| 4K JPEG cover cycling | 162.1 → 160.8 MiB | 286.3 → 285.1 MiB | 367.5 → 306.4 MiB | 11.35% → 7.83% |
| 4K PNG cover cycling | 162.5 → 161.4 MiB | 286.7 → 285.7 MiB | 371.5 → 369.5 MiB | 21.32% → 16.66% |

Time to the daemon's first `PONG` was 1,238 → 1,016 ms on cold start and 1,016 → 211 ms on warm restart. The release binary on this toolchain grew from 4.26 to 4.99 MiB with the embedded QML resources.

JPEG cover cycling used about 61 MiB less peak RAM and 31% less CPU time. PNG cover cycling used 22% less CPU time. Peak PNG memory remains dominated by full-resolution PNG decoding in Qt. Warm idle memory was effectively flat.

## Responsiveness and checks

A second Wayland run recorded 50 tab openings per build. From the IPC command to the first submitted Wayland buffer, median latency was 3.98 → 3.94 ms and the 95th percentile was 18.74 → 18.15 ms. The first calendar opening was slower and more variable than later transitions. Its two samples were 139 and 254 ms on the baseline, and 231 and 272 ms on the optimized build. This trace measures frame submission in the virtual session.

All 10 workspace tests passed with `cargo test --locked --offline --workspace --release`. The five control-center tabs rendered in the Wayland test. The XWayland smoke test checked startup, switching tabs, app search, and notification input through IPC. The media benchmarks exercised local JPEG and PNG covers through MPRIS.
