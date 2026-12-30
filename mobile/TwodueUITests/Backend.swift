import Foundation

typealias Json = [String: Any]

@MainActor
final class Backend {
    static let environment = ProcessInfo.processInfo.environment
    static let server = environment["TWODUE_SERVER"] ?? "http://127.0.0.1:4100"
    static let openServer = environment["TWODUE_OPEN_SERVER"] ?? "http://127.0.0.1:4114"
    static let mailbox = environment["TWODUE_MAILBOX"] ?? "http://127.0.0.1:4112"
    static let password = "Passw0rd!"

    let email: String
    private var token: String?

    init(email: String) {
        self.email = email
    }

    func signIn() async throws {
        let data = try await send(
            """
            mutation ($email: String!, $password: String!) {
              login(email: $email, password: $password) { token }
            }
            """,
            ["email": email, "password": Self.password]
        )
        token = (data["login"] as? Json)?["token"] as? String
        guard token != nil else { throw TestFailure("signing in returned no token") }
    }

    func verifyEmail() async throws {
        let token = try await emailedToken("verify-email")
        _ = try await send(
            "mutation ($token: String!) { verifyEmail(token: $token) { message } }",
            ["token": token]
        )
    }

    func emailedToken(_ page: String) async throws -> String {
        var found: String?
        try await eventually("an email with a \(page) link") {
            guard let url = URL(string: "\(Self.mailbox)/emails?to=\(self.email)") else {
                throw TestFailure("the mailbox address is wrong")
            }
            let (data, _) = try await URLSession.shared.data(from: url)
            let emails = try JSONSerialization.jsonObject(with: data) as? [Json] ?? []
            let texts = emails.compactMap { $0["html"] as? String }
            found = texts.compactMap { tokenPure($0, page) }.last
            return found != nil
        }
        guard let found else { throw TestFailure("no \(page) link was found") }
        return found
    }

    @discardableResult
    func send(_ query: String, _ variables: Json = [:]) async throws -> Json {
        guard let url = URL(string: "\(Self.openServer)/graphql") else {
            throw TestFailure("the server address is wrong")
        }
        var request = URLRequest(url: url)
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        if let token { request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization") }
        let body: Json = ["query": query, "variables": variables]
        request.httpBody = try JSONSerialization.data(withJSONObject: body)
        let (data, _) = try await URLSession.shared.data(for: request)
        let answer = try JSONSerialization.jsonObject(with: data) as? Json
        guard let answer, answer["errors"] == nil, let result = answer["data"] as? Json else {
            throw TestFailure("the server refused: \(String(describing: answer))")
        }
        return result
    }

    func today() async throws -> String {
        guard let today = try await send("{ currentDate }")["currentDate"] as? String else {
            throw TestFailure("the server returned no date")
        }
        return today
    }

    func todos(_ date: String) async throws -> [Json] {
        let data = try await send(
            "query ($date: Date) { todos(date: $date) { id text isCompleted } }", ["date": date])
        return data["todos"] as? [Json] ?? []
    }

    func addTodo(_ text: String, _ date: String) async throws -> Int {
        let data = try await send(
            """
            mutation ($text: String!, $date: Date!) {
              createTodo(text: $text, assignedDate: $date) { id }
            }
            """,
            ["text": text, "date": date]
        )
        return try idPure(data["createTodo"])
    }

    func addRoutine(_ name: String, steps: [String]) async throws -> Int {
        let data = try await send(
            "mutation ($name: String!) { createRoutine(name: $name) { id } }", ["name": name])
        let id = try idPure(data["createRoutine"])
        for step in steps {
            try await send(
                """
                mutation ($id: Int!, $text: String!) {
                  createRoutineStep(routineId: $id, text: $text) { id }
                }
                """,
                ["id": id, "text": step]
            )
        }
        return id
    }

    func schedulePromptNow(_ routineId: Int) async throws {
        let weekday = try weekdayPure(await today())
        try await send(
            """
            mutation ($id: Int!, $schedules: [RoutineScheduleInput!]) {
              setRoutineSchedules(routineId: $id, schedules: $schedules) { id }
            }
            """,
            ["id": routineId, "schedules": [["dayOfWeek": weekday, "promptTime": "00:00:00"]]]
        )
    }
}

func idPure(_ value: Any?) throws -> Int {
    guard let id = (value as? Json)?["id"] as? Int else { throw TestFailure("no id returned") }
    return id
}

func tokenPure(_ html: String, _ page: String) -> String? {
    guard let start = html.range(of: "/\(page)?token=") else { return nil }
    let token = html[start.upperBound...].prefix { character in
        character.isLetter || character.isNumber || character == "-" || character == "_"
    }
    return String(token)
}

private var calendar: Calendar {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = .gmt
    return calendar
}

private func datePure(_ text: String) throws -> Date {
    let parts = text.split(separator: "-").compactMap { Int($0) }
    guard parts.count == 3 else { throw TestFailure("\(text) is not a date") }
    let components = DateComponents(year: parts[0], month: parts[1], day: parts[2])
    guard let date = calendar.date(from: components) else {
        throw TestFailure("\(text) is not a date")
    }
    return date
}

func weekdayPure(_ text: String) throws -> Int {
    calendar.component(.weekday, from: try datePure(text)) - 1
}

func dayPure(_ text: String, plus days: Int) throws -> String {
    let date = try datePure(text).addingTimeInterval(Double(days) * 86_400)
    let parts = calendar.dateComponents([.year, .month, .day], from: date)
    guard let year = parts.year, let month = parts.month, let day = parts.day else {
        throw TestFailure("\(text) has no day after it")
    }
    return String(format: "%04d-%02d-%02d", year, month, day)
}
