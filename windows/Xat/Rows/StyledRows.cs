using uniffi.xat_core;
using Xat.ViewModels;

namespace Xat.Rows;

/// <summary>Adds the colours and images of WinUI to the rows.</summary>
sealed class StyledRows : IRowFactory
{
    public ChatRow Chat(ChatItem item) => new StyledChatRow(item);
    public MessageRow Message(MessageItem item, bool isFirstOfDay, bool isGroup) => new StyledMessageRow(item, isFirstOfDay, isGroup);
}
