# Controls, Mouse & Keyboard, DualSense & Trainer Guide

---

## 1. Mouse & Keyboard (`BOGDY_CONTROLS=auto|mnk|pad`)

Stock `bogdy` only supported keyboard-as-gamepad buttons with no mouse input. Our **Enhanced Fork (v2+)** adds Raw Input (`WM_INPUT`) mouse camera look, mouse triggers, scroll-wheel cycling, PC keyboard key-cap prompts, and customizable `controls.ini` keybinds.

### Capturing & Releasing the Mouse
- **Capture mouse:** Wait for startup shader compilation to finish, then **left-click inside the game window** (when no controller is active, or anytime when `BOGDY_CONTROLS=mnk`).
- **Release mouse:** **`F1`** (settings menu), **`F6`** or **`Alt+Tab`**.

### Default keys (Classic PC layout)

| Action | Key / mouse |
|---|---|
| Move | `W` `A` `S` `D` (at the wheel `W` / `S` are gas / brake) |
| Camera / aim | Mouse |
| Shoot / aim | Left / right button (or `X` / `Z`) |
| Run | `Shift` |
| Jump / handbrake | `Space` |
| Crouch | `Ctrl` |
| Melee | `B` |
| Interact / enter / exit | `F` or `E` |
| Weapon wheel | `Tab` |
| Cover | `Q` or middle button |
| Look behind | `C` |
| Pause / map and view | `Esc`, `P` / `V`, `M` |
| Settings menu | `F1` |

### Changing keys
Open **`F1`** and go to the **Keys & mouse** page: pick a control, press `Enter`, then the new key or mouse button (`Delete` unbinds, `Escape` cancels). Changes apply at once and are saved to `controls.ini`. The same page switches the layout (Classic / Modern), keyboard driving and resets the keys. Mouse sensitivity and inverted Y are on the **Controls** page. [`controls.example.ini`](controls.example.ini) lists the file's keys.

### Gamepad Button Remaps
Any gamepad button (XInput, SDL and PlayStation pads) can give the game another button: the F1 menu's **Controls** page has one entry per button (takes effect at once) and **Reset gamepad buttons** puts them all back. The same values can be set as `pad_a = B` ... in `controls.ini` (see the example file), in the settings file's `[controls]` section, or with `VICTORY_PAD_<BUTTON>` (environment wins, then the settings file, then `controls.ini`). The F1 menu itself always reads the buttons as they are. `VICTORY_PAD_REMAP=0` turns every remap off.

### Showing PC Key-Cap Button Prompts In-Game
With `BOGDY_PROMPTS=auto` (the default) and `BOGDY_CONTROLS=auto`, prompts follow the last device you used: key caps after a key, a mouse click or a deliberate mouse movement; PlayStation symbols after a DualSense/DS4; Xbox prompts after another pad. Prompts already on screen (doors, vehicle and quick-time prompts, cached hints) switch as soon as you change device. With `BOGDY_CONTROLS=mnk` or `pad`, `auto` is chosen once at start (key caps for `mnk` or when no controller is connected). `BOGDY_PROMPTS=xbox` (or `pad`) keeps the stock Xbox icons. To force key caps always, set in `Bogdy\bin\launch.ps1`:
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
