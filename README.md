# ELORG☆POP! \~Elektronika Q-Bus Fever\~

> **Note:** This project is a demonstration of **Gemini Neon**.  
> "Elorg" is not a registered trademark of The Tetris Company (but probably should be).

A falling-block puzzle game in the style of **Compile / Aiky (*Puyo Puyo Fever*)** and **Compile Heart**, written in Rust with [`pixels`](https://docs.rs/pixels/latest/pixels/) and `winit`, featuring cute anime character portraits and Soviet PDP-11 clone lore.

## Cast & Lore
- **Beka-chan (BK-0010-01 / `K1801VM1`)** — Energetic protagonist with ceramic DIP-IC hairpins and glowing emerald phosphor accents. Chain calls: `MOV R0,R1!`, `K1801VM1!`, `Q-BUS LINK!`, `BK-0010!!`, `ANDOS BOOST!`, `TRAP 4!!`, `ELORG FEVER!!`.
- **DVK-senpai (DVK-3M / SM-4 / `KM1801VM2`)** — Smug rival with miniature magnetic tape reels and amber toggle-switch buttons. Chain calls: `JMP @#177560!`, `RAFOS!!`, `SM-1420!`, `DVK-3M!!`, `RT-11 EXEC!`, `UKNC DUAL!!`, `PDP-11 MAX!!`.
- **PDP-11 / SM-1420 Front Panel** — Live binary/octal `ADDR` & `DATA` LEDs, octal score readouts (`O:043764`), and hardware progression tiers from **Elektronika-60 (1978)** through **SM-3, SM-4, BK-0010-01, DVK-2M, DVK-3M, UKNC MS-0511, BK-0011M, SM-1420**, up to **ELORG K1801 MAX**.

## Modes & Mechanics
- **1P VS CPU (DVK-3M)** — Classic Compile/Aiky versus battle with 3 CPU levels (`E-60 Easy`, `DVK-3 Normal`, `SM-1420 Hard`), **Parity-Error nuisance blocks**, **Offsetting (Sousai)**, and **Overclock Fever Mode** (fill 7 orbs to enter Fever with cascading 4–7 chain pre-built Fever seeds!).
- **2P Local Versus** — Head-to-head local 2-player battle on one keyboard.
- **Endless (BK-0010)** — Marathon score attack progressing through 10 historic Soviet PDP-11 clone tiers.
- Authentic Puyo mechanics: 6×12 (+1 hidden) grid, wall-kicks, floor-kicks, double-tap 180° quick-flip in 1-wide shafts, ghost landing previews, squishy connected blobs, anime chain cut-ins, and All-Clear (`000000 OCTAL!`) bonuses.

## Running

```bash
cargo run --release
```

To render headless preview frames without a display server:

```bash
cargo run -- --render-preview ./previews
```

## Controls

| Action | 1P / Endless | 2P VS (Player 1) | 2P VS (Player 2) |
| :--- | :--- | :--- | :--- |
| Move Left / Right | `Arrow Left/Right` or `A/D` | `A` / `D` | `Arrow Left` / `Right` |
| Soft Drop | `Arrow Down` or `S` | `S` | `Arrow Down` |
| Hard Drop | `Space` or `W` | `W` or `Space` | `/` or `Enter` |
| Rotate CW | `X`, `E`, or `Arrow Up` | `E`, `X`, or `C` | `.`, `M`, or `Arrow Up` |
| Rotate CCW | `Z` or `Q` | `Q` or `Z` | `,` or `N` |
| Pause / Restart | `Esc` or `P` / `R` | `Esc` or `P` / `R` | `Esc` or `P` / `R` |

## Licence

Licenced under the [ISC Licence](LICENSE).

