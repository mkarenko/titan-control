# Titan Control: FAQ

Questions and answers about the supported monitors, missing features, greyed-out settings and firmware. For
installation and usage see the [README](README.md); every VCP code is in [docs/p275mv_plus.md](docs/p275mv_plus.md).

- [Which monitors are supported?](#which-monitors-are-supported)
- [Why is there no light sensor switch?](#why-is-there-no-light-sensor-switch)
- [What can only be changed in the OSD?](#what-can-only-be-changed-in-the-osd)
- [Why can't I change brightness, colors or gamma?](#why-cant-i-change-brightness-colors-or-gamma)
- [Why are some settings greyed out?](#why-are-some-settings-greyed-out)
- [Why does DyDs switch Adaptive-Sync off?](#why-does-dyds-switch-adaptive-sync-off)
- [How do I tell the P275MV PLUS from the P275MV PLUS Enhanced?](#how-do-i-tell-the-p275mv-plus-from-the-p275mv-plus-enhanced)
- [What if the monitor shows another input (for example a console)?](#what-if-the-monitor-shows-another-input-for-example-a-console)
- [How do scenes work, and can a scene switch the input?](#how-do-scenes-work-and-can-a-scene-switch-the-input)
- [How do I fix or add a translation?](#how-do-i-fix-or-add-a-translation)
- [Which firmware do I have?](#which-firmware-do-i-have)
- [How do I update the firmware, and which file is for my monitor?](#how-do-i-update-the-firmware-and-which-file-is-for-my-monitor)
- [The Halo Control slider does not show the value from the OSD](#the-halo-control-slider-does-not-show-the-value-from-the-osd)
- ["Monitor not found"](#monitor-not-found)
- [Does it work on X11, GNOME or other desktops?](#does-it-work-on-x11-gnome-or-other-desktops)
- [Is it safe?](#is-it-safe)

## Which monitors are supported?

The app is made for the **Titan Army P275M\* series** and has been tried only on a **P275MV PLUS** (Enhanced). The other
models use the same manufacturer, controller family (Mstar) and, most likely, the same scheme of manufacturer
registers, but their codes have not been checked, so treat everything below as "probably works".

The app recognises the model from the name in the monitor's EDID (shown in *Monitor → Information → Model*) and offers
only what that model has. The EDID of the P275MV PLUS and of its Enhanced version carries the same name, `P275MV PLUS`,
so both are treated as one model. An unknown monitor keeps every setting.

| Model | Panel, zones | Mode | HDR | DyDs | RGB lighting | Light sensor (DDC) | USB hub / USB-C |
| --- | --- | --- | --- | --- | --- | --- | --- |
| P275MV | Fast IPS QD Mini LED, 576 | 4K 160 Hz | 1200 nits | no | no | no | yes (65 W) |
| P275MV-A | IPS QD Mini LED, 1152 | 4K 144 Hz / FHD 288 Hz | HDR1000 | yes | no | **yes** | no |
| P275MV PLUS (Enhanced) | Fast IPS QD Mini LED, 1152 | 4K 160 Hz / FHD 320 Hz | HDR1000 | yes | yes | no | yes (65 W) |
| P275MV MAX | Fast IPS QD Mini LED, 2304 | 4K 170 Hz / FHD 340 Hz | HDR1400 | yes | yes | no | yes (90 W) |
| P275MR | Fast IPS QD Mini LED, 576 | WQHD 180 Hz | 1000–1200 nits | ? | ? | ? | ? |
| P275MS | Fast IPS QD Mini LED, 576 | WQHD 240 Hz | 1200 nits | no | no | no | no |
| P275MS+ | Fast IPS QD Mini LED, 1152 | WQHD 320 Hz | HDR1000 | yes | yes | **yes** | no |

What the app does with it: it hides DyDs (and the DyDs picture modes), the Lighting page and the USB settings on
the models that do not have them, and shows a **Light sensor (DDC)** switch only on models with a DDC-controllable
sensor. `?` means unknown: nothing is hidden. The table comes from the manufacturer's and retailers' pages and
reviews (October 2026)
and from the owner's notes. It is **not verified on the other models**, so a wrong row only costs a hidden setting:
choose another model in *Information* to get it back, and please tell us (or edit `src/models.rs`) if a row is wrong.

The **light sensor switch** writes code `DA` (the code the manufacturer's tool uses). The P275MV PLUS has an ambient
light sensor, but this firmware does not provide a reliable DDC/CI switch or state read for it; use the monitor OSD.

Basic MCCS settings such as brightness and contrast work on most monitors.

## Why is there no light sensor switch?

The firmware does not offer a reliable DDC/CI switch or state read for it.

- The manufacturer's Windows tool (VIEW MORE WIDGET 1.0.2.8) has a Light Sensor page that writes VCP `DA`. On this
  monitor `DA` is an empty register and writes do nothing, so the tool hides the page too.
- About 120 unused codes were also tried; none switched the sensor.
- A read-only probe on the P275MV PLUS did not find a stable on/off state in `DA`; `02` and `52` only reported OSD
  and brightness changes.

The sensor can only be turned on and off in the OSD. While it is on, brightness may follow the sensor; a manual
brightness write can be temporary and may be overridden by the monitor's automation.

## What can only be changed in the OSD?

These settings exist on the monitor but cannot be changed (or fully changed) from a computer:

| Setting | Why it is not in the app |
| --- | --- |
| Light sensor | No working DDC/CI code (see above); only its effect, the brightness change, is visible |
| Brightness mode (Normal / Highlight) | No DDC/CI code |
| Screen mode (Wide / 2K / FHD / 3K / 3K Wide) | No DDC/CI code; it changes the resolution and the picture size |
| Full Game: sPX | Over DDC/CI the monitor accepts only Wide and 25" |
| Night Vision in the magnifier | DDC/CI code unknown |
| Break reminder interval | Over DDC/CI only on (30 min) and off; the app shows the interval chosen in the OSD |
| Game Rush, alignment lines | Have DDC/CI codes, but the app leaves them out |

Some features of the manufacturer's tool do not exist in this monitor's firmware at all:

- **DyDs/ULL Pulse, DyDs/LD Pulse and 3D mode** are for newer models. "DyDs Pulse" on this monitor is just the
  DyDs/ULL FPS and DyDs/LD picture modes.
- **Display Application** (MCCS `DC`) works over DDC/CI but is not in the OSD, so the app leaves it out.

The [code reference](docs/p275mv_plus.md#not-available-over-ddc) has the details.

## Why can't I change brightness, colors or gamma?

Each picture mode has a **Default** variant (factory values, locked) and a **Custom** variant (your values). Switch
*Mode settings* to *Custom* on the *Picture mode* page. That page holds what the OSD keeps per profile (Profile →
Custom): brightness, contrast, saturation, hue, color temperature, gamma, sharpness, Low Blue Light, Color Enhance,
CR Enhance, Shadow Balance, Night Vision, Super Resolution, Dynamic OD, local dimming, Halo Control and DyDs. HDR and
DCR can be changed in any profile.

## Why are some settings greyed out?

The monitor enforces rules between settings, and the app follows them:

- PIP/PBP turns off DCR, HDR, Adaptive-Sync, DyDs and the game overlays. Its source, audio source, position and
  size are greyed out while PIP/PBP is off.
- Full Game 25" turns off Adaptive-Sync, DyDs, Dynamic OD, the magnifier and HawkEye.
- DCR excludes local dimming. Halo Control needs local dimming.
- The magnifier does not work while Adaptive-Sync is on (HawkEye does), and the magnifier and HawkEye exclude each
  other.
- Color Enhance sets the saturation itself: with Color Enhance above 0 the saturation sliders are locked and show
  the values for that level.
- The 21:9 aspect ratio needs a wide Full Game screen mode (such as 3K Wide), which the monitor does not accept over
  DDC, so it is always greyed out.
- With firmware 2025-09-20 and HDR on, the monitor locks brightness, contrast, DCR, Low Blue Light, Color Enhance,
  CR Enhance, Shadow Balance, RGB output range, the picture mode, and turning local dimming off. DyDs, Night Vision
  and the magnifier are locked while Adaptive-Sync is off.

## Why does DyDs switch Adaptive-Sync off?

On firmware 2024-12-11 the monitor allows DyDs only without Adaptive-Sync. Firmware **2025-09-20 (Enhanced only)**
adds VRR to DyDs, so both can stay on; with Adaptive-Sync on, only ULL 1–3 are offered. After updating, select
*2025-09-20* under *Monitor → Information*.

## How do I tell the P275MV PLUS from the P275MV PLUS Enhanced?

Only the Enhanced (增强版) version has the picture modes **DyDs/ULL FPS** and **DyDs/LD** in its OSD (*Profile*).
If your monitor has them, it is the Enhanced one; if the list ends at DCI-P3, it is the regular one.

This distinction comes from the author's own observation, not from the manufacturer, so treat it as a hint and not as
a guarantee. Also look at the label on the back of the monitor and at the box (Enhanced is sold as "增强版"). If you are
not sure, do **not** flash firmware: see [firmware/](firmware/README.md).

## What if the monitor shows another input (for example a console)?

While the monitor shows another input, it does not answer DDC/CI on the cable of this computer (a limit of the
monitor, not of the app). Titan Control then shows a banner ("The monitor does not answer"), greys the settings out
and checks the monitor from time to time (every 3 s at first, then every 30 s at most, one short read each time). It
connects again by itself once you switch the monitor back to this computer; opening the window or the refresh button
checks at once. The same happens when the app starts while the monitor shows the console.

Switching the input **from** the PC to the other input works, but switching back does not: use the monitor's buttons
(a custom button can be set to change the input). See also [docs/p275mv_plus.md](docs/p275mv_plus.md#not-available-over-ddc).

## How do scenes work, and can a scene switch the input?

A scene is a saved set of settings (*Scenes → Save the current settings as a scene…*). Applying it writes the
settings in an order the monitor accepts: the picture mode first (it loads a profile), HDR off before the settings
it locks and HDR on last, DCR off before the settings it excludes, Adaptive-Sync before DyDs. Use the pencil to rename
a scene, change its input or delete it, and the save icon to replace its values with the current ones. The
tray menu lists the scenes too.

A scene can **switch the input as its last step** (for example to HDMI 1 for a console). Switching works only in one
direction from the PC: afterwards the monitor does not answer DDC from this computer, so the way back needs the
monitor's buttons (see the previous answer). Scenes that stay on the same input have no such limit.

Not part of a scene: the hue/saturation axes and RGB gains, Output Range, PIP, and the OSD settings.

## How do I fix or add a translation?

The window texts are written in Polish in `src/ui/window.blp` and translated through English: `src/ui/translate.rs`
maps Polish → English, and every other language has a file `src/lang/<code>.tsv` with one line per English text
(`English<TAB>translation`). The translations other than English and Polish were made by a language model and have not
been checked by native speakers, so mistakes are likely. To correct one, edit the line in the file of that language
(`de`, `fr`, `ja`, `pt_BR`, `zh_TW`...) and send a pull request. A test checks that all languages have the same lines. A
text without a line in a language simply stays in English. A new language needs a file, an entry in
`src/i18n.rs` (`LANGUAGES` and `TABLES`) and a native name there; the OSD of the monitor offers the same 22 languages
the app has.

The layout direction (Arabic is right-to-left) and the language of GTK's own texts (such as the search field) are
taken when the app starts, so after changing the language in Preferences restart the app to get them too.

## Which firmware do I have?

The regular OSD and DDC/CI both report only **5.1.1** (the USB firmware version, the same across packages). To read the
exact firmware version, build date and controller directly on the monitor, open the **factory service menu**:

1. Set **Brightness** to **`88`**.
2. Press and hold the **down button** on the monitor for **5 seconds or more**.
3. The menu appears in the top-left corner and shows `FW: M001`, the **date** (`20250612`, `20250920`, etc.), the
   controller (e.g. `MT9802`), `Panel`, and `LD FW`. Select **Exit** without changing other items.

Without opening the service menu, you can also tell the **2025-09-20** firmware by these signs:

- the OSD lets you use DyDs together with Adaptive-Sync;
- you have **three custom buttons** and one of the options is switching the brightness mode (**Normal / Highlight**).

The second sign is the author's own observation, not something the manufacturer documents, so treat it as a hint and
not as a guarantee. If in doubt, assume the older firmware and choose *2024-12-11* in the app.

## How do I update the firmware, and which file is for my monitor?

The packages, translated instructions, factory-menu check and warnings are in [firmware/](firmware/README.md). In short:

- `P275MV_PLUS_M001_20241211_5.1.1.bin`: regular P275MV PLUS.
- `P275MV_PLUS_EUR_M001_20250612_V1.0.1.bin`: European (EUR) P275MV PLUS (`MT9802` / `M270QAN07.6`), latest official
  build recommended by support for EUR units (without the simultaneous VRR + DyDs fix); flashed on Windows via
  `WinISP.7z`.
- `P275MV_PLUS_Enhanced_M001_20250920_5.1.1.bin`: **P275MV PLUS Enhanced only.** The manufacturer warns that it
  must not be used on the P275MV, the regular P275MV PLUS or any other model.

To update:

1. Use a FAT32 USB stick with a single partition of **at most 4000 MB** (and more than 1 GB). A larger partition is
   not accepted by the monitor, so the update will not start: on a bigger stick create a 4000 MB partition and leave
   the rest unused. Copy the file to it and rename it to `MERGE.bin`.
2. Plug the stick into the monitor's USB-A port closest to the USB-B port.
3. Run *Factory Reset*, then *System Settings → Software Update → USB Update* in the OSD.
4. Do not cut the power until the update has finished and the monitor has restarted.

## The Halo Control slider does not show the value from the OSD

The monitor accepts Halo Control writes but always reports the same value when read. The app therefore shows the
last value it wrote itself.

## "Monitor not found"

- Check that your user can open `/dev/i2c-*` ([I2C access](README.md#2-i2c-access)).
- Check that `ddcutil detect` (if installed) lists the monitor.
- DisplayPort and USB-C work best. With some GPUs and drivers DDC/CI over HDMI is unreliable.
- The monitor briefly stops answering every few seconds; the app retries, so a slow first read is normal.

## Does it work on X11, GNOME or other desktops?

Monitor control works on any desktop. Changing the display mode is supported on KDE Plasma and COSMIC (Wayland);
system HDR sync and the wallpaper preview need KDE Plasma. The tray needs StatusNotifierItem support.

## Is it safe?

The app never sends writes known to be harmful: picture profile 0, VCP `F0` (turns the monitor off), and
unconfirmed power modes. Resets and power off ask for confirmation. Every write is read back, and settings the
monitor rejects jump back to the real value.
