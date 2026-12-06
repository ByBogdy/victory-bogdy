# Controls, Mouse & Keyboard, DualSense & Trainer Guide

---

## 1. Mouse & Keyboard (`BOGDY_CONTROLS=auto|mnk|pad`)

Stock `bogdy` only supported keyboard-as-gamepad buttons with no mouse input. Our **Enhanced Fork (v2+)** adds Raw Input (`WM_INPUT`) mouse camera look, mouse triggers, scroll-wheel cycling, PC keyboard key-cap prompts, and customizable `controls.ini` keybinds.

### Capturing & Releasing the Mouse
- **Capture mouse:** Wait for startup shader compilation to finish, then **left-click inside the game window** (when no controller is active, or anytime when `BOGDY_CONTROLS=mnk`).
- **Release mouse:** Press **`F10`** (opens the settings overlay) or **`Alt+Tab`** out of the window.

### Default PC Keyboard & Mouse Bindings

| Action | Default Key / Mouse Button | Xbox Equivalent |
|---|---|---|
| **Move / Steer** | `W` `A` `S` `D` | Left Stick |
| **Camera Look / Aim** | **Mouse Movement** *(or `I` `J` `K` `L`)* | Right Stick |
| **Shoot / Accelerate (Gas)** | **Left Mouse Button** *(or `X`)* | Right Trigger (`RT`) |
| **Aim / Brake / Reverse** | **Right Mouse Button** *(or `Z`)* | Left Trigger (`LT`) |
| **Sprint** | `Left Shift` | `A` |
| **Confirm / Accept** | `Enter` | `A` |
| **Jump / Handbrake** | `Space` | `X` |
| **Reload / Cancel / Back** | `R` / `Backspace` | `B` |
| **Enter / Exit Vehicle** | `F` | `Y` |
| **Interact / Context** | `E` | D-Pad Right |
| **Weapon Wheel** | `Tab` / **Mouse Side Button 4** | Left Bumper (`LB`) |
| **Take Cover** | `Q` / **Mouse Side Button 5** | Right Bumper (`RB`) |
| **Cycle Weapons / D-Pad Left-Right** | **Mouse Scroll Wheel** | D-Pad Left / Right |
| **Crouch / Stealth** | `Left Ctrl` | Left Stick Click (`L3`) |
| **Look Behind** | `C` / **Middle Mouse Click** | Right Stick Click (`R3`) |
| **Phone / D-Pad** | `1` `2` `3` `4` *(or Arrow Keys)* | D-Pad Up / Down / Left / Right |
| **Camera Mode / View** | `V` | View / Select |
| **Pause / Map** | `Esc` / `P` / `M` | Menu / Start |
| **Bogdy Settings Menu** | **`F10`** | — |
| **Bogdy Performance Overlay** | **`F9`** | — |
| **Borderless Window Toggle** | **`Alt + Enter`** | — |

### Customizing Keybinds & Sensitivity (`controls.ini`)
`controls.ini` is **optional** (defaults work automatically without creating it). To customize bindings or sensitivity:
1. Copy [`docs/controls.example.ini`](controls.example.ini) into your main **`Bogdy\`** folder and rename it to **`controls.ini`** (next to `options.ini`).
2. Edit any key or sensitivity value and restart the game.

### Gamepad Button Remaps
Any gamepad button (XInput, SDL and PlayStation pads) can give the game another button: the F1 menu's **Controls** page has one entry per button (takes effect at once) and **Reset gamepad buttons** puts them all back. The same values can be set as `pad_a = B` ... in `controls.ini` (see the example file), in the settings file's `[controls]` section, or with `VICTORY_PAD_<BUTTON>` (environment wins, then the settings file, then `controls.ini`). The F1 menu itself always reads the buttons as they are. `VICTORY_PAD_REMAP=0` turns every remap off.

### Showing PC Key-Cap Button Prompts In-Game
To replace in-game Xbox controller icons with PC Keyboard key caps, set in `Bogdy\bin\launch.ps1`:
```powershell
$env:BOGDY_PROMPTS = 'keys'
```

---

## 2. PlayStation DualSense / DualSense Edge / DualShock 4

Enhanced `bogdy.exe` includes **native HID support** over **both USB and Bluetooth** — no third-party remappers needed!

1. **Close DS4Windows and Steam completely** before launching! Both tools intercept or create virtual Xbox controllers that conflict with native HID polling.
2. Connect your DualSense or DualShock 4 via USB or Bluetooth and launch `series-s.cmd` or `series-x.cmd`.
3. **PlayStation Prompts** (`Cross`, `Circle`, `Square`, `Triangle`, `L1`–`R2`, `Touchpad`) activate **automatically** when `BOGDY_PROMPTS=auto` detects a PlayStation controller.
4. **Adaptive Triggers** (`BOGDY_DS_TRIGGERS=1`) are enabled by default in `launch.ps1`.
5. **Optional Customization** (in `Bogdy\bin\launch.ps1`):
   - `$env:BOGDY_DS_LIGHTBAR = 'FF0080'` (hex RGB color, or `'off'` to turn off the LED bar)
   - `$env:BOGDY_DS_TRIGGER_RUMBLE = '1'` (mirrors game rumble motors onto adaptive triggers)
   - `$env:BOGDY_PROMPTS = 'xbox'` (if you prefer Xbox ABXY icons on a PlayStation pad)

---

## 3. Native `mods\` Loader & Trainers (WorldSmith / Z-ROX / Kerosene)

Enhanced `bogdy.exe` loads `.dll` and `.asi` mods natively at startup — no `xinput1_4.dll` proxy needed:

1. Create a **`mods`** folder inside your `Bogdy\` folder (`Bogdy\mods\`).
2. Drop your trainer `.dll` or `.asi` (e.g., `worldsmith.dll`) into `Bogdy\mods\`.
3. **Z-ROX Controller Hold (`BOGDY_TRAINER=1`):** When `BOGDY_TRAINER=1` is set, `bogdy.exe` maps the shared Z-ROX memory page (`0x5A52_4F58_0000`) so navigating the Z-ROX menu on a gamepad pauses D-Pad / A / B / LB / RB inputs in-game automatically.
4. Set `$env:BOGDY_NO_MODS = '1'` if you want to temporarily boot with all mods disabled.
