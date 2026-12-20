# HDR launch helper for Path of Exile 2

`hdr_launch.exe` starts a game only after Windows HDR has been confirmed enabled on the Titan display. This reproduces the reliable manual sequence: enable HDR first, then start the game.

## Build

From `windows/`:

```powershell
cargo build --release --bin hdr_launch
```

The helper is written to `target/release/hdr_launch.exe`.

## Usage

```powershell
hdr_launch.exe "D:\SteamLibrary\steamapps\common\Path of Exile 2\PathOfExileSteam.exe"
```

The game path must be absolute. Use the main game executable configured for PoE2 (`PathOfExileSteam.exe`), not the small `PathOfExile_x64Steam.exe` launcher.

The helper:

- leaves HDR unchanged if it was already enabled;
- enables HDR and waits up to 10 seconds for `query_hdr` to confirm it;
- does not start the game if HDR cannot be confirmed;
- restores SDR on exit only if the helper enabled HDR itself.

## Steam Launch Options

In Steam, open **Path of Exile 2 → Properties → General → Launch Options** and enter the absolute paths, for example:

```text
"C:\Path\To\hdr_launch.exe" "D:\SteamLibrary\steamapps\common\Path of Exile 2\PathOfExileSteam.exe"
```

Replace the helper path with the actual location of `hdr_launch.exe`.

## Auto Profiles interaction

Keep **Auto HDR** enabled for PoE2 when using this helper. Titan then excludes the monitor HDR register (`0x4A`) from the automatically applied picture profile, so the profile cannot undo the HDR state confirmed by the helper. Auto Profiles can still switch the other picture settings.

The helper and Titan use the same shared DisplayConfig HDR implementation in `windows/src/hdr.rs`.
