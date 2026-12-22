using System;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;
using uniffi.xat_core;
using Xat.ViewModels;

namespace Xat;

/// Adds the colours and images of WinUI to the rows.
sealed class WinUiRows : IRowFactory
{
    public ChatRow Chat(ChatItem item) => new ChatVM(item);
    public MessageRow Message(MessageItem item, bool firstOfDay, bool isGroup) => new MessageVM(item, firstOfDay, isGroup);
}

public sealed class ChatVM(ChatItem item) : ChatRow(item)
{
    public Brush TimeBrush => HasUnread ? Ui.Accent : Ui.Res("TextFillColorSecondaryBrush");
    public ImageSource? Avatar { get; } = Ui.Image(item.AvatarPath, 88);
}

public sealed class MessageVM : MessageRow
{
    public MessageVM(MessageItem item, bool firstOfDay, bool isGroup) : base(item, firstOfDay, isGroup)
    {
        if (!IsVisual || Media is not MediaItem m) return;
        var isStill = m.Kind is MediaType.Image or MediaType.Sticker;
        Visual = Ui.Image(isStill ? m.LocalPath ?? m.ThumbPath : m.ThumbPath, (int)Math.Ceiling(VisualWidth));
    }

    // Bubble
    public HorizontalAlignment Alignment => Item.FromMe ? HorizontalAlignment.Right : HorizontalAlignment.Left;
    public Thickness BubbleMargin => Item.FromMe ? new Thickness(40, 2, 0, 2) : new Thickness(0, 2, 40, 2);
    public Thickness BubblePadding => IsSticker ? new Thickness(0) : new Thickness(10, 6, 10, 6);
    public Brush Bubble => IsSticker ? Ui.Transparent : Item.FromMe ? Ui.Outgoing : Ui.Res("CardBackgroundFillColorDefaultBrush");
    public Brush BubbleStroke => IsSticker || Item.FromMe ? Ui.Transparent : Ui.Res("CardStrokeColorDefaultBrush");
    public Brush SenderBrush => Ui.Rgb(Item.SenderColor);

    // Reactions
    /// The button to react goes on the side of the bubble that has room.
    public int ReactColumn => Item.FromMe ? 0 : 2;
    public Brush ReactionsStroke => HasMyReaction ? Ui.Accent : Ui.Res("CardStrokeColorDefaultBrush");

    // Quoted message. White on the green outgoing bubble, otherwise the author's colour (accent for "You").
    public Brush QuoteAccent => OnGreen ? Ui.OnOutgoing : Quote is { FromMe: false } q ? Ui.Rgb(q.SenderColor) : Ui.Accent;
    public Brush QuoteTextBrush => OnGreen ? Ui.OnOutgoingSecondary : Ui.Res("TextFillColorSecondaryBrush");
    public Brush QuoteBackground => OnGreen ? Ui.QuoteOnOutgoing : Ui.Res("SubtleFillColorSecondaryBrush");
    public ImageSource? QuoteThumb => Ui.Image(Quote?.ThumbPath, 44);
    public bool HasQuoteThumb => QuoteThumb != null;

    // Link preview card (wide thumbnails as a banner on top, square ones small on the left)
    public Brush LinkTitleBrush => OnGreen ? Ui.OnOutgoing : Ui.Res("TextFillColorPrimaryBrush");
    public ImageSource? LinkBanner => Link is { ThumbWide: true } link ? Ui.Image(link.ThumbPath, 320) : null;
    public bool HasLinkBanner => LinkBanner != null;
    public ImageSource? LinkThumb => Link is { ThumbWide: false } link ? Ui.Image(link.ThumbPath, 56) : null;
    public bool HasLinkThumb => LinkThumb != null;

    // Text
    public Windows.UI.Text.FontStyle TextStyle => Item.Deleted ? Windows.UI.Text.FontStyle.Italic : Windows.UI.Text.FontStyle.Normal;
    public Brush TextBrush => OnGreen ? (Item.Deleted ? Ui.OnOutgoingSecondary : Ui.OnOutgoing)
        : Item.Deleted ? Ui.Res("TextFillColorSecondaryBrush") : Ui.Res("TextFillColorPrimaryBrush");
    public Brush MetaBrush => OnGreen ? Ui.OnOutgoingSecondary : Ui.Res("TextFillColorSecondaryBrush");

    // Media
    public ImageSource? Visual { get; }
    /// Retry, download or play.
    public string VisualGlyph => Failed ? "\uE72C" : IsDownloaded ? "\uE768" : "\uE896";
    public Brush WaveformBrush => OnGreen ? Ui.OnOutgoing : Ui.Accent;
    public string AudioGlyph => IsVoice ? "\uE720" : "\uE8D6";
}
