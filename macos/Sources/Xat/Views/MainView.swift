import SwiftUI

struct MainView: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        @Bindable var model = model
        NavigationSplitView {
            ChatList()
                .navigationSplitViewColumnWidth(min: 260, ideal: 320, max: 420)
        } detail: {
            if model.selected != nil {
                ConversationView()
            } else {
                ContentUnavailableView(
                    "No Conversation Selected", systemImage: "message",
                    description: Text("Choose a chat from the sidebar."))
            }
        }
        .searchable(text: $model.search, placement: .sidebar, prompt: "Search")
        .tint(accent)
    }
}
