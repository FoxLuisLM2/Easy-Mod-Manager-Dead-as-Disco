# Easy Mod Manager - Dead as Disco

**Easy Mod Manager - Dead as Disco** is a standalone desktop mod manager and custom song manager built with **Rust** and **egui**. It helps you organize mods, manage imported songs, customize the interface, and launch **Dead as Disco** without manually shuffling folders every time.

## Why I Created This
I built this tool to make modding and custom song management simple and accessible for everyone—including beginners and anyone who just wants to jump into **Dead as Disco** with mods without dealing with complicated manual folder setups.

> **Important:** Place the `.exe` inside its own dedicated folder before running it so your files and configuration stay clean and organized (avoid leaving it loose or mixed with unrelated loose files/folders).

## Inspiration & Credits
- Inspired by the workflow and community ideas from **"Dead as Disco - Mod (and songs) Manager"** by **elotq64** (Nexus Mods). Thanks for helping make modding and song management easier for players.
- Created by **FoxLuisLM2**, with development, UI/dialog structure, and code assistance from **Gemini**.
- GitHub of the original creator of the mod manager—be sure to give them credit as well: https://github.com/Elotq64/DAD_Mod_Manager

## How It Works

### 1. Game Location & Mod Folders
- Automatically detects or lets you choose your **Dead as Disco** game directory and open it directly from the app.
- Separates disabled mods (`mods/`) from enabled mods (`~mods`), moving mods between them when toggling items on or off.
- Detects loose mod files (`.pak`, `.ucas`, `.utoc`) so you can organize them cleanly into their own folder.

### 2. Mod Categories & Controls
- Groups mods into categories such as **Vanilla Replacements** (without `info.json`), **Character Slot Loader**, and **Arena Slot Loader**.
- Supports toggling individual mods, enabling/disabling all mods at once, adding new mods (`.zip`, `.rar`, `.7z`, `.pak`, `.ucas`, `.utoc`), and deleting mods with an optional confirmation prompt.

### 3. Core Mods Overview
- Displays installation status (`installed` / `missing`) for key core components such as **UE4SS**, **Character Slot Loader**, **Character Slots Re-Equip**, and **Arena Slot Loader**.
- Includes a warning before removing **UE4SS** so you do not accidentally remove internal mods stored inside `ue4ss\Mods`.

### 4. Custom Songs & Song Editor
- Lets you import audio files (`.mp3`, `.wav`, `.ogg`, `.flac`) into the `ImportedSongs` folder and browse or search your song list in **My Songs**.
- Includes a **Song Editor** to adjust **Tempo (BPM)**, **Beat Offset**, **Start Time**, and **End Time**, preview audio playback, and save changes to `Meta.json`.

### 5. Customization, Music Player & Multi-Language UI
- Switch interface language between **English (EN)**, **Español (ES)**, **Français (FR)**, and **Русский (RU)**.
- Customize dark background tones, list layout style, title motion/effects, and background music playback (including optional muting when launching the game).

## Quick Start
1. Run the standalone executable (`.exe`) from its own folder and verify or select your **Dead as Disco** game folder.
2. Add or toggle your mods, import/edit custom songs if desired, and customize your language or appearance.
3. Click **Play** to launch the game.

## Build Instructions (From Source)
1. Install the [Rust toolchain](https://rustup.rs/) (`rustup` / `cargo`).
2. Open a terminal in the project root folder.
3. Run:
   ```bash
   cargo build --release
