# **Rust LogisticChaos**

**Rust LogisticChaos** is a modular Rust rewrite of **CPP-LogisticChaos**, featuring an interactive **`eframe`/`egui` desktop GUI** alongside a fast, parallel (`rayon`) headless PPM frame exporter for simulating and visualizing the chaotic **Logistic Map**.

---

## **🎥 Demos**

### Tracing orbit
![Cobweb](assets/cobweb.gif)

![Strip](assets/strip.gif)

### Attractors
![Cobweb Sweep Initial Point](assets/cobweb_sweep_initial_point.gif)

![Strip Sweep Initial Point](assets/strip_sweep_initial_point.gif)

### Stable and Unstable parameters
![Cobweb Sweep Parameter](assets/cobweb_sweep_parameter.gif)
![Bifurcation Growth](assets/bifurcation_growth.gif)

![Strip Sweep Parameter](assets/strip_sweep_parameter.gif)

---

## **📖 Mathematical Background**

The Logistic Map is a polynomial mapping (equivalently, a recurrence relation) of degree 2, often cited as an archetypal example of how complex, chaotic behaviour can arise from very simple non-linear dynamical equations.

$$x_{n+1} = r x_n (1 - x_n)$$

where:
- $x_n \in [0, 1]$ represents the ratio of existing population to the maximum possible population at step $n$.
- $r > 0$ represents the combined reproduction and starvation growth rate.

### **Key Behaviors**
- **$r < 3.0$:** The population settles into a stable fixed point.
- **$3.0 < r < 3.56995$:** The population oscillates between $2, 4, 8, \dots$ values (Period Doubling).
- **$r > 3.56995$:** The system enters a chaotic regime sensitive to initial conditions.

---

## **📂 Project Structure**

The codebase is organized into small, independent, composable layers:

```text
chaos-logistic/
├── Cargo.toml                  # Crate manifest & `gui` feature flag
├── src/
│   ├── lib.rs                  # Public library exports
│   ├── main.rs                 # CLI / GUI entrypoint
│   ├── cli.rs                  # Argument parser & 7-sequence batch runner
│   ├── math/                   # Layer 1: Pure math (no render/GUI deps)
│   │   ├── mod.rs
│   │   ├── map.rs              # DynamicalMap trait & LogisticMap
│   │   └── orbit.rs            # identity, compose, power, orbit
│   ├── render/                 # Layer 2: Pure 2D RGB rendering (no math/GUI deps)
│   │   ├── mod.rs
│   │   ├── color.rs            # Color, Palette, linear interpolation
│   │   ├── canvas.rs           # Pixel buffer, Bresenham lines, P6 PPM writer
│   │   └── plot.rs             # Diagonal, function curve, strip, cobweb, rows
│   ├── animation/              # Layer 3: Stateless scenes & parallel exporters
│   │   ├── mod.rs
│   │   ├── scene.rs            # Mode enum, SceneParams, render_frame()
│   │   └── export.rs           # Rayon parallel & incremental PPM exporters
│   └── gui/                    # Layer 4: Interactive egui/eframe GUI (`gui` feature)
│       ├── mod.rs              # ChaosApp & launch()
│       ├── state.rs            # AppState, presets, playback, background export
│       ├── controls.rs         # Left control panel widgets
│       └── viewport.rs         # Texture cache & bottom status bar
├── .devcontainer/              # Rust + GUI libs + FFmpeg DevContainer
│   ├── devcontainer.json
│   └── Dockerfile
└── assets/                     # Demo GIFs and images
```

---

## **🚀 Getting Started**

### **Homebrew (macOS & Linux)**
Install directly from the GitHub mirror tap (or `--HEAD` from `main`):
```bash
brew tap JunghunLeePhD/chaos-logistic https://github.com/JunghunLeePhD/chaos-logistic
brew install chaos-logistic
# Or build latest main from source:
# brew install --HEAD chaos-logistic
```
To update to a newer release:
```bash
brew update && brew upgrade chaos-logistic
```

### **Building from Source**
- **Rust toolchain** (1.80+ with `cargo`)
- **FFmpeg** (optional, for compiling exported `.ppm` sequences into `.mp4` videos)
- On Linux desktop for the GUI: X11/Wayland/OpenGL development libraries (`libx11-dev`, `libxkbcommon-dev`, `libwayland-dev`, `libgl1-mesa-dev`, `libegl1-mesa-dev`), pre-installed in the DevContainer.

### **Mirroring & Automated Releases (Forgejo -> GitHub)**
1. **Disable Forgejo Actions**: In Forgejo repository **Settings -> Units**, disable **Actions** (since Forgejo has no Actions runner). All workflows in `.github/workflows/` also guard with `if: ${{ github.server_url == 'https://github.com' }}` so they never run on Forgejo.
2. **Configure Push Mirror**: In Forgejo repository **Settings -> Mirror Settings**, add a **Push Mirror** targeting your GitHub repository (`https://github.com/<owner>/chaos-logistic.git`) with a GitHub Personal Access Token.
3. **Trigger Release**: Push a `v*` tag (e.g., `git tag -a v1.0.4 -m "Release v1.0.4" && git push origin v1.0.4`). GitHub Actions (`.github/workflows/release.yml`) will build `aarch64-apple-darwin`, `x86_64-apple-darwin`, and `x86_64-unknown-linux-gnu` archives, publish the GitHub Release with `SHA256SUMS.txt` and `chaos-logistic.rb`, and optionally push `Formula/chaos-logistic.rb` to `vars.HOMEBREW_TAP_REPO` when `secrets.HOMEBREW_TAP_TOKEN` is set.

---

## **💻 Usage**

### **1. Interactive GUI (Default)**
```bash
cargo run --release
```
Inside the GUI you can:
- Switch between all 7 visualization modes (Cobweb Trace, Orbit Strip, Parameter Sweeps, Bifurcation Growth, Initial Point Sweeps).
- Apply dynamical presets (`Fixed Point`, `Period-2`, `Period-4`, `Period-3 Window`, `Chaotic`) or scrub `r`, `x0`, `iterations`, `skip_transient`, and canvas dimensions live.
- Play, pause, step frame-by-frame, loop, and adjust FPS.
- Customize the 5-color palette and export snapshots or full `.ppm` sequences in the background with live progress and ready-to-run `ffmpeg` commands.

### **2. Headless Batch Mode**
Generate all 7 `.ppm` frame sequences into `output/` without opening a window:
```bash
cargo run --release -- --batch
```
Optional flags:
```bash
cargo run --release -- --batch --output output --frames 1200 --iterations 300
```

To compile a minimal CLI-only binary without `egui`/`eframe`:
```bash
cargo build --release --no-default-features
```

### **3. Run Tests**
```bash
cargo test
```

### **4. Generate Videos with FFmpeg**
```bash
ffmpeg -framerate 10 -i output/frames_cobweb/frame_%04d.ppm -c:v libx264 -pix_fmt yuv420p output/cobweb.mp4
ffmpeg -framerate 10 -i output/frames_strip/frame_%04d.ppm -c:v libx264 -pix_fmt yuv420p output/strip.mp4
ffmpeg -framerate 60 -i output/frames_cobweb_sweep_parameter/frame_%04d.ppm -c:v libx264 -pix_fmt yuv420p output/cobweb_sweep_parameter.mp4
ffmpeg -framerate 60 -i output/frames_strip_sweep_parameter/frame_%04d.ppm -c:v libx264 -pix_fmt yuv420p output/strip_sweep_parameter.mp4
ffmpeg -framerate 60 -i output/frames_bifurcation_growth/frame_%04d.ppm -c:v libx264 -pix_fmt yuv420p output/bifurcation_growth.mp4
ffmpeg -framerate 60 -i output/frame_cobweb_sweep_initial_point/frame_%04d.ppm -c:v libx264 -pix_fmt yuv420p output/cobweb_sweep_initial_point.mp4
ffmpeg -framerate 60 -i output/frame_strip_sweep_initial_point/frame_%04d.ppm -c:v libx264 -pix_fmt yuv420p output/strip_sweep_initial_point.mp4
```

---

## **📄 License**

Distributed under the MIT License.
