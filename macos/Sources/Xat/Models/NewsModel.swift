import Observation
import XatCore

/// What is new, after an update.
@MainActor
@Observable
final class NewsModel {
    private(set) var releases: [ReleaseItem] = []
    private let core: any CoreProtocol

    init(core: any CoreProtocol) {
        self.core = core
    }

    var hasNews: Bool { !releases.isEmpty }

    func refresh() {
        releases = core.news()
    }

    private(set) var isLoading = false
    private(set) var hasFailed = false

    /// Show again the notes of this version. Returns whether there are any to show.
    func recall() async -> Bool {
        isLoading = true
        let core = core
        let found = await Task.detached { core.recallNews() }.value
        isLoading = false
        hasFailed = !found
        refresh()
        return found
    }

    func dismiss() {
        core.dismissNews()
        refresh()
    }
}
