import Foundation
import Observation

private let timezoneSettleSeconds = 2.0
private let clockSecondsMax = 30.0

@MainActor @Observable
public final class Account {
    public private(set) var user: User
    public let todos: TodoStore
    public let lists: ListStore
    public let routines: RoutineStore
    public let reachability: Reachability

    private let workspace: Workspace
    private let ports: Ports
    private let token: String
    private let onUserChanged: @MainActor (User) -> Void
    private var connection: EventConnection?
    private var clock: Task<Void, Never>?
    private var isOpen = true

    init(
        credentials: Credentials,
        address: ServerAddress,
        ports: Ports,
        notices: Notices,
        onUserChanged: @escaping @MainActor (User) -> Void,
        onUnauthenticated: @escaping @MainActor () -> Void
    ) {
        user = credentials.user
        token = credentials.token
        self.ports = ports
        self.onUserChanged = onUserChanged
        reachability = Reachability()
        let api = ApiClient(
            address: address, http: ports.http, reachability: reachability, token: token,
            onUnauthenticated: onUnauthenticated)
        workspace = Workspace(
            api: api, notices: notices, time: ports.time, records: ports.records)
        let timezone = timezonePure(credentials.user)
        let now = ports.time.now()
        todos = TodoStore(workspace: workspace, today: Day(instant: now, timezone: timezone))
        lists = ListStore(workspace: workspace)
        routines = RoutineStore(
            workspace: workspace, timeOfDay: TimeOfDay(instant: now, timezone: timezone))
        connection = EventConnection(
            url: address.socket, token: token, ports: ports,
            onReady: { [weak self] in self?.refreshInBackground() },
            onEvent: { [weak self] event in self?.receive(event) },
            onUnauthenticated: onUnauthenticated)
        workspace.onChangeRefused = { [weak self] in self?.wake() }
    }

    func open() {
        wake()
        Task { await readUser() }
    }

    func close() {
        isOpen = false
        workspace.close()
        connection?.stop()
        clock?.cancel()
    }

    public func wake() {
        guard isOpen else { return }
        connection?.restart()
        refreshInBackground()
        clock?.cancel()
        clock = Task { await followClock() }
    }

    public func refresh() async {
        await todos.refresh()
        await lists.refresh()
        await routines.refresh()
    }

    public func setTimezone(_ timezone: String) async {
        let isSaved = await workspace.attempt {
            update(try await workspace.api.send(AccountCalls.setTimezonePure(timezone: timezone)))
        }
        guard isSaved else { return }
        await applyClock()
        await refresh()
        try? await ports.time.sleep(seconds: timezoneSettleSeconds)
        await refresh()
    }

    public func setAccent(_ accent: Accent) async {
        let hex = accent == .green ? nil : accent.hex
        let previous = user
        var changed = user
        changed.accentColor = hex
        update(changed)
        let isSaved = await workspace.attempt {
            update(try await workspace.api.send(AccountCalls.setAccentColorPure(accentColor: hex)))
        }
        if !isSaved { update(previous) }
    }

    private func readUser() async {
        guard let user = try? await workspace.api.send(AccountCalls.mePure()) else { return }
        update(user)
        await applyClock()
    }

    private func update(_ user: User) {
        guard isOpen, user != self.user else { return }
        precondition(user.id == self.user.id)
        self.user = user
        onUserChanged(user)
    }

    private func refreshInBackground() {
        Task { await refresh() }
    }

    private func receive(_ event: LiveEvent) {
        guard isOpen else { return }
        Task {
            switch event {
            case .todo(let event): await todos.receive(event)
            case .list(let event): await lists.receive(event)
            case .routine(let event): await routines.receive(event)
            }
        }
    }

    private func followClock() async {
        while !Task.isCancelled {
            await applyClock()
            let timezone = timezonePure(user)
            let now = ports.time.now()
            let today = Day(instant: now, timezone: timezone)
            let midnight = today.addingPure(1).instantPure(in: timezone)
            let prompt = routines.nextPromptTime.map {
                today.instantPure(in: timezone).addingTimeInterval(Double($0.minutes) * 60)
            }
            let wait = min(midnight, prompt ?? midnight).timeIntervalSince(now)
            let seconds = min(max(wait, 1), clockSecondsMax)
            guard (try? await ports.time.sleep(seconds: seconds)) != nil else { return }
        }
    }

    private func applyClock() async {
        let timezone = timezonePure(user)
        let now = ports.time.now()
        let today = Day(instant: now, timezone: timezone)
        let isNewDay = today != todos.today
        routines.setTimeOfDay(TimeOfDay(instant: now, timezone: timezone))
        if isNewDay {
            await todos.setToday(today)
            await routines.readPrompts()
        }
    }
}

func timezonePure(_ user: User) -> TimeZone {
    TimeZone(identifier: user.timezone) ?? .gmt
}
