# Frontend plan

Two changes, in this order:
- **Part A** rewrites `web/` in plain TypeScript with no runtime libraries, so it is lighter and quicker on slow devices. It looks and behaves the same, apart from the changes listed under Decisions.
- **Part B** gives todos, lists and routines version numbers, with the client's state as the source of truth. It covers the backend, the web app and the iPhone app.

Each part can be deployed on its own. Part A does not touch the backend.

## Decisions
1. **Plain TypeScript.** React, react-router, dnd-kit, date-fns and lucide are removed. Vite, TypeScript, ESLint, Prettier and Playwright stay as development tools.
2. **Same look and behaviour**, except: a new todo, list item or step shows at once; nearby days are loaded ahead; and in part B, the conflict rule and the sync icon.
3. **No measuring** of memory or interaction times.
4. **Versions are required** on every edit of todos, lists and routines, from every client. There is no path without one.
5. **A conflict drops the change.** If another device changed something first, the server refuses the write and the screen takes the server's state.
6. **No connection undoes the change** and shows an error, as today. Nothing is queued for later.
7. **Not versioned:** login, account settings, timezone, accent colour and import. They wait for the server, as today.

## How versions work
- An account has three version numbers: one each for todos, lists and routines. They are separate because each service has its own database.
- A write carries the last known version plus one. The server accepts it only if it is exactly one above the stored version, saves it in the same transaction, and otherwise refuses it.
- Order changes do not need to send the whole list. An accepted write was made against the current list, so the item and its new place are enough.
- A read returns the data and the version it belongs to, taken at the same moment.
- What a client does with a read:

| Version read | Meaning | Action |
|---|---|---|
| none known yet | cold start | take it |
| higher | another device changed something | take it, no icon |
| same, same content | in step | nothing |
| same, different content | the client guessed wrong | take it, show the sync icon for half a second |
| lower | an old answer | ask again, up to five times |

- Changes are sent one at a time, because each needs the version before it. The screen never waits for them.
- Because any edit in an area raises its number, two devices editing different days at the same instant still conflict. Live events keep every open device up to date, so this only matters within that short moment.

## Working rules
- Work top to bottom. Commit to `main` when a section is complete, except where a section says to land with another. Do not push: the user tests locally first.
- `CLAUDE.md` applies throughout: no comments, no unit tests, pure functions end in `Pure` or `_pure`, short functions, explicit limits.
- Tick a box only after seeing it work, except the iPhone boxes in section 12.
- If a requirement is wrong or cannot be met, leave it unticked and write why beneath it.
- No production deploy. Never change the todue repo.

# Part A: plain TypeScript web app

## 1. Record today's behaviour first
Done against the React app, before replacing anything.
- [x] Browser scenarios cover what they miss today: dragging within a day and between days, scrolling while dragging, the drag preview, press and hold to move on a phone, and the date strip.
- [x] Browser scenarios cover typing: a half-typed add or edit keeps its text, focus and cursor when a live event arrives.
- [x] Browser scenarios cover Enter, Escape and clicking away in every edit field, closing dialogs and menus, and confirm-by-second-click buttons.
- [x] Browser scenarios cover the back button, reloading each page, links from emails, and being sent to login and back.
- [x] Pictures of every page and dialog are saved outside the repo, in light and dark, at desktop and phone widths, as the reference for section 6.
- [x] The full browser suite passes on the React app.

## 2. Foundations
- [x] A small helper creates elements. User text can only be set as text, never as HTML, and the lint rules refuse HTML insertion anywhere.
- [x] A small helper keeps a list on screen in step with its data by key. It moves, adds and removes only what changed, and leaves focus, cursor and scroll position alone.
- [x] State lives outside the page. Each part of the page redraws only when the data it shows changes, at most once per frame.
- [x] Every page, dialog and row owns its listeners, timers and subscriptions, and leaving it removes them all.
- [x] Rows share one listener per list instead of having their own.
- [x] A small router handles the same addresses, redirects, protected pages and history as today.
- [x] Date helpers replace date-fns and stay correct across daylight saving changes, month ends and leap years.
- [x] The icons in use are kept in the repo as the same shapes, with lucide's licence.

## 3. State and sending
- [x] The state rules that are already pure functions are kept, not rewritten.
- [x] The state is what the server last confirmed plus the changes still being sent, as in the iPhone app. A failed change is undone without disturbing the others.
- [x] Changes are sent one at a time per area, in order, with a fixed limit on how many may wait.
- [x] A new todo, list item or step shows at once under a temporary key. It can be edited, ticked, moved or deleted straight away, and those changes wait for its real id.
- [x] When the real id arrives, the row does not flicker or lose focus.
- [x] A new recurring todo shows without its phrase and with the repeat icon at once, using the backend's recurrence rules.
- [x] A read that started before a change never overwrites it.
- [x] Creating a list or routine still waits for the server, because its name can be refused and its page needs the id.
- [x] Logging out clears all state, and nothing from one account is visible to the next.

## 4. Preloading
- [x] Once the visible days are loaded, the days one step of the view before and after are loaded in the background.
- [x] Going to a preloaded day shows it at once, with no loading state.
- [x] Pointing at or pressing a list or routine in the sidebar starts loading it.
- [x] Live events also refresh preloaded days, so they are never shown out of date.
- [x] Days far from the view are dropped, so memory does not grow while browsing.
- [x] Preloading never delays a change or a visible read, and a failed preload shows no error.

## 5. Pages and dragging
- [x] Landing, login, register, forgot password, reset password and email verification.
- [x] Now: single and multiple days, date controls, calendar, phone date strip, adding, editing, ticking, deleting, and deleting all future instances.
- [x] Later: sidebar, list page, items, renaming and deleting.
- [x] Routines: sidebar, steps, notes, schedules, prompts, running a routine, partial completion and analytics.
- [x] Settings: theme, accent colour, timezone, import, export and logout. Saved preferences keep their names in the browser, so nobody is logged out or loses a setting.
- [x] Dragging todos and list items works as today with mouse and touch: start distance, preview, rows making room, moving between days, scrolling near the edges, and cancelling.
- [x] Dragging changes only position while moving, reads the layout once per frame at most, and does not redraw the lists.
- [x] Animations that watch every property are narrowed to the ones that change, with the same look.
- [x] Style rules that nothing uses are removed.

## 6. Finish part A
- [x] React and the other libraries are gone from `web/`, including their lint and build plugins. The app has no runtime dependencies.
- [x] Class names, titles and placeholders are unchanged, and the scenarios from section 1 pass without being loosened.
- [x] New scenarios cover instant adds while the server is slow, editing a todo before its id arrives, an add that fails, and preloaded days.
- [x] Every page and dialog is compared with its reference picture, and any difference is fixed.
- [x] Moving between pages many times leaves no listeners, timers or detached elements behind.
- [x] The check command and both suites pass, and the images build.
- [x] `docs/architecture.md` describes the new web app and its stack.

# Part B: versions

Sections 7 to 11, and the code in section 12, land together: the server refuses clients that send no version.

## 7. Contract
- [x] `docs/api/` describes versions, the read rules above and the refusal. A refusal uses the existing `CONFLICT` code and message.
- [x] Every edit of todos, lists and routines, including running a routine and dismissing a prompt, requires a version.
- [x] Every read of versioned data returns its version beside the data.
- [x] Every live event carries the version it belongs to.
- [x] The schemas, both apps' query lists and the router's list are updated. Old queries are removed from the router, as neither app has been released. If one has been by then, ask first.

## 8. Backend
- [x] Each service stores one version per account, added by a new migration that keeps existing data. An account starts at zero.
- [x] The version is checked and raised under the account's existing write lock, in the same transaction as the change.
- [x] Every accepted edit raises the version by exactly one, even if it changes nothing, and always sends an event. This includes ignored moves and dismissed prompts, which send none today.
- [x] A refused edit, for any reason, changes nothing and does not raise the version.
- [x] The daily rollover raises the version once and now sends an event. Otherwise, other devices would have their next change refused.
- [x] An import raises the version and sends its events, without needing a version from the client.
- [x] Data and version are read from one snapshot.

## 9. Simulation and end-to-end tests
- [x] Simulated clients follow the version rules, with several devices on one account, delays, lost answers and crashes.
- [x] The simulation checks that versions rise by exactly one, no accepted change is lost, no refused change is applied, and every device ends with the server's state.
- [x] End-to-end scenarios cover a refused old, equal and skipped version for each service, two devices writing at once, rollover, and import with a device open.
- [x] Existing scenarios that write at the same time for one account are updated to expect refusals.
- [x] The simulation passes on at least 3000 seeds, and both suites pass.

## 10. Web
- [x] Every edit sends its version, and every read follows the table above.
- [x] After a burst of changes is sent, the affected days, list or routine are read once to confirm the screen matches.
- [x] Events caused by this tab's own changes are recognised by version and cause no extra read.
- [x] A gap in event versions means something was missed, so everything loaded is read again. The same happens after reconnecting or returning to the tab.
- [x] A refused change is dropped with any changes waiting behind it, the server's state is shown, and the existing error banner says so.
- [x] After a lost connection, the change and any waiting behind it are undone and an error is shown. The next read then decides, so a change that did reach the server comes back.
- [x] The sync icon shows for half a second in the header, without moving anything.
- [x] The icon does not show for differences that are not mistakes: a new day, a changed timezone, or future instances of a recurring todo that only the server works out.

## 11. Browser scenarios
- [x] Two tabs: a change in one appears in the other with no icon.
- [x] Two tabs changing at once: one change wins, the other is dropped with a message, and both end the same.
- [x] Many quick changes in a row all arrive, in order.
- [x] A forced mismatch shows the icon and corrects the screen. Normal use of every feature never shows it.
- [x] A lost answer and a lost connection both end with the screen matching the server.

## 12. iPhone app
- [x] The app sends versions and follows the same rules for reads, events, refusals and the sync icon.
- [x] Saved data keeps its version. Data saved by an older build is discarded and read again.
- [x] Changes with no connection are still refused, as today.
- [x] A refused change also drops the changes waiting behind it.
- [x] The logic compiles here without warnings and works against the real local router. The screens and UI tests pass the checks available here.
- [x] UI tests cover a change from another device and a dropped change.
- [ ] On the Mac: the app builds and every UI test passes.
  - The app builds in Xcode 27.3 and all 17 tests have passed on a hosted Mac, but over several runs with fixes in between. Tick this after one full `mobile/remote.sh` or `mobile/test.sh` passes.

## 13. Finish
- [x] The check command, simulation, both suites and the image builds pass.
- [x] The local images are tried by hand with two browsers on one account.
- [x] An existing local database upgrades without losing data.
- [x] `docs/architecture.md`, `docs/mobile.md` and `docs/api/` match the result.
