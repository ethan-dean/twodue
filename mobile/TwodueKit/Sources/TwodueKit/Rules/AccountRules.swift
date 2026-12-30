public struct PasswordRequirement: Identifiable, Sendable {
    public let label: String
    let message: String
    let isMet: @Sendable (String) -> Bool

    public var id: String { label }

    public func isMetPure(_ password: String) -> Bool { isMet(password) }
}

private let specialCharacters = "!@#$%^&*()_+-=[]{};':\"\\|,.<>/?"

public let passwordRequirements: [PasswordRequirement] = [
    PasswordRequirement(
        label: "At least 8 characters",
        message: "Password must be at least 8 characters long"
    ) { $0.unicodeScalars.count >= 8 },
    PasswordRequirement(
        label: "An uppercase letter",
        message: "Password must contain at least one uppercase letter"
    ) { $0.contains { ("A"..."Z").contains($0) } },
    PasswordRequirement(
        label: "A number",
        message: "Password must contain at least one number"
    ) { $0.contains { ("0"..."9").contains($0) } },
    PasswordRequirement(
        label: "A special character",
        message: "Password must contain at least one special character"
    ) { $0.contains { specialCharacters.contains($0) } },
]

public func emailProblemPure(_ email: String) -> String? {
    let trimmed = trimmedPure(email)
    if trimmed.isEmpty { return "Email is required" }
    let halves = trimmed.split(separator: "@", omittingEmptySubsequences: false)
    guard halves.count == 2, let domain = halves.last, !trimmed.contains(where: \.isWhitespace)
    else { return "Please enter a valid email" }
    let labels = domain.split(separator: ".", omittingEmptySubsequences: false)
    let isValid = !halves[0].isEmpty && labels.count >= 2 && !labels.contains { $0.isEmpty }
    return isValid ? nil : "Please enter a valid email"
}

public func newPasswordProblemPure(_ password: String) -> String? {
    if password.isEmpty { return "Password is required" }
    return passwordRequirements.first { !$0.isMet(password) }?.message
}

public func confirmationProblemPure(_ password: String, _ confirmation: String) -> String? {
    if confirmation.isEmpty { return "Please confirm your password" }
    return password == confirmation ? nil : "Passwords do not match"
}
