using uniffi.xat_core;

namespace Xat.ViewModels;

/// A chat in the list.
public class ChatRow(ChatItem item)
{
    public ChatItem Item { get; } = item;
    public string Jid => Item.Jid;
    public string Name => Item.Name;
    public string Preview => Item.Preview;
    public string Time => Format.ShortTime(Item.LastTs);
    public bool HasUnread => Item.Unread > 0;
    public string Unread => Item.Unread > 99 ? "99+" : Item.Unread.ToString();
}
