# VoiceGG

*SteelSeries Sonar's AI for your microphone, without GG running or SteelSeries hardware.* · [Español](README.es.md)

That is what VoiceGG was made for: using the AI noise cancellation of **SteelSeries Sonar** (SteelSeries **GG**, hence
the name) in a small native Windows app that hands your clean voice to Discord, OBS or any other program as a virtual
microphone. You import the model from your own SteelSeries GG with one button, and everything runs on your PC.

VoiceGG does not include Sonar's model. Until you import it, it works with an open AI, FastEnhancer.

> **0.1.0-alpha.** An early test version: it works on its author's PC and has had little testing anywhere else.
>
> ## [⬇️ Download VoiceGG for Windows](https://github.com/Calcrack/VoiceGG/releases/latest/download/VoiceGG-Portable-x64.zip)
> Unzip it and open `VoiceGG.exe`.

| | |
|---|---|
| ![Main window](docs/images/active-light-en.png) | ![Settings](docs/images/settings-light-en.png) |

*Rendered by the interface tests, with sample data.*

## Requirements
- Windows 11, 64-bit. Windows 10 (1809 or later) should work but is untested.
- Any microphone Windows recognises.
- [VB-CABLE](https://www.vb-cable.com), the virtual microphone. The app downloads it from VB-Audio when you ask; it needs
  administrator permission once.
- **SteelSeries GG** installed, or your `Sonar.APO.dll` file, to use Sonar: see below.
- Without Sonar: it includes [FastEnhancer](https://github.com/aask1357/fastenhancer) and two models based on it,
  *Medium v9* and *Tono 9*. **Its authors warn that it was partly trained on non-commercial data**: if you earn money
  streaming, using it is at your own risk. [Comparison](docs/MODEL_COMPARISON.md) (Spanish).
- About 30 MB of memory for the engine and 110 MB while the window is open.

## Using Sonar
In **Settings > Audio**, press **Import from SteelSeries**, or **Choose file** and pick your `Sonar.APO.dll` (normally in
`C:\Program Files\SteelSeries\GG\apps\sonar\driver\apoDriverPackage`). The file stays on your PC: VoiceGG keeps a copy in
`%LOCALAPPDATA%\VoiceGG`, reads the model from it as data and never runs it. It belongs to SteelSeries, and whether
their terms allow this use is for you to check.

## Use
1. Open `VoiceGG.exe` and follow what it asks for.
2. Import Sonar (above) and choose it as the model on the main screen. Press **Turn on**.
3. In Discord, choose **VoiceGG - Microphone** as the input device and turn off its own noise suppression.

If you already had VB-CABLE, it stays *CABLE Output* until you press **Rename** in Settings. It is VB-CABLE,
by VB-Audio, under another name in Windows: its driver is not modified. Discord may need a restart to show the new name.

**Mute** leaves VoiceGG on; **Turn off** releases the microphone; **Without AI** sends your voice with no cleaning or
effects.

**Voice effects** has three profiles (Natural, Gaming, Stream) and a compressor, low cut filter, de-esser, body, presence
and volume. All start off.

**Ctrl+Alt+M** mutes you from any program. Change it in Settings.

Closing the window leaves the engine next to the clock. *Quit completely* stops it, and others stop hearing you.

## Known limitations
- *Hear myself* plays through Windows. If you share your screen with sound, others will hear it.
- If another program holds the cable, your voice may be heard twice while sharing sound. The window warns you.
- On a PC at full load there may be short dropouts, and the delay grows by up to 35 ms.
- It does not remove other people talking near you.
- Not signed: Windows may warn you the first time. Download it only from this page.

## Troubleshooting
| Problem | Try |
|---|---|
| Nobody hears me | Is it on and not muted? Is *VoiceGG - Microphone* the input in Discord? |
| I hear no PC sound | Windows sent it to the cable. The window offers to fix it with one click |
| "Cannot use the microphone" | Allow desktop apps in Windows Settings > Privacy > Microphone |
| Dropouts | Settings shows the count. Close heavy programs and see if it still grows |

## Privacy
No recordings, accounts or telemetry. The app uses the internet in two cases, both your choice: to download VB-CABLE, and
to ask GitHub for new versions if you turn that on (off by default).

## Build
Rust 1.90 or later and the MSVC tools: `cargo build --release`. Tests: `cargo test --workspace`.
Real-world tests: [docs/TESTING.md](docs/TESTING.md). Design notes in `docs/` are in Spanish.

## Licences
VoiceGG is MIT; see also [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). VB-CABLE is a VB-Audio application,
from www.vb-cable.com. **VB-CABLE is a donationware, all participations are welcome.** Professional use needs
[a licence](https://vb-audio.com/Services/licensing.htm).

## ⚖️ Disclaimer
VoiceGG is a non-profit, experimental and educational fan project. It is not affiliated with or endorsed by SteelSeries,
Discord or VB-Audio. SteelSeries, SteelSeries GG, Sonar and ClearCast, with their software, models and trademarks, are the
property of SteelSeries ApS and its affiliates. VB-CABLE is the property of VB-Audio. This repository contains no
SteelSeries files.
