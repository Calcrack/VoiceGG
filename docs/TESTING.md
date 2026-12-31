# Real-world tests

[Español](TESTING.es.md). They need a person, a microphone and sometimes someone listening. Write down version, date and
result. During the long ones, leave `python tests/soak.py <minutes> log.csv` running: it only reads counters and records
no audio.

| No. | Test | Steps | Passes if |
|---|---|---|---|
| 1 | Discord call | 10 min with someone; type and move the mouse | They understand you, no noise or dropouts |
| 2 | Strength | In the call, go from 0 to 100 and switch With/Without AI | The change is heard, without clicks |
| 3 | Screen with sound | Stream a game or video and talk | The other person hears you **once** |
| 4 | Hear myself while streaming | Turn it on while streaming with sound | The warning appears; turning it off removes the echo |
| 5 | OBS | Add *VoiceGG - Microphone* as input and record 5 min | Clean voice, in sync with the picture |
| 6 | Unplug the microphone | Remove it for 10 s during a call and plug it back | Silence meanwhile; it returns alone within 10 s |
| 7 | Change headphones | Change the Windows output with *Hear myself* on | No crash, and nobody hears the PC sound |
| 8 | Sleep | Sleep for 5 min with the engine on | It cleans again without touching anything |
| 9 | Restart | Turn on *Start with Windows* and restart | Icon by the clock and previous state, no window |
| 10 | Explorer | Restart Windows Explorer | The icon comes back |
| 11 | Demanding game | 60 min with a call and `soak.py` | Under 1 dropout a minute, none after closing the game |
| 12 | Long run | 24 h on with `soak.py` | Memory grows less than 10 MB and it still cleans |
| 13 | Install VB-CABLE | From the app, on a PC without it | It installs and PC sound stays on your speakers |
| 14 | Windows 10 | Tests 1, 3 and 9 | Same as on Windows 11 |
| 15 | Screen reader | Narrator: turn on, mute and Settings | It can be used without looking |

## End-to-end delay
With VoiceGG on: `cargo run --release -p voicegg-windows --example latency`, then speak or clap for 20 s (choose
*Without AI* for claps). It measures from your microphone to the virtual one. Discord and the network are not included.
