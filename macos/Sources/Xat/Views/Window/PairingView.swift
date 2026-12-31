import AppKit
import CoreImage.CIFilterBuiltins
import SwiftUI
import XatCore

/// What to do to link an account, beside what its channel asks for.
struct PairingView: View {
    let account: AccountItem
    @Environment(AppModel.self) private var model

    /// What to do goes beside what the channel asks for; a title alone, above it.
    private var layout: AnyLayout {
        account.linkSteps.isEmpty ? AnyLayout(VStackLayout(spacing: 28)) : AnyLayout(HStackLayout(spacing: 48))
    }

    var body: some View {
        layout {
            VStack(alignment: .leading, spacing: 14) {
                Text(account.linkTitle).font(.largeTitle.bold())
                ForEach(Array(account.linkSteps.enumerated()), id: \.offset) { index, step in
                    Label(step, systemImage: "\(index + 1).circle")
                }
            }
            .font(.title3)
            LoginStepView(account: account)
        }
        .padding(40)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .overlay(alignment: .topLeading) {
            Button(t(.back), systemImage: "chevron.backward") { model.accounts.cancelLinking(account) }
                .labelStyle(.iconOnly)
                .controlSize(.large)
                .keyboardShortcut(.cancelAction)
                .help(t(.back))
                .padding(20)
        }
    }
}

/// Each thing that a channel can ask for has its view.
private struct LoginStepView: View {
    let account: AccountItem
    @Environment(AppModel.self) private var model

    var body: some View {
        switch account.loginStep {
        case .scan(let code, let expiresAt):
            PairingCode(code: code, expiresAt: Date(unix: expiresAt))
        case .fill(let fields, let error, let isSending):
            LoginForm(fields: fields, error: error, isSending: isSending) { answers in
                model.accounts.submitLogin(account, answers: answers)
            }
            // What was written in the form of another channel is not for this one.
            .id(account.channel)
        case .startAgain:
            ExpiredCode(account: account)
        case .wait, nil:
            ProgressView().frame(width: PairingCode.size, height: PairingCode.size)
        }
    }
}

private struct PairingCode: View {
    /// With its white border.
    static let size: CGFloat = 312
    private static let border: CGFloat = 16

    let code: String
    let expiresAt: Date

    var body: some View {
        if let image = NSImage(qrCode: code) {
            VStack(spacing: 10) {
                Image(nsImage: image)
                    .interpolation(.none)
                    .resizable()
                    .frame(width: Self.size - 2 * Self.border, height: Self.size - 2 * Self.border)
                    .padding(Self.border)
                    .background(.white, in: .rect(cornerRadius: 20))
                expiry
                    .monospacedDigit()
                    .foregroundStyle(.secondary)
            }
        }
    }

    /// "Expires in 2:40", counting down: the timer goes where the text says `{}`.
    private var expiry: Text {
        let parts = t(.expiresIn).components(separatedBy: "{}")
        let timer = Text(timerInterval: Date.now...max(expiresAt, .now))
        return Text("\(parts[0])\(timer)\(parts.dropFirst().joined())")
    }
}

/// In place of the code, once no more of them will come.
private struct ExpiredCode: View {
    let account: AccountItem
    @Environment(AppModel.self) private var model

    var body: some View {
        VStack(spacing: 14) {
            Text(t(.codeExpired)).font(.title3)
            Button(t(.newCode)) { model.accounts.link(account) }
                .buttonStyle(.borderedProminent)
                .controlSize(.large)
        }
        .frame(width: PairingCode.size, height: PairingCode.size)
    }
}

extension NSImage {
    fileprivate convenience init?(qrCode text: String) {
        let filter = CIFilter.qrCodeGenerator()
        filter.message = Data(text.utf8)
        filter.correctionLevel = "M"
        guard let output = filter.outputImage else { return nil }
        let representation = NSCIImageRep(ciImage: output.transformed(by: .init(scaleX: 10, y: 10)))
        self.init(size: representation.size)
        addRepresentation(representation)
    }
}
