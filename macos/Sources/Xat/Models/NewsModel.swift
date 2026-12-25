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

    func dismiss() {
        core.dismissNews()
        refresh()
    }
}
