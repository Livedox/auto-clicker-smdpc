# AutoClickerSMDPC

A lightweight terminal-based autoclicker.

![](preview1.png "Preview")
![](preview2.png "Preview")

## Features
- **Click & Hold Modes:** Single click, double click, and key/button hold for both mouse and keyboard.
- **Randomization:** Configurable random jitter for click intervals (`± ms`) and cursor coordinates (`± px`).
- **Dry-Run Preview:** Record inputs and inspect them visually on a virtual keyboard and mouse trajectory canvas before running live.
- **Window Focus Guard & Safe Release:** Automatically pauses execution when the target window loses focus and safely releases all held keys/buttons on pause or exit.
- **Global Hotkeys:** Customizable background hotkeys (`F6`, `F8`, `F9`, `F10` by default) that work even when the terminal is minimized.
