# Sound to Phone

[Русский](README.md)

A Windows program that plays your PC's sound on your phone. There is nothing to install on the phone: it listens in the browser.

**[Download Sound-To-Phone.exe](https://github.com/BrainMcLore/sound-to-phone/releases/latest/download/Sound-To-Phone.exe)** (Windows 10 or 11, x64)

![The program window with the code, and the page on the phone](docs/screenshot.png)

## How to use it

1. Run `Sound-To-Phone.exe`. The file is unsigned, so Windows may show a warning.
2. Point the phone camera at the code and tap Listen.

| Connection | What to do |
| --- | --- |
| Wi-Fi | Put the PC and the phone on the same network |
| USB | Connect the cable and turn on USB tethering (Personal Hotspot on an iPhone) |
| Bluetooth | Pair the devices, turn on Bluetooth tethering and join the phone's network (PAN) in Windows |

If the page does not open, press "Allow in the firewall". The rule only lets in devices from the same network.

"Sound only on the phone" mutes the PC while the phone keeps playing.

## Good to know

- On the test PC the page estimated a delay of about 70 ms. On a phone over Wi-Fi the number will differ: the page adapts its reserve to the network. Over Bluetooth the delay is longer.
- The program was tested in a browser on the same PC. It has not been tested on real phones, over USB or over Bluetooth yet.
- Over USB and Bluetooth the sound uses the network shared by the phone, so the PC may start using mobile data.
- The program updates itself: it checks GitHub at start and every six hours, compares the SHA-256 and installs the new version, which runs after a restart. To turn this off, close the program and add the line `updates=off` to `%LOCALAPPDATA%\SoundToPhone\settings.txt`.
- The address contains a random key, and the server sends no sound without it. The connection is not encrypted, so do not use the program on networks you do not trust.

## Building

Needs Rust 1.88 or newer: `./Build-Release.ps1`.
