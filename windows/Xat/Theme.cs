using Microsoft.UI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using uniffi.xat_core;
using Windows.UI;

namespace Xat;

/// <summary>The colours. The XAML calls these functions in its bindings.</summary>
public static class Theme
{
    public static readonly Brush OnOutgoing = new SolidColorBrush(Colors.White);
    public static readonly Brush OnOutgoingSecondary = new SolidColorBrush(Color.FromArgb(0xC0, 0xFF, 0xFF, 0xFF));
    /// <summary>Darker box for a quote inside a green outgoing bubble.</summary>
    public static readonly Brush QuoteOnOutgoing = new SolidColorBrush(Color.FromArgb(0x33, 0x00, 0x00, 0x00));
    public static readonly Brush Transparent = new SolidColorBrush(Colors.Transparent);

    public static Brush Accent => Resource("XatAccentBrush");
    public static Brush Outgoing => Resource("XatOutgoingBrush");
    public static Brush PrimaryText => Resource("TextFillColorPrimaryBrush");
    public static Brush SecondaryText => Resource("TextFillColorSecondaryBrush");
    public static Brush Card => Resource("CardBackgroundFillColorDefaultBrush");
    public static Brush CardStroke => Resource("CardStrokeColorDefaultBrush");
    public static Brush Subtle => Resource("SubtleFillColorSecondaryBrush");

    /// <summary>Behind the one that is chosen in a list of buttons.</summary>
    public static Brush Chosen(bool isChosen) => isChosen ? Subtle : Transparent;

    static Brush Resource(string key) => (Brush)Application.Current.Resources[key];

    /// <summary>A colour from the core, as 0xRRGGBB.</summary>
    public static Brush Rgb(uint color) =>
        new SolidColorBrush(Color.FromArgb(0xFF, (byte)(color >> 16), (byte)(color >> 8), (byte)color));

    /// <summary>The colour of who wrote the message that is being answered.</summary>
    public static Brush ReplyTint(MessageItem? message) =>
        message is { FromMe: false } ? Rgb(message.SenderColor) : Accent;

    public static InfoBarSeverity StatusSeverity(bool isDisconnected) =>
        isDisconnected ? InfoBarSeverity.Warning : InfoBarSeverity.Informational;
}
