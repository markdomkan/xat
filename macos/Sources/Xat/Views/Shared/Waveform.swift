import SwiftUI

/// Voice-note waveform from the message's real levels; click or drag to seek.
struct Waveform: View {
    /// From 0 to 100.
    let levels: [UInt8]
    /// Gives each audio its own bars while its levels are not known.
    let seed: String
    let progress: Double
    let tint: Color
    let onSeek: (Double) -> Void
    @State private var dragged: Double?

    private static let maxBars = 36
    private static let gap: CGFloat = 2
    private static let minBarWidth: CGFloat = 1.5
    private static let minBarHeight: CGFloat = 3

    var body: some View {
        GeometryReader { geometry in
            let size = geometry.size
            let bars = heights(count: barCount(in: size.width))
            let gaps = CGFloat(bars.count - 1) * Self.gap
            let width = max(Self.minBarWidth, (size.width - gaps) / CGFloat(bars.count))
            HStack(alignment: .center, spacing: Self.gap) {
                ForEach(bars.indices, id: \.self) { index in
                    Capsule()
                        .fill(isPlayed(index, of: bars.count) ? tint : tint.opacity(0.35))
                        .frame(width: width, height: max(Self.minBarHeight, size.height * bars[index]))
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .contentShape(.rect)
            .gesture(seekGesture(width: size.width))
        }
    }

    private func isPlayed(_ index: Int, of count: Int) -> Bool {
        (Double(index) + 0.5) / Double(count) <= dragged ?? progress
    }

    private func seekGesture(width: CGFloat) -> some Gesture {
        let fraction = { (value: DragGesture.Value) in min(max(value.location.x / width, 0), 1) }
        return DragGesture(minimumDistance: 0)
            .onChanged { dragged = fraction($0) }
            .onEnded {
                dragged = nil
                onSeek(fraction($0))
            }
    }

    /// Fewer bars when there is no room for all of them.
    private func barCount(in width: CGFloat) -> Int {
        min(Self.maxBars, max(1, Int((width + Self.gap) / (Self.minBarWidth + Self.gap))))
    }

    /// The height of each bar, from 0 to 1.
    private func heights(count: Int) -> [CGFloat] {
        levels.isEmpty ? Self.placeholder(seed: seed, count: count) : Self.peaks(of: levels, count: count)
    }

    /// The loudest level of the part of each bar, as loud as the loudest one lets it be.
    private static func peaks(of levels: [UInt8], count: Int) -> [CGFloat] {
        let loudest = CGFloat(max(levels.max() ?? 1, 1))
        return (0..<count).map { index in
            let start = index * levels.count / count
            let end = max(start + 1, (index + 1) * levels.count / count)
            let peak = CGFloat(levels[start..<min(end, levels.count)].max() ?? 0)
            return max(0.12, peak / loudest)
        }
    }

    /// Bars that look like a voice, always the same ones for a seed (FNV-1a and a linear generator).
    private static func placeholder(seed: String, count: Int) -> [CGFloat] {
        var state = seed.utf8.reduce(1_469_598_103_934_665_603 as UInt64) { hash, byte in
            (hash ^ UInt64(byte)) &* 1_099_511_628_211
        }
        return (0..<count).map { _ in
            state = state &* 6_364_136_223_846_793_005 &+ 1_442_695_040_888_963_407
            return 0.15 + CGFloat((state >> 33) % 300) / 1000
        }
    }
}
