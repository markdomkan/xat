using System;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;
using uniffi.xat_core;
using Windows.UI.Text;
using Xat.ViewModels;

namespace Xat.Rows;

/// <summary>A message with the colours, the images and the sizes of its bubble.</summary>
public sealed class StyledMessageRow : MessageRow
{
    public StyledMessageRow(MessageItem item, bool isFirstOfDay, bool isGroup) : base(item, isFirstOfDay, isGroup)
    {
        if (!IsVisual || Media is not MediaItem media) return;
        var isStill = media.Kind is MediaType.Image or MediaType.Sticker;
        Visual = Images.Load(isStill ? media.LocalPath ?? media.ThumbPath : media.ThumbPath, (int)Math.Ceiling(VisualWidth));
    }

    // Bubble
    public HorizontalAlignment Alignment => Item.FromMe ? HorizontalAlignment.Right : HorizontalAlignment.Left;
    public Thickness BubbleMargin => Item.FromMe ? new Thickness(40, 2, 0, 2) : new Thickness(0, 2, 40, 2);
    public Thickness BubblePadding => IsSticker ? new Thickness(0) : new Thickness(10, 6, 10, 6);
    public Brush Bubble => IsSticker ? Theme.Transparent : Item.FromMe ? Theme.Outgoing : Theme.Card;
    public Brush BubbleStroke => IsSticker || Item.FromMe ? Theme.Transparent : Theme.CardStroke;
    public Brush SenderBrush => Theme.Rgb(Item.SenderColor);

    // Reactions
    /// <summary>The button to react goes on the side of the bubble that has room.</summary>
    public int ReactColumn => Item.FromMe ? 0 : 2;
    public Brush ReactionsStroke => HasMyReaction ? Theme.Accent : Theme.CardStroke;

    // Quoted message. White on the green outgoing bubble, otherwise the author's colour (accent for "You").
    public Brush QuoteAccent => IsOnGreen ? Theme.OnOutgoing : Quote is { FromMe: false } q ? Theme.Rgb(q.SenderColor) : Theme.Accent;
    public Brush QuoteTextBrush => IsOnGreen ? Theme.OnOutgoingSecondary : Theme.SecondaryText;
    public Brush QuoteBackground => IsOnGreen ? Theme.QuoteOnOutgoing : Theme.Subtle;
    public ImageSource? QuoteThumb => Images.Load(Quote?.ThumbPath, 44);
    public bool HasQuoteThumb => QuoteThumb != null;

    // Link preview card (wide thumbnails as a banner on top, square ones small on the left)
    public Brush LinkTitleBrush => IsOnGreen ? Theme.OnOutgoing : Theme.PrimaryText;
    public ImageSource? LinkBanner => Link is { ThumbWide: true } link ? Images.Load(link.ThumbPath, 320) : null;
    public bool HasLinkBanner => LinkBanner != null;
    public ImageSource? LinkThumb => Link is { ThumbWide: false } link ? Images.Load(link.ThumbPath, 56) : null;
    public bool HasLinkThumb => LinkThumb != null;

    // Text
    public FontStyle TextStyle => Item.Deleted ? FontStyle.Italic : FontStyle.Normal;
    public Brush TextBrush => Item.Deleted ? MetaBrush : IsOnGreen ? Theme.OnOutgoing : Theme.PrimaryText;
    public Brush MetaBrush => IsOnGreen ? Theme.OnOutgoingSecondary : Theme.SecondaryText;

    // Media
    public ImageSource? Visual { get; }
    /// <summary>Retry, download or play.</summary>
    public string VisualGlyph => HasFailed ? Glyphs.Retry : IsDownloaded ? Glyphs.PlayIcon : Glyphs.Download;
    public Brush WaveformBrush => IsOnGreen ? Theme.OnOutgoing : Theme.Accent;
    public string AudioGlyph => IsVoice ? Glyphs.Microphone : Glyphs.Music;
}
