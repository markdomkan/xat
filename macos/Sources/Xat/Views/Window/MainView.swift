import SwiftUI

struct MainView: View {
    @Environment(AppModel.self) private var model
    @FocusState private var isSearching: Bool

    var body: some View {
        @Bindable var chatList = model.chatList
        NavigationSplitView {
            // Both go away when the sidebar is hidden.
            HStack(spacing: 0) {
                if hasChannelBar { ChannelBar() }
                ChatList()
            }
            .navigationSplitViewColumnWidth(min: 260 + barWidth, ideal: 320 + barWidth, max: 420 + barWidth)
        } detail: {
            if model.selected != nil {
                ConversationView()
            } else {
                ContentUnavailableView(
                    t(.noChatTitle), systemImage: "message",
                    description: Text(t(.noChatDetail)))
            }
        }
        .searchable(text: $chatList.search, placement: .sidebar, prompt: t(.search))
        .searchFocused($isSearching)
        .onChange(of: model.chatList.isNamingSomeone) { _, isNaming in if isNaming { isSearching = true } }
        .onChange(of: isSearching) { _, isSearching in if !isSearching { model.chatList.isNamingSomeone = false } }
        .sheet(isPresented: Binding(get: { model.news.hasNews }, set: { if !$0 { model.news.dismiss() } })) {
            NewsView().tint(.brand)
        }
        .tint(.brand)
    }

    private var hasChannelBar: Bool { !model.chatList.filters.isEmpty }
    private var barWidth: CGFloat { hasChannelBar ? ChannelBar.width : 0 }
}
