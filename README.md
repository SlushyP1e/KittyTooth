<p align="center"><img src="src-tauri/icons/128x128.png" width="96" alt="KittyTooth logo"></p>

<h1 align="center">KittyTooth</h1>

<p align="center">Your Bluetooth heart rate, live on your VRChat avatar.</p>

KittyTooth is a small Windows desktop app that reads heart rate from any standard Bluetooth LE
sensor (chest straps, armbands, watches in broadcast mode) and sends it over **OSC** to VRChat
and other OSC apps. It works with avatars built for **HRtoVRChat**, **Iron Heart** and
**VRCOSC** out of the box, has its own richer parameter set, a VRChat chatbox mode, a
beat-synced heart, and an OBS overlay.

![Live screen](docs/screenshots/live.png)

<table>
<tr>
<td><img src="docs/screenshots/devices.png" alt="Devices screen"></td>
<td><img src="docs/screenshots/osc.png" alt="OSC screen"></td>
</tr>
<tr>
<td><img src="docs/screenshots/live-light.png" alt="Light theme"></td>
<td><img src="docs/screenshots/settings.png" alt="Settings screen"></td>
</tr>
<tr>
<td><img src="docs/screenshots/source-pulsoid.png" alt="Source page with Pulsoid and a backup"></td>
<td><img src="docs/screenshots/osc-log.png" alt="OSC live log"></td>
</tr>
<tr>
<td><img src="docs/screenshots/history.png" alt="History page"></td>
<td><img src="docs/screenshots/history-session.png" alt="A saved session with graphs, zones and alerts"></td>
</tr>
</table>

<sub>Screenshots are generated automatically by Playwright against the built-in demo sensor
(`npm run screenshots`), so the values shown are simulated.</sub>

## Features

* **Any standard BLE heart rate sensor** (Heart Rate Service 0x180D): Polar, Garmin, Coospo,
  Wahoo, Amazfit/Xiaomi and Galaxy Watch broadcast modes. Battery and body location when
  available. See [docs/DEVICES.md](docs/DEVICES.md).
* **Six heart rate sources**: Bluetooth LE (default), **ANT+** (USB stick), **Pulsoid**,
  **HypeRate**, **OSC input** (relay from another app) and a demo strap. One is active at a time; switching is instant.
  Optional **fallback**: if the main source goes quiet, a backup takes over and hands back
  when the main one recovers.
* **Set and forget**: remembers your sensor, connects on launch, reconnects forever with
  back-off (1, 2, 4, 8, 10 s...) until you press Disconnect, detects stale data.
* **Clean data**: rejects impossible values and one-off spikes, optional smoothing, session
  min/avg/max, HRV (RMSSD, 30 s), heart rate zones.
* **Real heartbeats**: beat events follow the sensor's RR intervals (or BPM if it has none); the
  Live page says which (*beats from sensor* / *beats from bpm*) and how often new readings
  arrive (*new reading every 1.0 s · <1 ms to VRChat*).
* **OSC presets**: KittyTooth, HRtoVRChat compatible, Iron Heart compatible, VRCOSC compatible,
  or fully custom. Multiple targets, OSCQuery discovery of VRChat, keepalive, strict 20 msg/s
  cap per target.
* **Avatar-aware**: reads your current avatar's parameters live from VRChat's per-avatar OSC
  config and output log (OSCQuery is the fallback) and only sends the ones it has. The OSC page
  shows every parameter live, whether your avatar has it (and with the right type), and the
  current zone, which makes avatar setup easy to check.
* **Triggers**: Bools that switch on above a BPM or zone, so your avatar can blush, sweat or
  steam when your heart rate climbs.
* **VRChat chatbox** with a template (`{hr} bpm {heart}`), 2 s minimum interval, silent mode.
* **Heart rate alerts** (Settings → Alerts): high and low limits, a wait so one spike doesn't set
  them off, and reminders while it lasts. Shows a desktop notification, a chime (rising = high,
  falling = low), a banner and a glowing mini window, and can post the warning to your VRChat
  chatbox so friends nearby see it. A *Test alert* button tries it out. Not a medical device.
* **Session history** (History page): every session is saved on your computer while heart rate
  data comes in, about one reading per second plus beat intervals and any alerts. Look back at the
  full graph with alert markers, time in each zone and HRV over time, export a session as CSV
  (for example to show a doctor) or delete it. Keep sessions for 30 days, 90 days, a year or
  forever, with a space limit. **Nothing is uploaded**: sessions never leave your PC.
* **SteamVR overlay** (optional, Settings → SteamVR): your BPM as a wrist watch or in view inside a
  PC VR headset, red for a high alert and amber for a low one, plus a heartbeat-like controller
  buzz when an alert fires. Off by default; does nothing if SteamVR isn't installed.
* **Discord Rich Presence** (optional, Settings → Discord): your profile shows *Playing KittyTooth*
  with your live BPM, zone, how long it's been open and a *Get KittyTooth* button. Talks only to
  the Discord app on your PC.
* **Streaming**: always-on-top mini window and a transparent OBS browser source.
* **Tray app**: the tray icon shows your live BPM; KittyTooth keeps sending while minimized.
* Dark/light theme, accent color, springy animations (Settings → Appearance → Motion: on, reduced
  or follow Windows), keyboard accessible.
* **Searchable settings**: type in the search box on the Settings page (or press Ctrl+F) to filter
  every setting, with links to settings that live on other pages.

## Install

Download from the [latest release](../../releases/latest):

| File | What it is |
|---|---|
| `KittyTooth_<version>_x64-setup.exe` | Installer (per-user, no admin needed). Recommended. |
| `KittyTooth_<version>_x64_portable.exe` | Portable app: run it from anywhere. Needs the WebView2 runtime, which Windows 11 already has. |
| `KittyTooth_<version>_amd64.AppImage` | Linux build (bonus). |
| `SHA256SUMS.txt` | Checksums for all files. |

Requirements: Windows 10/11 with Bluetooth 4.0+ (built-in or a USB dongle).

KittyTooth checks for new versions on launch and every 6 hours (turn it off in Settings →
Updates). The installer and AppImage update in place with one click; the portable exe links
you to the release page. Nothing installs without asking.

## Resource usage

KittyTooth is two parts, and you can see both in Task Manager:

| Process | What it does | RAM | CPU |
|---|---|---|---|
| **KittyTooth** | Bluetooth, heart rate processing, OSC, OBS overlay server | ~9 MB | ~0% |
| **WebView2: KittyTooth** (under *WebView2 Manager*) | The window you see | ~95 MB | ~1% |
| **WebView2 Manager** (whole group, including the line above) | Microsoft's shared browser engine that draws the window | ~175 MB | ~1-8% while the window is open |

Measured on Windows 11 with v1.1.0, window open on the Live screen with a heart rate coming in.
CPU in the WebView2 group depends on what's on screen: the live graph and animations cost a few
percent while visible.

* **The part that matters for VRChat is tiny.** Everything time-critical (sensor → OSC) runs in
  the ~9 MB KittyTooth process, independent of the window.
* **Close the window to the tray** (the default when you press X) and the page stops drawing, so
  its CPU drops to near zero. WebView2 keeps its memory so the window reopens instantly.
* **Want lower CPU with the window open?** *Settings → Appearance → Motion → reduced* turns the
  animations off. The ~170 MB of WebView2 is the cost of having a window at all; it is freed only
  when you quit from the tray (which also stops sending to VRChat).

## Quick start

1. **Put on your sensor.** Wet the strap's electrodes, or turn on *heart rate broadcast* on your watch.
2. **Open KittyTooth → Devices** and click **Connect** next to your sensor. It's remembered from now on.
3. **In VRChat, enable OSC**: Action Menu → Options → OSC → *Enabled*.
4. **Pick the preset your avatar uses** under **OSC** (KittyTooth, HRtoVRChat, Iron Heart or
   VRCOSC) and press **Send test sweep** to watch your avatar react, even without wearing the
   strap.

No sensor yet? Click **Try the demo strap** on the Live screen.

## Heart rate sources

Pick one on the **Source** page. The Live screen shows which one is feeding readings
(`ble`, `ant`, `pulsoid`, `hyperate`, `osc`, `demo`), and readings a source can't provide (HRV,
battery, skin contact) show as *not available from this source* rather than 0.

| Source | What you need | Provides |
|---|---|---|
| Bluetooth | A strap or watch in broadcast mode, picked on **Devices** | HR, RR/HRV, battery, contact |
| ANT+ | A USB ANT+ stick (Garmin USB2 / USB-m or a clone) and a strap or watch broadcasting ANT+ HR. On Windows the stick needs the WinUSB driver (see below) | HR, RR/HRV, battery (most straps) |
| Pulsoid | A Pulsoid access token: press **Get token** (opens pulsoid.net/ui/keys, BRO plan or trial), paste it | HR, monitor battery |
| HypeRate | Your HypeRate device ID (shown in the HypeRate app) | HR |
| OSC input | Another app sending an int or float to KittyTooth's port (default `9010`, address `/avatar/parameters/HR`) | HR |
| Demo | Nothing | Everything (simulated) |

Tokens and keys are stored in the **Windows Credential Manager** (service `KittyTooth`), never
in `config.json`. They are masked in the UI, never logged, and left out of *Copy diagnostics*.
Network sources reconnect with the same back-off as Bluetooth; a rejected token, key or device
ID stops retrying (with a plain-language message) until you change it.

**ANT+**: KittyTooth pairs with the first ANT+ heart rate monitor it hears. ANT+ sends the time
of every beat, so KittyTooth works out RR intervals and HRV even for Garmin watches (e.g. Fenix,
Forerunner with *Broadcast Heart Rate*), which send no RR over Bluetooth. Only one program can use
the stick at a time: close Garmin Express, Zwift and similar apps first. On Windows the stick must
use the **WinUSB** driver: run [Zadig](https://zadig.akeo.ie), choose *Options → List All Devices*,
pick the ANT USB stick, select *WinUSB* and press *Replace Driver*. See
[docs/DEVICES.md](docs/DEVICES.md#ant).

**Fallback**: turn on *Fall back to a backup source*, pick the backup and how many seconds the
main source may be quiet. The backup stays connected so it can take over instantly; KittyTooth
switches back once the main source has delivered steadily for 3 seconds.

## Avatar setup

Full address/type/range tables are in [docs/PARAMETERS.md](docs/PARAMETERS.md).

### KittyTooth preset (new avatars)

Add these to your avatar's *Expression Parameters* (only the ones you use; mark them *not
synced* if only you need them, *synced* if others should see them):

| Parameter | Type | Range | Use it for |
|---|---|---|---|
| `KittyTooth/HR` | Int | 0-250 | Number displays |
| `KittyTooth/Ones`, `Tens`, `Hundreds` | Int | 0-9 | Digit textures (`Hundreds` is 0-2) |
| `KittyTooth/Normalized` | Float | 0-1 | Blend trees, gauges, color ramps (0 at 40 bpm, 1 at 200 bpm by default) |
| `KittyTooth/Percent` | Float | 0-1 | Fraction of your max heart rate |
| `KittyTooth/BeatPulse` | Bool | | `true` for 100 ms on each beat: trigger a "thump" animation |
| `KittyTooth/Beat` | Bool | | Toggles every beat; cheaper to sync than `BeatPulse` |
| `KittyTooth/Connected` | Bool | | Hide the display when there is no live reading |
| `KittyTooth/Zone` | Int | 0-5 | Change colors by training zone |
| `KittyTooth/Alert` | Int | 0-2 | Flash, tint or show an icon on a heart rate alert (0 none, 1 high, 2 low), so you see it in VR |
| `KittyTooth/HRV` | Float | 0-1 | RMSSD, 0-200 ms mapped to 0-1 (estimated from heart rate when the sensor sends no beat intervals) |
| `KittyTooth/Battery` | Float | 0-1 | Sensor battery, only sent when the sensor reports it |

All parameters live under `/avatar/parameters/`. Every type and range is the same in every
heart rate source.

Tip: VRChat syncs at roughly 5-10 updates/s, so for remote players prefer the `Beat` toggle
and drive the animation locally rather than relying on the 100 ms `BeatPulse`.

### What gets sent, and when

* Default target: VRChat on `127.0.0.1:9000`. Change the host and port (or add more targets)
  on the **OSC** page; with *Use VRChat's port from OSCQuery* on, KittyTooth follows VRChat's
  port automatically.
* Only parameters your current avatar has, with matching OSC types, are sent to VRChat once
  KittyTooth has read the avatar from VRChat's OSC config or OSCQuery. Switching avatars pauses
  output while the new avatar is read; if the read fails or no avatar source is available,
  everything is sent as before. For VRChat targets, an unambiguous avatar profile automatically
  selects the matching preset, while mixed or unclear profiles keep the manual preset.
* A value is sent when it changes, plus a 1 s keepalive so VRChat picks it up after an avatar
  change or a late OSC enable. Never more than 20 messages per second per target; beats go
  first when the budget is tight.
* **When the sensor disconnects** (link lost, strap off, or no valid reading for the stale
  timeout, 5 s by default) the connection flags are sent as `false` once. The other values
  keep their last value, or are zeroed if you pick *When the sensor disconnects → Send 0* on
  the OSC page. Nothing else is sent until readings return.
* Quitting KittyTooth sends `Connected = false` before it closes.

### Triggers (blush, sweat, steam)

On the **OSC** page under **Triggers**, press **Add trigger**, name it (for example
`KittyTooth/Blush`) and pick *on at 120 bpm* or *on at zone 4*. Add a **Bool** with the same
name to your avatar's Expression Parameters and use it in your animator. It turns on at the
threshold, off again 3 bpm below it, and always off when there's no reading. **Send test sweep**
runs from 60 to 180 bpm, so you can watch each trigger switch on your avatar.

### Checking your avatar

With VRChat running and OSC on, the **OSC** page's **Avatar** section lists every parameter
KittyTooth sends with its live value: *on avatar*, *skipped* (your avatar doesn't have it, so it
isn't sent), or *avatar: float* when your avatar declares a different type than KittyTooth sends
(fix the type in your Expression Parameters). *All parameters on this avatar* shows everything
VRChat reports. Turn off *Only send what the avatar has* to always send everything.

![OSC page: avatar preview](docs/screenshots/osc-avatar.png)

### HRtoVRChat preset (existing HRtoVRChat avatars / prefab)

Select **HRtoVRChat compatible**. KittyTooth sends `HR`, `onesHR`, `tensHR`, `hundredsHR`,
`isHRConnected`, `isHRActive`, `isHRBeat`, `HeartBeatToggle`, `HRPercent`, `FullHRPercent`
exactly like HRtoVRChat_OSC, including its 0-255 percent range. No avatar changes needed.

### Iron Heart preset (avatars / prefabs built for iron-heart)

Select **Iron Heart compatible**. KittyTooth sends iron-heart's default parameters: `HR`,
`floatHR`, `isHRConnected`, `isHRReconnecting`, `HRBattery`, `HRBatteryFloat`,
`HeartBeatToggle`, `isHRBeat`, `HRTwitchUp`, `HRTwitchDown` and `HRActivity`. This is also a
good choice for the **PIXEL PULSE** pendant and other prefabs that read a plain `HR` integer.
`RRInterval` is not sent (upstream marks it local-debugging only, and its values exceed
VRChat's 0-255 Int range).

### VRCOSC preset (existing VRCOSC Heartrate avatars)

Select **VRCOSC Heartrate compatible**. KittyTooth sends `VRCOSC/Heartrate/Enabled`, `Connected`,
`Value`, `Normalised`, `Average`, `Units`, `Tens`, `Hundreds` and `Beat`, with the same types
as VRCOSC (the digit parameters are floats, digit ÷ 10). Don't run VRCOSC's Heartrate module
at the same time.

### Custom

Choose **Custom** and map any value (BPM, digits, zone, HRV, beat, ...) to any address and
type. Bare names get the `/avatar/parameters/` prefix.

### OBS overlay

Settings → OBS overlay shows a URL like `http://127.0.0.1:9123/overlay`. Add it in OBS as a
*Browser source* (transparent background). Options: `?size=120`, `?color=ff6fa8`, `?text=ffffff`,
`?hide=1` (hide when disconnected), `?unit=0`.

## SteamVR overlay and controller buzz

Desktop notifications don't reach you inside a headset, so KittyTooth can show your heart rate in
SteamVR itself. Turn it on in **Settings → SteamVR**:

* **Show overlay**: a small card with the cat-head logo and your BPM, in the app's colours. Put it
  on your **left wrist** or **right wrist** as a watch (on your forearm just behind the
  controller: raise your arm and turn your wrist to look at it, like XSOverlay's or OVR Toolkit's
  watch) or **in view** (always visible, a little below eye level). *Watch face* puts it on the
  back or the inside of your wrist and *Watch position* moves it nearer your hand or further up
  your arm. Choose the size and opacity. During a heart rate alert it turns **red** (high) or **amber** (low) and says
  *HIGH* or *LOW*.
* **Fade when not looking** (on by default, wrist only): like a watch, the wrist overlay fades in
  when you look at it and out when you look away. *Look angle* sets how close to the middle of
  your view it has to be (narrow, normal, wide). Alerts always show, wherever you look.
* **Buzz on alerts**: a short double pulse, like a heartbeat, on the left, right or both
  controllers when an alert fires and on each reminder. It follows your *Alerts* settings, so turn
  alerts on first. *Test alert* tries both the red overlay and the buzz.

KittyTooth never starts SteamVR. While SteamVR isn't running it says *SteamVR not running* and
connects by itself within a few seconds of SteamVR starting; when you quit SteamVR it lets go
cleanly. It talks to SteamVR on its own thread, so OSC to VRChat is never held up. Works with any
SteamVR headset (Index, Vive, Quest via Link or Virtual Desktop, Pico, ...) on Windows or Linux.

## Discord

Turn on **Settings → Discord** and, with the Discord desktop app open, your profile shows
*Playing KittyTooth* with your heart rate (for example *❤️ 82 bpm*, *Zone 2 · Polar H10*), how long
KittyTooth has been open, and a *Get KittyTooth* button linking here. Zone, sensor name and the
button can each be turned off. It updates about every 10 seconds (Discord's limit) and clears when
you quit. KittyTooth talks only to the Discord app on your PC; it never logs in to Discord.

## FAQ

**KittyTooth says "Bluetooth is turned off" / "No Bluetooth adapter".**
Turn Bluetooth on in *Settings → Bluetooth & devices*. If the toggle is missing, your PC has no
working Bluetooth: check Device Manager (update or reinstall the Bluetooth driver) or plug in a
Bluetooth 4.0+ USB dongle. KittyTooth notices when the adapter comes back and reconnects.

**My strap doesn't show up in the list.**
* Chest straps only advertise while worn: wet the electrodes and put it on.
* It may be connected to something else (phone app, Zwift, bike computer, watch). Disconnect it there.
* Watches must be in *broadcast heart rate* mode.
* Toggle *Show all devices*: some sensors don't advertise the heart rate service until connected.

**It connects, then says "Sensor not responding" or "Sensor is busy".**
Another app or device is holding the connection. If you paired the strap in Windows for another
app, remove it in *Bluetooth & devices* and connect from KittyTooth instead. A dongle on a USB 3
port right next to the PC can suffer interference: try a USB 2 port or an extension cable.

**VRChat doesn't receive anything.**
* OSC must be enabled in VRChat (Action Menu → Options → OSC). After changing avatars, use
  *OSC → Reset Config* in VRChat if parameters were added to an avatar later.
* Check the **OSC** screen: the live log shows every message sent and the target address.
* The avatar must have parameters with exactly the names of the preset you picked.
* If you changed VRChat's OSC port (`--osc=` launch option), either keep *Use VRChat's port from
  OSCQuery* on or enter the port manually.
* Running another heart rate app at the same time can overwrite the same parameters.
* The **Avatar** section on the OSC page shows which parameters your avatar has. If one you
  expect says *skipped*, its name doesn't match exactly (names are case sensitive); *avatar:
  float* or similar means the type in your Expression Parameters is different.

**Windows Firewall / antivirus.**
KittyTooth only sends UDP to `127.0.0.1:9000` by default and its OSCQuery and overlay servers
listen on loopback only, so Windows Firewall shouldn't prompt. If you send to another PC (e.g.
a Quest on Wi-Fi or a second PC), allow KittyTooth through *Windows Defender Firewall → Allow an
app* for private networks, and make sure both devices are on the same network.

**Does it work with Quest standalone?**
Yes, if the Quest runs VRChat with OSC enabled: add a target with the Quest's IP address and
port 9000.

**HRV says "estimate" (or "this sensor doesn't send beat intervals").**
HRV is worked out from the time between beats (RR intervals). Garmin watches (Fenix, Forerunner,
Venu...) and many optical bands don't send those over Bluetooth, only the BPM. Then KittyTooth
estimates HRV from your heart rate for your avatar (HRV falls as heart rate rises) and labels it
*estimate*; it isn't a measurement and isn't saved to History (turn it off under Settings →
Heart rate). For measured HRV, use the watch's ANT+ broadcast with a USB ANT+ stick (ANT+
includes beat timing) or a chest strap such as a Polar H10.

**Is the heartbeat on my avatar real?**
With any real sensor it is worked out from your data, never a canned animation. The Live page
says how: *beats from sensor* follows the real gap between your beats as the sensor reports it
(about a second behind); *beats from bpm* spaces beats evenly from your live heart rate, for
sources that send only BPM. Only the demo sensor and *Send test sweep* are simulated.

**Who sees heart rate alerts?**
Only you, unless you turn on *Show in VRChat chatbox*: then the alert text appears above your
avatar for everyone nearby. Alerts are a reminder, not a medical device. If the desktop
notification doesn't appear with the portable exe, install KittyTooth once with the setup exe
(Windows only shows notifications from apps it knows), or rely on the sound and chatbox.

**Is my heart rate history private?**
Yes. Sessions are stored only on your PC, in `%LOCALAPPDATA%\app.kittytooth.desktop\sessions\`
(one small text file per session), and KittyTooth never uploads them anywhere. A session starts
when valid readings start and ends after about three quiet minutes, on *Reset session*, or when
you quit; sessions under 30 seconds aren't kept. Turn off *Save sessions* on the History page to
stop recording, and delete any session there. *Export CSV* writes a copy only where you choose,
with the columns `timestamp` (UTC), `elapsed_s`, `bpm`, `raw`, `rr_ms`, `zone` and `alert`.
KittyTooth is not a medical device, so treat the numbers as a helpful record, not a diagnosis.

**How do I see my heart rate or alerts inside my headset?**
Turn on *Settings → SteamVR* (PC VR through SteamVR only). If the status says *SteamVR not found*,
SteamVR isn't installed; *SteamVR not running* means start it and KittyTooth connects by itself.
If the wrist overlay doesn't appear, check that controller is on (it hides while the controller is
off), or switch to *in view*. If you feel no buzz, make sure heart rate alerts are on and try
*Test alert*. On Quest standalone (no PC), there is no SteamVR: use *Show in VRChat chatbox* for
alerts instead.

**Where are my settings and logs?**
`%APPDATA%\app.kittytooth.desktop\config.json` and `%LOCALAPPDATA%\app.kittytooth.desktop\logs\`.
*Settings → Copy diagnostics* copies everything useful for a bug report.

## Development

```bash
npm ci
npm run tauri dev          # app with hot reload
npm run dev                # UI only, in the browser with the simulated sensor
cargo test --workspace     # Rust unit + integration tests (mock sensor → UDP listener)
npm run check && npm run lint && npm test && npm run e2e
npm run screenshots        # regenerate README screenshots
npm run tauri build        # release build (installer on Windows, AppImage on Linux)
```

Linux needs `libwebkit2gtk-4.1-dev libdbus-1-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev`.

The HypeRate source needs a developer API key. Builds read it at compile time from
`KITTYTOOTH_HYPERATE_KEY` (CI passes the `HYPERATE_API_KEY` repository secret); without it,
users paste their own key on the Source page. Never commit a key.
Releases and the one-time update signing setup: [docs/RELEASING.md](docs/RELEASING.md).
Architecture and milestones: [PLAN.md](PLAN.md). Design decisions: [DECISIONS.md](DECISIONS.md).
Requirement coverage: [CHECKLIST.md](CHECKLIST.md).

### Reclaiming disk space

Tauri builds are big: dev, test and release cycles grew `target/` to about 8 GB on one
machine. The profiles in `Cargo.toml` already trim debug info to keep it smaller, but when
you're done working in the repo — after a release, or before archiving it — delete
`target/` (or run `cargo clean`) plus the local `test-builds/`, `out/` and `build/`
folders of stale installers and test builds. CI and the next build regenerate what they
need; the only cost is recompiling from scratch, so leave the cache alone while iterating.

## License

[MIT](LICENSE)
