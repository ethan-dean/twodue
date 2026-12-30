import SwiftUI
import TwodueKit

struct ForgotPasswordView: View {
    @Environment(AppModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State var email: String
    @State private var isChecked = false
    @State private var isBusy = false
    @State private var isSent = false
    @State private var failure: String?

    private var emailProblem: String? { emailProblemPure(email) }

    var body: some View {
        if isSent {
            AccountPage(
                title: "Email Sent!",
                subtitle: """
                    If an account exists with that email address, you will receive a password \
                    reset link shortly.
                    """,
                failure: nil
            ) {
                SubmitButton(label: "Return to Sign In", isBusy: false) { dismiss() }
            }
        } else {
            AccountPage(
                title: "Forgot Password?",
                subtitle: """
                    Enter your email address and we'll send you a link to reset your password.
                    """,
                failure: failure
            ) {
                EmailField(email: $email, problem: isChecked ? emailProblem : nil)
                SubmitButton(label: "Send Reset Link", isBusy: isBusy, action: submit)
            }
        }
    }

    private func submit() {
        isChecked = true
        guard emailProblem == nil, !isBusy else { return }
        Haptics.act()
        isBusy = true
        failure = nil
        Task {
            do {
                try await model.requestPasswordReset(email: email)
                isSent = true
            } catch {
                failure = failureMessagePure(error)
            }
            isBusy = false
        }
    }
}
