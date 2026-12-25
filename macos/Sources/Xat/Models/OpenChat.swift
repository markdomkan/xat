import Observation

/// Which chat is open, for the models that act on it.
@MainActor
@Observable
final class OpenChat {
    var id: String?
}
