import SwiftUI

/// Scrolling waveform of the last few seconds of microphone input, newest on the right.
struct LiveWaveform: View {
    /// From 0 to 1.
    let levels: [Float]

    private static let barCount = 48
    private static let gap: CGFloat = 2

    var body: some View {
        let recent = levels.suffix(Self.barCount)
        let empty = Self.barCount - recent.count
        let bars = Array(repeating: 0, count: empty) + recent
        GeometryReader { geometry in
            let gaps = CGFloat(Self.barCount - 1) * Self.gap
            let width = max(1.5, (geometry.size.width - gaps) / CGFloat(Self.barCount))
            HStack(alignment: .center, spacing: Self.gap) {
                ForEach(bars.indices, id: \.self) { index in
                    Capsule()
                        .fill(.red.opacity(index < empty ? 0.25 : 0.9))
                        .frame(width: width, height: max(3, geometry.size.height * Self.height(of: bars[index])))
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .animation(.linear(duration: 0.1), value: levels.count)
        }
    }

    /// The square root shows quiet voices too.
    private static func height(of level: Float) -> CGFloat {
        CGFloat(min(1, max(level, 0).squareRoot() * 1.3))
    }
}
