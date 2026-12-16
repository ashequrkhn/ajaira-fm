# Ajaira FM

A fast, low-latency Windows desktop soundboard built with **Rust**, **Tauri v2**, and **React**, featuring real-time microphone + soundboard mixing, live 0 to -100 dB metering, audio trimming on import, dynamic tags/categories, and a global radial hotkey wheel.

## Download & Install (Windows x64)

No **Rust**, **Node.js**, or manual dependencies are required—just download and run the installer:

1. Download **`Ajaira FM_0.2.1_x64-setup.exe`** directly ([**Direct Download (v0.2.1)**](https://github.com/ashequrkhn/ajaira-fm/releases/download/v0.2.1/Ajaira.FM_0.2.1_x64-setup.exe)) or from the **[GitHub Releases](https://github.com/ashequrkhn/ajaira-fm/releases/latest)** page.
2. Run the installer:
   - Automatically checks for and installs **Microsoft Edge WebView2 Runtime** if missing on your PC.
   - Includes the full **soundpack** (`clips/` + `soundboard.json`), seeded automatically on first launch.
3. Launch **Ajaira FM** from the Desktop or Start Menu shortcut.

---

## Screenshots

### Main Soundboard & I/O Mixer
![Ajaira FM Main Window](docs/screenshots/main-window.png)

### Unified Search (Clips, Tags & Categories)
![Unified Search Dropdown](docs/screenshots/search-dropdown.png)

### Resizable I/O Mixer (0–200% Sliders & 0 to -100 dB Meters)
![I/O Mixer Panel](docs/screenshots/io-mixer.png)

### Global Hotkey Wheel & Quick Search (`Q`)
| Radial Hotkey Wheel | Quick Search Overlay |
| :---: | :---: |
| ![Hotkey Wheel](docs/screenshots/hotkey-wheel.jpg) | ![Quick Search](docs/screenshots/quick-search.jpg) |

---

## Features

- **Real-Time Audio Engine (Rust / `cpal`)**: Mixes your microphone and soundboard clips simultaneously with selectable buffer sizes (`Auto`, `256`, `512`, `1024`, `2048` samples).
- **3-Bus I/O Mixer**:
  - **Input (Microphone)**: Select your mic, adjust gain (`0%–200%`), and monitor input dB.
  - **Output (Destination)**: Send the mixed mic + clips feed to a virtual audio device for Discord, games, or OBS, with independent **Output Mic** and **Output Soundboard** levels.
  - **Monitor (Local Mix)**: Hear clips (and optionally your mic) in your headphones with separate **Monitor Mic** and **Monitor Soundboard** levels.
  - **Precision Sliders**: Soft-snap to `0%`, `50%`, `100%`, `150%`, and `200%` divisions on drag, plus unsnapped mouse-wheel fine adjustment on hover.
- **Clip Import & Trimming**: Drag and drop audio files (`.wav`, `.mp3`, `.ogg`, `.flac`, `.m4a`, etc.) or click **+ Add Clip**, visually trim start/end points on the waveform, name the clip, and save it into the local `clips/` folder.
- **Dynamic Tags & Categories**: Inspect any clip (`...` or right-click) to rename, swap audio, or edit tags. Categories update dynamically as tags are added or removed.
- **Global Hotkey Wheel Overlay**: Press your configured hotkey (default `Ctrl + Shift + S`) from anywhere—even in-game—to open the radial wheel:
  - `1`–`8`: Play slot
  - `A` / `D` or Mouse Scroll: Previous / Next page
  - `Tab`: Cycle category
  - `Q`: Quick Search (`Enter` to play, `Esc` to return to wheel)
  - `Esc` or click outside: Close overlay
- **4 Smoothly Transitioning Themes**: `Broadcast Midnight`, `Tactile Synth`, `Neon Cyber`, and `Studio Dark` with a matching frameless title bar and 3-second startup splash screen.

---

## Audio Routing Setup (Discord, Games & OBS)

Ajaira FM mixes your microphone and soundboard clips together and sends them to whichever **Output (Destination)** device you choose. To use Ajaira FM as your microphone in Discord, Call of Duty, or OBS, route the **Output** through a virtual audio cable such as **VB-Cable** or **Voicemeeter Banana**.

### Option A: VB-Cable (Simplest)

1. Download and install **VB-Audio Virtual Cable** ([vb-audio.com/Cable](https://vb-audio.com/Cable/)) and reboot if prompted.
2. Open **Ajaira FM** and configure the **I/O Mixer** on the right:
   - **Input (Microphone)**: Select your real microphone.
   - **Output (Destination)**: Select **`CABLE Input (VB-Audio Virtual Cable)`**.
   - **Monitor (Local Mix)**: Select your headphones or speakers.
   - Set **Output Mic** and **Output Soundboard** to your desired mix (typically `100%`).
   - Set **Monitor Mic** to `0%` (so you don't hear your own voice) and **Monitor Soundboard** to `100%` (so you hear the clips you play).
3. In **Discord / Game / OBS**:
   - Set your **Input Device (Microphone)** to **`CABLE Output (VB-Audio Virtual Cable)`**.
   - Keep your **Output Device (Speakers/Headphones)** set to your normal headphones.

> **Tip**: In Discord, if quiet soundboard clips get cut off by noise suppression, lower the Voice Activity input sensitivity threshold or disable Krisp/echo cancellation as needed.

---

### Option B: Voicemeeter Banana

1. Download and install **Voicemeeter Banana** ([vb-audio.com/Voicemeeter/banana.htm](https://vb-audio.com/Voicemeeter/banana.htm)).
2. Open **Ajaira FM** and configure the **I/O Mixer**:
   - **Input (Microphone)**: Select your physical microphone directly.
   - **Output (Destination)**: Select **`Voicemeeter Input (VB-Audio Voicemeeter VAIO)`** (or **`Voicemeeter Aux Input`**).
   - **Monitor (Local Mix)**: Select your headphones/speakers directly.
3. Open **Voicemeeter Banana**:
   - On the **`Voicemeeter VAIO`** strip (or `AUX` strip if you chose Aux Input), enable **`B1`** (routes to `Voicemeeter Output`) or **`B2`** (routes to `Voicemeeter Aux Output`).
   - Leave **`A1`** turned **off** on that strip if you are already using Ajaira FM's **Monitor (Local Mix)** to hear clips, so you don't hear them twice.
4. In **Discord / Game / OBS**:
   - Set your **Input Device (Microphone)** to **`Voicemeeter Output (VB-Audio Voicemeeter VAIO)`** (if using `B1`) or **`Voicemeeter Aux Output`** (if using `B2`).

---

## Running & Building

### Quick Launch
Double-click `Ajaira FM.bat` (or its Desktop shortcut) to start the prebuilt release binary.

### Build from Source (Windows)
Prerequisites: **Node.js**, **Rust (MSVC toolchain)**, and **WebView2** (preinstalled on Windows 10/11).

```powershell
# 1. Install frontend dependencies
npm install

# 2. Build the Vite frontend
npm run build

# 3. Build the Tauri release binary with embedded frontend assets
cargo build --release --manifest-path "src-tauri\Cargo.toml" --features tauri/custom-protocol
```

The compiled executable will be at `src-tauri\target\release\ajaira-fm.exe`.

---

## Support Ajaira FM

If Ajaira FM brought some laughs to your calls or saved you from wrestling with virtual audio routing, consider buying me a coffee! Every tip is genuinely appreciated and helps support future updates:

[![Support on Ko-fi](https://img.shields.io/badge/Support%20on%20Ko--fi-FF5E5B?style=for-the-badge&logo=ko-fi&logoColor=white)](https://ko-fi.com/ashequrkhan) — **[ko-fi.com/ashequrkhan](https://ko-fi.com/ashequrkhan)**
