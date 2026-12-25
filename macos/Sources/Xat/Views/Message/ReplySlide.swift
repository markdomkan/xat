import SwiftUI

extension View {
    /// Moves a message that is being swiped, with an arrow behind it that says what letting go does.
    func slides(by offset: CGFloat) -> some View { modifier(ReplySlide(distance: offset)) }
}

private struct ReplySlide: ViewModifier {
    let distance: CGFloat

    /// Letting go now replies.
    private var isReady: Bool { distance >= SwipeModel.threshold }
    private var progress: CGFloat { min(1, distance / SwipeModel.threshold) }

    func body(content: Content) -> some View {
        content
            .offset(x: distance)
            .background(alignment: .leading) {
                Image(systemName: "arrowshape.turn.up.left.circle.fill")
                    .font(.system(size: 22))
                    .symbolRenderingMode(.palette)
                    .foregroundStyle(.white, isReady ? .brand : Color.secondary.opacity(0.6))
                    .opacity(progress)
                    .scaleEffect(isReady ? 1.1 : 0.6 + 0.4 * progress)
                    .animation(.snappy(duration: 0.15), value: isReady)
                    .padding(.leading, 4)
            }
    }
}
