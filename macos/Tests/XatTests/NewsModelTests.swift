import Testing

@testable import Xat
@testable import XatCore

@MainActor
struct NewsModelTests {
    @Test func theNewsStayUntilTheyAreDismissed() {
        let core = FakeCore()
        let model = AppModel(core: core) { _ in }
        #expect(!model.news.hasNews)

        core.releases = [ReleaseItem(version: "1.2.3", summary: "", sections: [])]
        model.refresh()
        #expect(model.news.hasNews)

        model.news.dismiss()
        #expect(!model.news.hasNews)
        #expect(core.calls.contains("dismiss news"))
    }

    @Test func theNewsCanBeReadAgain() async {
        let core = FakeCore()
        let model = AppModel(core: core) { _ in }
        #expect(await !model.news.recall())
        #expect(model.news.hasFailed)

        core.publishedNews = [ReleaseItem(version: "1.2.3", summary: "", sections: [])]
        #expect(await model.news.recall())
        #expect(model.news.hasNews && !model.news.hasFailed && !model.news.isLoading)
    }
}
