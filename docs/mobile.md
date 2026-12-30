# iPhone app

Swift and SwiftUI, iOS 17 or later, no third-party packages. Needs a Mac with Xcode 16 or later.

| Path in `mobile/` | Holds |
|---|---|
| `Twodue.xcodeproj` | the project. Files added to the folders below join it by themselves |
| `Twodue/` | screens, Keychain, network watch, haptics |
| `TwodueKit/` | everything that needs no Apple-only code: models, rules, API, live events, saved data, state |
| `TwodueUITests/` | the UI tests |
| `Configuration/` | build settings and server addresses |

`mobile/check.sh` compiles `TwodueKit` and lints every Swift file, using Docker where Swift is not installed. `./dev.sh check` applies the repo rules to Swift too. Neither compiles the screens; only Xcode does.

## Setup
1. Copy `Configuration/Local.xcconfig.example` to `Configuration/Local.xcconfig` and set `DEVELOPMENT_TEAM`. The id is in Xcode under Settings, Accounts, or at developer.apple.com. The simulator needs no team. This file is not committed.
2. Delete its `SERVER_ADDRESS` line to use the defaults: `http://127.0.0.1:4100` for debug builds, `https://twodue.ethandean.dev` for release builds. Setting it changes both. Write `//` as `/$()/`, because `//` starts a comment there. Release builds accept only `https`.
3. `open mobile/Twodue.xcodeproj`, choose an iPhone simulator and run.

## Backend for the simulator
The simulator shares the Mac's network. `./dev.sh up` runs only on Linux, because it downloads the Linux build of Hive Router. Start it on the Linux machine, then forward its ports to the Mac and leave this running:

```
ssh -N -L 4100:127.0.0.1:4100 -L 4112:127.0.0.1:4112 USER@HOST
```

If the Linux machine runs no SSH server, turn on Remote Login on the Mac (System Settings, General, Sharing) and run this on the Linux machine instead:

```
ssh -N -R 4100:127.0.0.1:4100 -R 4112:127.0.0.1:4112 USER@MAC
```

For a debug build on a real iPhone, forward from the Mac with `-L 0.0.0.0:4100:127.0.0.1:4100`, set `SERVER_ADDRESS` to the Mac's own address on port 4100, and keep both on the same Wi-Fi.

## UI tests
```
mobile/test.sh                            every test
mobile/test.sh TodoTests                  one file
mobile/test.sh TodoTests/testRecurring    one test
RUNS=3 mobile/test.sh                     each test three times
```

They use the newest installed iPhone simulator and the backend above, and create accounts on it, so never point them at production. A failure names the step it happened in, and the result file, whose path is printed first, holds a screenshot. If typing fails, turn off I/O, Keyboard, Connect Hardware Keyboard in the simulator.

## Install on an iPhone with a free Apple account
1. In Xcode, Settings, Accounts, add your Apple ID.
2. Connect the iPhone and turn on Developer Mode in its Settings under Privacy & Security.
3. In Product, Scheme, Edit Scheme, set Run to the Release configuration, choose the iPhone and run.
4. The first time, trust your account on the iPhone under Settings, General, VPN & Device Management.

The app stops opening after 7 days. Repeat step 3 to renew it; the sign-in and saved data stay. If Xcode says the id `dev.ethandean.twodue` is taken, change `PRODUCT_BUNDLE_IDENTIFIER` in the target's build settings.
