import AppKit
import CoreImage.CIFilterBuiltins
import SwiftUI

/// How to link the account with the phone, beside the code to scan.
struct PairingView<Code: View>: View {
    @ViewBuilder let code: Code

    var body: some View {
        HStack(spacing: 48) {
            VStack(alignment: .leading, spacing: 14) {
                Text(t(.linkTitle)).font(.largeTitle.bold())
                Label(t(.linkStepOpen), systemImage: "1.circle")
                Label(t(.linkStepDevices), systemImage: "2.circle")
                Label(t(.linkStepScan), systemImage: "3.circle")
            }
            .font(.title3)
            code
        }
        .padding(40)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

struct PairingCode: View {
    let code: String
    let expiresAt: Date

    var body: some View {
        if let image = NSImage(qrCode: code) {
            VStack(spacing: 10) {
                Image(nsImage: image)
                    .interpolation(.none)
                    .resizable()
                    .frame(width: 280, height: 280)
                    .padding(16)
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
struct ExpiredCode: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        VStack(spacing: 14) {
            Text(t(.codeExpired)).font(.title3)
            Button(t(.newCode)) { model.account.requestNewCode() }
                .buttonStyle(.borderedProminent)
                .controlSize(.large)
        }
        .frame(width: 312, height: 312)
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
