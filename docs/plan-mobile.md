# Mobile app plan

Requirements for the twodue iPhone app: native, written in Swift with SwiftUI, in `mobile/`. It does what the todue Flutter app does, against the twodue API in `docs/api/`. It keeps todue's layout but uses normal iOS controls instead of Material ones.

## Decisions
1. **Oldest iPhone version:** iOS 17. todue supported 15, but 17 needs much less code.
2. **Name and id:** the app is called "Twodue" everywhere it shows its name, with the id `dev.ethandean.twodue`. It installs beside the old app instead of replacing it.
3. **Routine prompts:** todue shows all of today's prompts as soon as the app opens, even a 9 PM one at 8 AM. This app shows each one once its time has come.
4. **Tests:** UI tests only, end to end against the real backend, like the Playwright suite for the web app. No simulation of the app's logic.
5. **Checking on this machine:** the code with no Apple-only parts is compiled here in the official Swift Docker image, to catch mistakes before you open the Mac. It is a large download (a few GB), used only for development.

## Working rules
- Work top to bottom. Commit to `main` and push when a section is complete.
- This machine cannot build or show SwiftUI screens or run the UI tests. In sections 1 to 12 a tick means the code is written and passes the check command here. It does not mean the behaviour was seen working; the UI tests on the Mac show that.
- The boxes in section 13 marked for the Mac stay unticked until then, and the work here is finished without them.
- If a requirement is wrong or cannot be met, leave it unticked and write why beneath it.
- If behaviour is unclear, read the todue mobile source. Never change the todue repo.
- `CLAUDE.md` applies throughout. Pure functions end in `Pure`.

## 1. Project
- [ ] `mobile/` holds the Xcode project, the app, a logic package with no Apple-only imports, and the UI tests.
- [ ] No third-party packages.
- [ ] The project opens in Xcode without generating anything first, and new files need no project edit.
- [ ] The signing team comes from a local file that is not committed, with an example beside it.
- [ ] Debug builds use the local stack and release builds use the production address. Another address can be set without editing source, so a real phone can reach a test server.
- [ ] The repo's check command covers Swift: comments, line and function length, and direct clock, random and sleep calls outside one place for each. Only the line Swift requires at the top of the package file and Xcode's own project file are exempt.
- [ ] On this machine the logic package compiles with no warnings, and every other Swift file passes a syntax check.
- [ ] Backend and web images do not rebuild when only `mobile/` changes.
- [ ] The todue app icon is reused.

## 2. API and live updates
- [ ] Every operation the app uses matches the schemas in `docs/api/`, and each query is accepted by the real router here.
- [ ] Requests time out after 10 seconds and show the server's own error message.
- [ ] One socket carries the todo, list and routine events, with the token sent when connecting.
- [ ] A dropped socket reconnects with growing delays for as long as the app is open. todue gave up after five tries.
- [ ] Events cause a refetch of only what they affect: one date, all loaded dates, one list, or one routine.
- [ ] Returning to the app or reconnecting refetches what is loaded.
- [ ] A read that started before a change was saved never overwrites that change.

## 3. Session and offline
- [ ] The token is kept in the Keychain and never logged.
- [ ] Only an authentication error signs the user out. Opening the app with no connection keeps them signed in and shows saved data. todue signed them out.
- [ ] Todos from 7 days back to 14 days ahead, the lists and opened list items are saved on the phone and shown at once, then refreshed.
- [ ] Routines are also saved for reading offline. todue did not do this.
- [ ] Offline, an "Offline Mode" banner shows and changes are refused with a message. Nothing is queued.
- [ ] Changes show immediately and are undone with a message if the server refuses them.
- [ ] Signing out clears the token, saved data, theme and accent, and nothing from one account is visible to the next.

## 4. Look and navigation
- [ ] Three tabs: Now, Later, Routines, in a standard iOS tab bar, each keeping its place when switching.
- [ ] Tapping the open tab again goes back to today, or to the list of lists or routines.
- [ ] Bold uppercase titles and the thin accent line under the header are kept. Settings opens from the header.
- [ ] List and routine titles in their detail screens can be tapped to rename. Detail screens have a back button and swipe back.
- [ ] Rows are plain with thin dividers, as in todue. Icons are Apple's, and switches, menus, pickers and sheets are the system ones.
- [ ] Adding and editing use a bottom sheet with the keyboard open, Cancel and Add or Save. Return submits.
- [ ] Pulling down on a list opens the add sheet, and so does tapping the empty space below it. A visible add button does the same, as neither gesture is obvious.
- [ ] Light and dark backgrounds match todue's. Text on the accent colour stays readable for any accent.
- [ ] Light, medium and heavy haptics for toggling, acting and deleting.
- [ ] Portrait only on iPhone.
- [ ] VoiceOver labels every control, text follows the system size, and every gesture has a non-gesture way to do it.

## 5. Now: list
- [ ] Shows the selected date's unfinished todos, then finished ones struck through and grey.
- [ ] Recurring todos carry a blue repeat badge and rolled-over ones an orange history badge.
- [ ] Ticking animates the row away and moves it to the top of the finished section. Unticking moves it to the bottom of the unfinished one.
- [ ] Holding and dragging reorders within a section.
- [ ] Swiping right moves a todo to the next day.
- [ ] Swiping left deletes. A recurring todo first asks: this instance, or all future.
- [ ] Loading and failure each have a state, with Retry on failure.

## 6. Now: dates
- [ ] A strip of dates above the tab bar covers a year each way, with the selected date filled and today outlined, and centres on the selection.
- [ ] Tapping a date selects it. Swiping the empty part of the list goes to the next or previous day.
- [ ] Dragging a todo onto a date moves it there. The strip scrolls when held near an edge and highlights the date under the finger.
- [ ] "Today" follows the account's timezone, and an app left open past midnight moves to the new day.

## 7. Now: adding and editing
- [ ] Pulling down adds at the top. The empty space adds after the last unfinished todo.
- [ ] The sheet hints at "every day", "every week" and so on, and shows the detected recurrence as you type.
- [ ] Detection follows the server exactly: only at the end of the text. todue's app matched it anywhere and offered "every 2 weeks", which the server ignores.
- [ ] Editing a recurring todo warns that it leaves its series. Return and Save behave the same, including on instances not stored yet, where Return failed in todue.
- [ ] Text over 500 characters cannot be submitted.

## 8. Later
- [ ] Lists show by name, open with a tap, and delete with a left swipe. Creating one opens it.
- [ ] Deleting a list or routine asks first. todue deleted them at once, with everything inside.
- [ ] Items can be added at the top or end, edited, ticked, unticked, reordered and deleted, with the same row behaviour as Now.
- [ ] Names stop at 100 characters and item text at 500. A duplicate name shows the server's message.
- [ ] A list deleted on another device closes its detail screen.

## 9. Routines
- [ ] Routines show by name with their step count, a start button, and "In Progress" with a continue button when one is running.
- [ ] Creating one opens it. Left swipe deletes it.
- [ ] The detail screen shows a schedule summary, numbered steps with notes, Add, and Start or Continue. Start is off with no steps.
- [ ] Steps can be added, edited, reordered and deleted, each with optional notes.
- [ ] The schedule screen turns each day on or off, with All, None, a day count and a time per day, 8:00 AM by default.
- [ ] Statistics show current and longest streak, completion rate and total completions.
- [ ] A month calendar marks completed and abandoned days and can go back and forward. Each step shows completed against skipped.

## 10. Running a routine
- [ ] Progress shows as a bar and "x of y". The first pending step is open and any other can be tapped.
- [ ] The open step offers Complete, Skip and editing its notes in place.
- [ ] Finish appears when no step is pending. Abandoning asks first.
- [ ] Steps done on another device appear here. If the run ends elsewhere, the screen closes.

## 11. Routine prompts
- [ ] A due routine opens a screen offering Start or Continue, Done, Partially Done and Later, listing several if several are due.
- [ ] Partially Done lists the steps, all ticked, to untick those not done. Unticking all of them is not sent, since the server reads an empty list as every step done.
- [ ] Later dismisses it for today. Closing the screen does not, but it does not reopen until another routine is due.
- [ ] It never appears while a routine is running.
- [ ] Prompts are checked on opening, on returning, on routine events, and when the next one is due.

## 12. Account and settings
- [ ] Sign in, sign up and forgot password match todue's fields and messages. Sign up defaults to the phone's timezone.
- [ ] Password rules match the server's and show before submitting.
- [ ] Password autofill works, and a password can be shown or hidden.
- [ ] Verification and reset links open the web app, as they do now. Its "open the app" button opens this app through `todue://`.
- [ ] Settings hold theme (system, light, dark), accent colour (todue's seven, plus custom), timezone with search, sign out with confirmation, and the version.

## 13. Tests
Written here:
- [ ] The UI tests drive the real app in the simulator against the real backend, with no fake server, as the web suite does.
- [ ] Each test makes its own account through the sign-up screen and the local mailbox, so tests can run in any order.
- [ ] They cover sign up to sign out, todos, recurring todos, dates and dragging, lists, routines, prompts, two devices in step, and offline.
- [ ] A failing test keeps a screenshot and says which step failed. One test can be run by name.

Run on your Mac:
- [ ] One command starts the simulator and runs the UI tests, given a running backend. The guide says how to reach the one on this machine.
- [ ] The app builds with no warnings. Expect some fixes here, as the screens have never been compiled.
- [ ] Every UI test passes three times in a row.
- [ ] Every screen is looked at beside todue in light and dark, at the smallest and largest text sizes.
- [ ] It installs on a real iPhone and works against a real server.

## 14. Documentation and finish
- [ ] `architecture.md` and `README.md` cover the app briefly, and `plan.md` no longer lists mobile as outside the plan.
- [ ] A short guide covers opening, signing, testing and installing with a free Apple account, including the 7-day renewal.
- [ ] The backend and web checks still pass, and no secret or personal team id is in the repo.
- [ ] Results are written below, stating what was and was not run.

## Not in this plan
- Android, iPad layouts, App Store or TestFlight release.
- Push notifications, widgets, and making changes while offline. todue has none of these.
- Import and export, which stay on the web.
- Changes to the API or a production deploy.
