using uniffi.xat_core;
using Xat.ViewModels;

namespace Xat.Tests;

/// <summary>Rows without the colours and images of the app.</summary>
sealed class PlainRows : IRowFactory
{
    public ChatRow Chat(ChatItem item) => new(item);
    public MessageRow Message(MessageItem item, bool isFirstOfDay, bool isGroup) => new(item, isFirstOfDay, isGroup);
}
