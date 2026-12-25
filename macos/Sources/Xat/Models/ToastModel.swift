import Observation

/// A notice that goes away by itself.
@MainActor
@Observable
final class ToastModel {
    private static let duration = Duration.seconds(4)

    private(set) var text: String?

    func show(_ text: String) {
        self.text = text
        Task {
            try? await Task.sleep(for: Self.duration)
            if self.text == text { self.text = nil }
        }
    }
}
