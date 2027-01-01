import XCTest

private let waitSeconds: TimeInterval = 15
private let scrollsMax = 5
private let unreachableServer = "http://127.0.0.1:9"

@MainActor
class PhoneTest: XCTestCase {
    private(set) var app: XCUIApplication!
    private(set) var backend: Backend!
    private var currentStep = "starting"

    override func setUp() async throws {
        continueAfterFailure = false
        app = XCUIApplication()
        backend = Backend(email: "phone-\(uniqueName())@example.com")
    }

    nonisolated override func record(_ issue: XCTIssue) {
        var described = issue
        if Thread.isMainThread {
            MainActor.assumeIsolated {
                described.compactDescription = "While \(currentStep): \(issue.compactDescription)"
                let screenshot = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
                screenshot.name = currentStep
                screenshot.lifetime = .keepAlways
                described.add(screenshot)
            }
        }
        super.record(described)
    }

    func step(_ name: String) {
        currentStep = name
        XCTContext.runActivity(named: name) { _ in }
    }

    func launch(isNew: Bool, isOffline: Bool = false, isSilent: Bool = false) {
        app.terminate()
        app.launchArguments = isNew ? ["-reset"] : []
        app.launchEnvironment = [
            "TWODUE_SERVER": isOffline ? unreachableServer : Backend.server,
            "TWODUE_UNDER_TEST": "yes",
        ]
        if isSilent { app.launchEnvironment["TWODUE_SILENT_SOCKETS"] = "yes" }
        app.launch()
    }

    func signUp() async throws {
        step("signing up")
        launch(isNew: true)
        fillSignUp()
        see("Check Your Email")
        try await backend.verifyEmail()
        tap("Return to Sign In")
        step("signing in")
        signIn(password: Backend.password)
        see(any("empty-space"))
        try await backend.signIn()
    }

    func fillSignUp() {
        tap("Sign up")
        type(backend.email, into: "Email")
        type(Backend.password, into: "Password")
        type(Backend.password, into: "Confirm Password")
        tap("Create Account")
    }

    func signIn(password: String) {
        type(backend.email, into: "Email")
        type(password, into: "Password")
        tap("Sign In")
    }

    func any(_ identifier: String) -> XCUIElement {
        app.descendants(matching: .any).matching(identifier: identifier).firstMatch
    }

    func button(_ label: String) -> XCUIElement {
        app.buttons.matching(NSPredicate(format: "label == %@", label)).firstMatch
    }

    func text(_ label: String) -> XCUIElement {
        app.staticTexts.matching(NSPredicate(format: "label CONTAINS[c] %@", label)).firstMatch
    }

    func row(_ text: String, _ identifier: String = "row") -> XCUIElement {
        app.buttons.matching(
            NSPredicate(format: "identifier == %@ AND label == %@", identifier, text)
        ).firstMatch
    }

    func labels(_ identifier: String) -> [String] {
        app.buttons.matching(identifier: identifier).allElementsBoundByIndex.map(\.label)
    }

    func see(_ element: XCUIElement) {
        XCTAssertTrue(element.waitForExistence(timeout: waitSeconds), "\(element) is missing")
    }

    @nonobjc func see(_ label: String) {
        see(text(label))
    }

    func gone(_ element: XCUIElement) {
        let isGone = XCTNSPredicateExpectation(
            predicate: NSPredicate(format: "exists == false"), object: element)
        let result = XCTWaiter().wait(for: [isGone], timeout: waitSeconds)
        XCTAssertEqual(result, .completed, "\(element) is still there")
    }

    @nonobjc func tap(_ label: String) {
        tap(button(label))
    }

    func tap(_ element: XCUIElement) {
        see(element)
        element.tap()
    }

    func scroll(to element: XCUIElement) {
        for _ in 0..<scrollsMax where !element.exists || !element.isHittable { app.swipeUp() }
        see(element)
    }

    func confirm(_ label: String) {
        let matching = app.buttons.matching(NSPredicate(format: "label == %@", label))
        see(matching.firstMatch)
        matching.element(boundBy: matching.count - 1).tap()
    }

    func type(_ text: String, into identifier: String) {
        let field = any(identifier)
        tap(field)
        field.typeText(text)
    }

    func replace(_ old: String, with text: String, in identifier: String) {
        let field = any(identifier)
        see(field)
        field.coordinate(withNormalizedOffset: CGVector(dx: 0.95, dy: 0.5)).tap()
        let erase = String(repeating: XCUIKeyboardKey.delete.rawValue, count: old.count)
        field.typeText(erase + text)
    }

    func swipe(_ element: XCUIElement, revealing label: String, isLeft: Bool = true) {
        see(element)
        if isLeft {
            element.swipeLeft(velocity: .slow)
        } else {
            element.swipeRight(velocity: .slow)
        }
        let action = button(label)
        if action.waitForExistence(timeout: 2) { action.tap() }
    }

    func drag(_ element: XCUIElement, to target: XCUICoordinate, holdSeconds: TimeInterval = 1) {
        see(element)
        element.coordinate(withNormalizedOffset: CGVector(dx: 0.3, dy: 0.5)).press(
            forDuration: 1, thenDragTo: target, withVelocity: .slow,
            thenHoldForDuration: holdSeconds)
    }

    func pullDown() {
        let top = app.windows.firstMatch.coordinate(
            withNormalizedOffset: CGVector(dx: 0.5, dy: 0.25))
        let bottom = app.windows.firstMatch.coordinate(
            withNormalizedOffset: CGVector(dx: 0.5, dy: 0.8))
        top.press(forDuration: 0.05, thenDragTo: bottom)
    }

    func addTodo(_ text: String) {
        tap("Add todo")
        type(text, into: "What needs to be done?")
        tap("Add")
        gone(any("What needs to be done?"))
    }

    func day(_ date: String) -> XCUIElement {
        any("day-\(date)")
    }
}
