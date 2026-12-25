using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>Creates the rows, so the app can add its colours and images to them.</summary>
public interface IRowFactory
{
    ChatRow Chat(ChatItem item);
    MessageRow Message(MessageItem item, bool isFirstOfDay, bool isGroup);
}
