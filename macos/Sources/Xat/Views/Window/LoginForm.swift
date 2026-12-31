import SwiftUI
import XatCore

/// The form that a channel asks to fill in to log in. What the user wrote stays while it is on screen.
struct LoginForm: View {
    let fields: [LoginField]
    let error: String?
    let isSending: Bool
    let submit: ([String]) -> Void

    @State private var answers: [Int: String] = [:]
    @FocusState private var focused: Int?

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            ForEach(Array(fields.enumerated()), id: \.offset) { index, field in
                VStack(alignment: .leading, spacing: 4) {
                    Text(field.label).foregroundStyle(.secondary)
                    input(field, answer: answer(index))
                        .labelsHidden()
                        .textFieldStyle(.roundedBorder)
                        .controlSize(.large)
                        .focused($focused, equals: index)
                }
            }
            if let error {
                Text(error).foregroundStyle(.red).fixedSize(horizontal: false, vertical: true)
            }
            HStack(spacing: 12) {
                Button(t(.logIn), action: send)
                    .buttonStyle(.borderedProminent)
                    .controlSize(.large)
                    .disabled(isSending)
                if isSending { ProgressView().controlSize(.small) }
            }
        }
        .frame(width: 312)
        .onSubmit(send)
        .onAppear { focused = 0 }
    }

    @ViewBuilder
    private func input(_ field: LoginField, answer: Binding<String>) -> some View {
        if field.isSecret {
            SecureField(field.label, text: answer, prompt: Text(verbatim: ""))
        } else {
            TextField(field.label, text: answer, prompt: Text(verbatim: "")).autocorrectionDisabled()
        }
    }

    private func answer(_ index: Int) -> Binding<String> {
        Binding(get: { answers[index, default: ""] }, set: { answers[index] = $0 })
    }

    private func send() {
        submit(fields.indices.map { answers[$0, default: ""] })
    }
}
