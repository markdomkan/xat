using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>A chat in the list.</summary>
public class ChatRow(ChatItem item)
{
    const int HighestBadge = 99;

    public ChatItem Item { get; } = item;
    public string Id => Item.Id;
    public string Name => Item.Name;
    public string Preview => Item.Preview;
    public string Time => Format.ShortTime(Item.LastTs);
    public bool HasUnread => Item.Unread > 0;
    public string Unread => Item.Unread > HighestBadge ? $"{HighestBadge}+" : $"{Item.Unread}";
}
