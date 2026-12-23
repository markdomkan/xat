using System;
using System.Collections.Generic;
using Microsoft.UI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using uniffi.xat_core;
using Windows.UI;
using Xat.ViewModels;

namespace Xat;

/// Colours, icons and images. The XAML calls these functions in its bindings.
public static class Ui
{
    public static readonly Brush Accent = new SolidColorBrush(Color.FromArgb(0xFF, 0x25, 0xB0, 0x74));
    // Deep emerald so white text stays readable in light and dark mode.
    public static readonly Brush Outgoing = new SolidColorBrush(Color.FromArgb(0xFF, 0x0B, 0x6B, 0x4F));
    public static readonly Brush OnOutgoing = new SolidColorBrush(Colors.White);
    public static readonly Brush OnOutgoingSecondary = new SolidColorBrush(Color.FromArgb(0xC0, 0xFF, 0xFF, 0xFF));
    public static readonly Brush Transparent = new SolidColorBrush(Colors.Transparent);
    /// Darker box for a quote inside a green outgoing bubble.
    public static readonly Brush QuoteOnOutgoing = new SolidColorBrush(Color.FromArgb(0x33, 0x00, 0x00, 0x00));

    public static Brush Res(string key) => (Brush)Application.Current.Resources[key];

    /// A colour from the core, as 0xRRGGBB.
    public static Brush Rgb(uint c) => new SolidColorBrush(Color.FromArgb(0xFF, (byte)(c >> 16), (byte)(c >> 8), (byte)c));

    static readonly Dictionary<string, BitmapImage> cache = new();

    /// Decoded images are cached by path; the cache is cleared when it grows large.
    public static ImageSource? Image(string? path, int decodeWidth)
    {
        if (string.IsNullOrEmpty(path) || !System.IO.File.Exists(path)) return null;
        var key = $"{path}|{decodeWidth}";
        if (cache.TryGetValue(key, out var hit)) return hit;
        if (cache.Count > 400) cache.Clear();
        var img = new BitmapImage { DecodePixelWidth = decodeWidth, DecodePixelType = DecodePixelType.Logical };
        img.UriSource = new Uri(path);
        cache[key] = img;
        return img;
    }

    public static Brush ReplyTint(MessageItem? message) =>
        message == null || message.FromMe ? Accent : Rgb(message.SenderColor);

    public static string ReplyTitle(MessageItem? message, string chat) =>
        Texts.T(TextKey.ReplyingTo, message?.FromMe == true ? Texts.T(TextKey.You) : message?.SenderName ?? chat);

    public static InfoBarSeverity StatusSeverity(bool disconnected) =>
        disconnected ? InfoBarSeverity.Warning : InfoBarSeverity.Informational;

    public static string SidebarTip(bool visible) => Texts.T(visible ? TextKey.HideChats : TextKey.ShowChats) + " (Ctrl+B)";
    public static string PlayGlyph(bool playing) => playing ? "\uE769" : "\uE768";
    public static string SendGlyph(bool editing) => editing ? "\uE73E" : "\uE724";
    /// Microphone to go on with a paused note, pause otherwise.
    public static string RecordGlyph(bool paused) => paused ? "\uE720" : "\uE769";
    public static string RecordTip(bool paused) => Texts.T(paused ? TextKey.ContinueRecording : TextKey.PauseAndListen);
}
