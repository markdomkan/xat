using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>A chat in the list.</summary>
public class ChatRow(ChatItem item)
{
    public ChatItem Item { get; } = item;
    public string Id => Item.Id;
    public string Name => Item.Name;
    public string Preview => Item.Preview;
    public string Time => Format.ShortTime(Item.LastTs);
    public bool HasUnread => Item.Unread > 0;
    public string Unread => Format.Badge(Item.Unread);
    /// <summary>Its channel, if the list has chats of several.</summary>
    public ChannelMark? Mark => Item.Mark;
    public bool HasMark => Mark != null;
    public string MarkName => Mark?.Name ?? "";
}
