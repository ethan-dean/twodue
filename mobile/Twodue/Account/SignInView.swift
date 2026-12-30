import SwiftUI
import TwodueKit

struct SignInView: View {
    @Environment(AppModel.self) private var model
    @State private var email = ""
    @State private var password = ""
    @State private var isChecked = false
    @State private var isBusy = false
    @State private var failure: String?

    private var emailProblem: String? { emailProblemPure(email) }
    private var passwordProblem: String? { password.isEmpty ? "Password is required" : nil }

    var body: some View {
        NavigationStack {
            AccountPage(title: "Twodue", subtitle: "Sign in to continue", failure: failure) {
                EmailField(email: $email, problem: isChecked ? emailProblem : nil)
                PasswordField(
                    label: "Password", contentType: .password, password: $password,
                    problem: isChecked ? passwordProblem : nil
                )
                .onSubmit(submit)
                NavigationLink("Forgot password?") { ForgotPasswordView(email: email) }
                    .frame(maxWidth: .infinity, alignment: .trailing)
                SubmitButton(label: "Sign In", isBusy: isBusy, action: submit)
                HStack {
                    Text("Don't have an account?").foregroundStyle(.secondary)
                    NavigationLink("Sign up") { SignUpView() }.fontWeight(.bold)
                }
                .padding(.top, 8)
            }
        }
    }

    private func submit() {
        isChecked = true
        guard emailProblem == nil, passwordProblem == nil, !isBusy else { return }
        Haptics.act()
        isBusy = true
        failure = nil
        Task {
            do {
                try await model.signIn(email: email, password: password)
            } catch {
                failure = failureMessagePure(error)
            }
            isBusy = false
        }
    }
}
