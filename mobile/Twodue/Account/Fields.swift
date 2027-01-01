import SwiftUI
import TwodueKit

struct FieldFrame<Content: View>: View {
    let image: String
    let problem: String?
    @ViewBuilder let content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 12) {
                Image(systemName: image).foregroundStyle(.secondary).accessibilityHidden(true)
                content
            }
            .padding(14)
            .background(Color.gray.opacity(0.15), in: .rect(cornerRadius: 12))
            if let problem {
                Text(problem).font(.caption).foregroundStyle(.red)
            }
        }
    }
}

struct EmailField: View {
    @Binding var email: String
    let problem: String?

    var body: some View {
        FieldFrame(image: "envelope", problem: problem) {
            TextField("Email", text: $email)
                .textContentType(isUnderTest ? .oneTimeCode : .username)
                .keyboardType(.emailAddress)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .accessibilityIdentifier("Email")
        }
    }
}

struct PasswordField: View {
    let label: String
    let contentType: UITextContentType
    @Binding var password: String
    let problem: String?
    @State private var isShown = false

    var body: some View {
        FieldFrame(image: "lock", problem: problem) {
            Group {
                if isShown {
                    TextField(label, text: $password)
                } else {
                    SecureField(label, text: $password)
                }
            }
            .textContentType(isUnderTest ? .oneTimeCode : contentType)
            .textInputAutocapitalization(.never)
            .autocorrectionDisabled()
            .accessibilityIdentifier(label)
            Button(
                isShown ? "Hide \(label)" : "Show \(label)",
                systemImage: isShown ? "eye.slash" : "eye"
            ) {
                isShown.toggle()
            }
            .labelStyle(.iconOnly)
            .foregroundStyle(.secondary)
        }
    }
}

struct SubmitButton: View {
    let label: String
    let isBusy: Bool
    let action: () -> Void
    @Environment(AppModel.self) private var model

    var body: some View {
        Button(action: action) {
            Text(label)
                .opacity(isBusy ? 0 : 1)
                .overlay { if isBusy { ProgressView().tint(.white) } }
                .frame(maxWidth: .infinity)
        }
        .buttonStyle(AccentButtonStyle(accent: model.accent))
        .disabled(isBusy)
    }
}

struct AccountPage<Content: View>: View {
    let title: String
    let subtitle: String
    let failure: String?
    @ViewBuilder let content: Content

    var body: some View {
        ScrollView {
            VStack(spacing: 16) {
                Image(systemName: "checkmark.circle")
                    .font(.system(size: 72, weight: .light))
                    .foregroundStyle(.tint)
                    .accessibilityHidden(true)
                Text(title)
                    .font(.largeTitle.weight(.bold))
                    .foregroundStyle(.tint)
                    .accessibilityAddTraits(.isHeader)
                Text(subtitle)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
                    .padding(.bottom, 16)
                if let failure {
                    Label(failure, systemImage: "exclamationmark.circle")
                        .font(.subheadline)
                        .foregroundStyle(.red)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(12)
                        .background(Color.red.opacity(0.1), in: .rect(cornerRadius: 8))
                        .accessibilityIdentifier("failure")
                }
                content
            }
            .padding(24)
        }
        .scrollDismissesKeyboard(.interactively)
        .frame(maxWidth: .infinity)
        .background(Color.background)
    }
}
