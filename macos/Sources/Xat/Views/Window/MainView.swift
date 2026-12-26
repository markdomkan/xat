import SwiftUI

struct MainView: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        @Bindable var chatList = model.chatList
        NavigationSplitView {
            ChatList()
                .navigationSplitViewColumnWidth(min: 260, ideal: 320, max: 420)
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
        .sheet(isPresented: Binding(get: { model.news.hasNews }, set: { if !$0 { model.news.dismiss() } })) {
            NewsView().tint(.brand)
        }
        .tint(.brand)
    }
}
