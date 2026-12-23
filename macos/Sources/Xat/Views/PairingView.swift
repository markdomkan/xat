import AppKit
import CoreImage.CIFilterBuiltins
import SwiftUI

struct PairingView: View {
    @Environment(AppModel.self) private var model
    /// `nil` once the codes have expired.
    let code: String?
    let expiresAt: Date?

    var body: some View {
        HStack(spacing: 48) {
            VStack(alignment: .leading, spacing: 14) {
                Text(t(.linkTitle)).font(.largeTitle.bold())
                Label(t(.linkStepOpen), systemImage: "1.circle")
                Label(t(.linkStepDevices), systemImage: "2.circle")
                Label(t(.linkStepScan), systemImage: "3.circle")
            }
            .font(.title3)
            if let code {
                if let image = qrImage(code) {
                    VStack(spacing: 10) {
                        Image(nsImage: image)
                            .interpolation(.none)
                            .resizable()
                            .frame(width: 280, height: 280)
                            .padding(16)
                            .background(.white, in: .rect(cornerRadius: 20))
                        if let expiresAt {
                            expiry(at: expiresAt)
                                .monospacedDigit()
                                .foregroundStyle(.secondary)
                        }
                    }
                }
            } else {
                VStack(spacing: 14) {
                    Text(t(.codeExpired)).font(.title3)
                    Button(t(.newCode)) { model.newQr() }
                        .buttonStyle(.borderedProminent)
                        .controlSize(.large)
                }
                .frame(width: 312, height: 312)
            }
        }
        .padding(40)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    /// "Expires in 2:40", counting down: the timer goes where the text says `{}`.
    private func expiry(at expiresAt: Date) -> Text {
        let parts = t(.expiresIn).components(separatedBy: "{}")
        let timer = Text(timerInterval: Date.now...max(expiresAt, .now))
        return Text("\(parts[0])\(timer)\(parts.dropFirst().joined())")
    }

    private func qrImage(_ text: String) -> NSImage? {
        let filter = CIFilter.qrCodeGenerator()
        filter.message = Data(text.utf8)
        filter.correctionLevel = "M"
        guard let output = filter.outputImage else { return nil }
        let rep = NSCIImageRep(ciImage: output.transformed(by: .init(scaleX: 10, y: 10)))
        let image = NSImage(size: rep.size)
        image.addRepresentation(rep)
        return image
    }
}
