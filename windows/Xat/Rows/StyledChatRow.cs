using Microsoft.UI.Xaml.Media;
using uniffi.xat_core;
using Xat.ViewModels;

namespace Xat.Rows;

/// <summary>A chat of the list with its colours and its picture.</summary>
public sealed class StyledChatRow(ChatItem item) : ChatRow(item)
{
    const int AvatarWidth = 88;

    public Brush TimeBrush => HasUnread ? Theme.Accent : Theme.SecondaryText;
    public Brush? MarkBrush => Mark is { } mark ? Theme.Rgb(mark.Color) : null;
    public ImageSource? Avatar { get; } = Images.Load(item.AvatarPath, AvatarWidth);
}
