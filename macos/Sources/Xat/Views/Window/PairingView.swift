import AppKit
import CoreImage.CIFilterBuiltins
import SwiftUI
import XatCore

/// How to link an account with the phone, beside the code to scan.
struct PairingView: View {
    let account: AccountItem
    @Environment(AppModel.self) private var model

    var body: some View {
        HStack(spacing: 48) {
            VStack(alignment: .leading, spacing: 14) {
                Text(t(.linkTitle)).font(.largeTitle.bold())
                ForEach(Array(account.linkSteps.enumerated()), id: \.offset) { index, step in
                    Label(step, systemImage: "\(index + 1).circle")
                }
            }
            .font(.title3)
            PairingStatus(account: account)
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

/// The code, or why there is none.
private struct PairingStatus: View {
    let account: AccountItem

    var body: some View {
        switch account.status {
        case .qr(let code, let expiresAt):
            PairingCode(code: code, expiresAt: Date(unix: expiresAt))
        case .qrExpired:
            ExpiredCode(account: account)
        case .starting, .unlinked, .linking, .syncing, .connected, .disconnected, .unlinking:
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
