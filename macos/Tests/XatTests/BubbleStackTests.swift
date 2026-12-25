import SwiftUI
import Testing

@testable import Xat

@MainActor
struct BubbleStackTests {
    private final class Box {
        var frame = CGRect.zero
        func save(_ new: CGRect) { frame = new }
    }

    /// Where a photo of 100 pt goes under a quote of 300 pt.
    private func photoFrame(trailing: Bool) -> CGRect {
        let box = Box()
        let stack = BubbleStack(isTrailing: trailing) {
            Color.clear.frame(width: 300, height: 10)
            Color.clear.frame(width: 100, height: 10)
                .background {
                    GeometryReader { geo in
                        let _ = box.save(geo.frame(in: .global))
                        Color.clear
                    }
                }
        }
        let host = NSHostingView(rootView: stack)
        host.frame = CGRect(x: 0, y: 0, width: 300, height: 26)
        host.layoutSubtreeIfNeeded()
        return box.frame
    }

    @Test func aNarrowPhotoGoesToTheSideOfItsMessage() {
        #expect(photoFrame(trailing: true).maxX == 300)
        #expect(photoFrame(trailing: false).minX == 0)
        #expect(photoFrame(trailing: false).width == 100)
    }
}
