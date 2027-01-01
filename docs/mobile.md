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

## Backend on the Mac
```
brew install rust protobuf postgresql@17 nats-server node
export PATH="$(brew --prefix postgresql@17)/bin:$PATH"
./dev.sh up
```

The simulator shares the Mac's network, so it needs no other setup. `./dev.sh down` stops the backend. The app talks to port 4100, which accepts only the queries in `operations.json`; the UI tests set things up through port 4114, which accepts any query and exists only in development.

To use a backend on another machine instead, run `ssh -N -L 4100:127.0.0.1:4100 -L 4112:127.0.0.1:4112 -L 4114:127.0.0.1:4114 USER@HOST`.

For a debug build on a real iPhone, the backend must be reachable from the network: run `ssh -N -L 0.0.0.0:4180:127.0.0.1:4100 localhost` with Remote Login on, set `SERVER_ADDRESS` to the Mac's own address on port 4180, and keep both on the same Wi-Fi.

## Queries
The app's queries are in `mobile/operations.graphql`. After changing one, run `node router/compose.mjs`. A changed query gets a new id, and the old one stays in `router/operations.json` so installed apps keep working. Deploy the server before installing the new app.

## UI tests
```
mobile/test.sh                            every test
mobile/test.sh TodoTests                  one file
mobile/test.sh TodoTests/testRecurring    one test, or several names after each other
RUNS=3 mobile/test.sh                     each test three times
```

They use the newest installed iPhone simulator and the backend above, and create accounts on it, so never point them at production. A failure names the step it happened in, and the result file, whose path is printed first, holds a screenshot. The environment value `TWODUE_SILENT_SOCKETS` turns live events off in debug builds, so a test can make the app miss another device's change. If typing fails, turn off I/O, Keyboard, Connect Hardware Keyboard in the simulator.

### From a computer without a Mac
`mobile/remote.sh` does the same on another Mac over SSH. It copies the repo to `~/workspace/twodue` there, without ignored files such as `.env`, installs pinned tools in `~/workspace/tools`, starts the backend and passes its arguments to `mobile/test.sh`. `mobile/remote.sh build` only compiles the app. Nothing has to be installed on that Mac except Xcode.

The Mac is the SSH host `macswarm`, a hosted one from https://app.macswarm.com, or the host in `TWODUE_MAC`. Macswarm starts when it is first used. Stop it with Stop on that site, which saves `~/workspace`; `shutdown` on the Mac itself does not, and the next run starts from nothing. It allows one SSH session at a time. Never put signing certificates or other secrets on it.

## Install on an iPhone with a free Apple account
1. In Xcode, Settings, Accounts, add your Apple ID.
2. Connect the iPhone and turn on Developer Mode in its Settings under Privacy & Security.
3. In Product, Scheme, Edit Scheme, set Run to the Release configuration, choose the iPhone and run.
4. The first time, trust your account on the iPhone under Settings, General, VPN & Device Management.

The app stops opening after 7 days. Repeat step 3 to renew it; the sign-in and saved data stay. If Xcode says the id `dev.ethandean.twodue` is taken, change `PRODUCT_BUNDLE_IDENTIFIER` in the target's build settings.
