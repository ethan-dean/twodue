import XCTest

final class AccountTests: PhoneTest {
    func testSignUpRefusesBadPasswords() {
        launch(isNew: true)
        step("refusing a weak password")
        tap("Sign up")
        type(backend.email, into: "Email")
        type("weak", into: "Password")
        type("other", into: "Confirm Password")
        tap("Create Account")
        see("Password must be at least 8 characters long")
        see("Passwords do not match")
        XCTAssertFalse(text("Check Your Email").exists)
    }

    func testSignUpToSignOut() async throws {
        step("creating the account")
        launch(isNew: true)
        fillSignUp()
        see("Check Your Email")
        tap("Return to Sign In")
        step("refusing an unverified email")
        signIn(password: Backend.password)
        see("Email not verified")
        try await backend.verifyEmail()
        step("signing in")
        tap("Sign In")
        see(any("empty-space"))
        step("opening again signed in")
        launch(isNew: false)
        see(any("empty-space"))
        step("signing out")
        tap("Settings")
        see(backend.email)
        app.swipeUp()
        tap("Sign Out")
        see("Are you sure you want to sign out?")
        confirm("Sign Out")
        see("Sign in to continue")
        launch(isNew: false)
        see("Sign in to continue")
    }

    func testForgottenPassword() async throws {
        try await signUp()
        launch(isNew: true)
        step("asking for a reset link")
        tap("Forgot password?")
        type(backend.email, into: "Email")
        tap("Send Reset Link")
        see("Email Sent!")
        let token = try await backend.emailedToken("reset-password")
        try await backend.send(
            """
            mutation ($token: String!, $password: String!) {
              resetPassword(token: $token, newPassword: $password) { message }
            }
            """,
            ["token": token, "password": "Another1!"]
        )
        step("signing in with the new password")
        tap("Return to Sign In")
        signIn(password: Backend.password)
        see(any("failure"))
        replace(Backend.password, with: "Another1!", in: "Password")
        tap("Sign In")
        see(any("empty-space"))
    }

    func testSettings() async throws {
        try await signUp()
        step("choosing a theme and accent")
        tap("Settings")
        tap("Dark")
        tap("Purple")
        try await eventually("the accent is saved") {
            let me = try await self.backend.send("{ me { accentColor } }")["me"] as? Json
            return me?["accentColor"] is String
        }
        step("choosing a timezone")
        tap(any("timezone"))
        let search = app.searchFields.firstMatch
        tap(search)
        search.typeText("tokyo")
        tap("Asia/Tokyo")
        try await eventually("the timezone is saved") {
            let me = try await self.backend.send("{ me { timezone } }")["me"] as? Json
            return me?["timezone"] as? String == "Asia/Tokyo"
        }
        step("opening again with the same settings")
        launch(isNew: false)
        tap("Settings")
        see(button("Purple"))
        XCTAssertTrue(button("Purple").isSelected)
        XCTAssertTrue(button("Dark").isSelected)
    }
}
