import SwiftUI
import TwodueKit

struct SignUpView: View {
    @Environment(AppModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var email = ""
    @State private var password = ""
    @State private var confirmation = ""
    @State private var timezone = TimeZone.current.identifier
    @State private var isChecked = false
    @State private var isBusy = false
    @State private var failure: String?
    @State private var registered: String?

    private var emailProblem: String? { emailProblemPure(email) }
    private var passwordProblem: String? { newPasswordProblemPure(password) }
    private var confirmationProblem: String? {
        confirmationProblemPure(password, confirmation)
    }

    var body: some View {
        if let registered {
            AccountPage(title: "Check Your Email", subtitle: registered, failure: nil) {
                SubmitButton(label: "Return to Sign In", isBusy: false) { dismiss() }
            }
        } else {
            AccountPage(title: "Twodue", subtitle: "Sign up to continue", failure: failure) {
                fields
            }
        }
    }

    @ViewBuilder
    private var fields: some View {
        EmailField(email: $email, problem: isChecked ? emailProblem : nil)
        PasswordField(
            label: "Password", contentType: .newPassword, password: $password,
            problem: isChecked ? passwordProblem : nil)
        requirements
        PasswordField(
            label: "Confirm Password", contentType: .newPassword, password: $confirmation,
            problem: isChecked ? confirmationProblem : nil)
        NavigationLink {
            TimezoneView(selected: timezone) { timezone = $0 }
        } label: {
            FieldFrame(image: "globe", problem: nil) {
                Text(timezoneLabelPure(timezone))
                    .foregroundStyle(.primary)
                    .frame(maxWidth: .infinity, alignment: .leading)
                Image(systemName: "chevron.right").foregroundStyle(.secondary)
            }
        }
        .buttonStyle(.plain)
        .accessibilityLabel("Timezone")
        .accessibilityValue(timezoneLabelPure(timezone))
        SubmitButton(label: "Create Account", isBusy: isBusy, action: submit)
    }

    private var requirements: some View {
        VStack(alignment: .leading, spacing: 4) {
            ForEach(passwordRequirements) { requirement in
                let isMet = requirement.isMetPure(password)
                Label(requirement.label, systemImage: isMet ? "checkmark.circle.fill" : "circle")
                    .foregroundStyle(isMet ? Color(model.accent) : Color.secondary)
                    .accessibilityValue(isMet ? "Met" : "Not met")
            }
        }
        .font(.footnote)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func submit() {
        isChecked = true
        guard emailProblem == nil, passwordProblem == nil, confirmationProblem == nil, !isBusy
        else { return }
        Haptics.act()
        isBusy = true
        failure = nil
        Task {
            do {
                registered = try await model.register(
                    email: email, password: password, timezone: timezone)
            } catch {
                failure = failureMessagePure(error)
            }
            isBusy = false
        }
    }
}
