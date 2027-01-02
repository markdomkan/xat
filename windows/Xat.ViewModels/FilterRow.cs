using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>One of the ways to filter the chats by channel.</summary>
public sealed class FilterRow(ChannelFilter item, bool isChosen)
{
    public ChannelFilter Item => item;
    public string Name => item.Name;
    public string Initial => item.Name[..1];
    public bool IsAll => item.Channel == null;
    public bool IsOneChannel => !IsAll;
    /// <summary>Only the filter for one channel has it.</summary>
    public uint Color => item.Color ?? 0;
    public bool IsChosen => isChosen;
    public bool HasUnread => item.UnreadChats > 0;
    public string Unread => Format.Badge(item.UnreadChats);
}
