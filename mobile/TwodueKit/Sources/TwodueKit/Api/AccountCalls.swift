enum AccountCalls {
    private static let fields = "id email timezone accentColor"

    static func registerPure(
        email: String, password: String, timezone: String
    ) -> ApiCall<Registration> {
        ApiCall(
            "register",
            """
            mutation ($email: String!, $password: String!, $timezone: String) {
              register(email: $email, password: $password, timezone: $timezone) {
                message
              }
            }
            """,
            ["email": .text(email), "password": .text(password), "timezone": .text(timezone)]
        )
    }

    static func loginPure(email: String, password: String) -> ApiCall<Credentials> {
        ApiCall(
            "login",
            """
            mutation ($email: String!, $password: String!) {
              login(email: $email, password: $password) {
                token
                user {
                  \(fields)
                }
              }
            }
            """,
            ["email": .text(email), "password": .text(password)]
        )
    }

    static func requestPasswordResetPure(email: String) -> ApiCall<MessageResult> {
        ApiCall(
            "requestPasswordReset",
            """
            mutation ($email: String!) {
              requestPasswordReset(email: $email) {
                message
              }
            }
            """,
            ["email": .text(email)]
        )
    }

    static func mePure() -> ApiCall<User> {
        ApiCall(
            "me",
            """
            query {
              me {
                \(fields)
              }
            }
            """
        )
    }

    static func setTimezonePure(timezone: String) -> ApiCall<User> {
        ApiCall(
            "updateTimezone",
            """
            mutation ($timezone: String!) {
              updateTimezone(timezone: $timezone) {
                \(fields)
              }
            }
            """,
            ["timezone": .text(timezone)]
        )
    }

    static func setAccentColorPure(accentColor: String?) -> ApiCall<User> {
        ApiCall(
            "updateAccentColor",
            """
            mutation ($accentColor: String) {
              updateAccentColor(accentColor: $accentColor) {
                \(fields)
              }
            }
            """,
            ["accentColor": .optional(accentColor)]
        )
    }
}
