enum AccountCalls {
    static func registerPure(
        email: String, password: String, timezone: String
    ) -> ApiCall<Registration> {
        ApiCall(
            .register,
            ["email": .text(email), "password": .text(password), "timezone": .text(timezone)]
        )
    }

    static func loginPure(email: String, password: String) -> ApiCall<Credentials> {
        ApiCall(.login, ["email": .text(email), "password": .text(password)])
    }

    static func requestPasswordResetPure(email: String) -> ApiCall<MessageResult> {
        ApiCall(.requestPasswordReset, ["email": .text(email)])
    }

    static func mePure() -> ApiCall<User> {
        ApiCall(.me)
    }

    static func setTimezonePure(timezone: String) -> ApiCall<User> {
        ApiCall(.updateTimezone, ["timezone": .text(timezone)])
    }

    static func setAccentColorPure(accentColor: String?) -> ApiCall<User> {
        ApiCall(.updateAccentColor, ["accentColor": .optional(accentColor)])
    }
}
