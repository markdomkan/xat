using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Runtime.CompilerServices;
using Microsoft.UI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using uniffi.xat_core;
using Windows.UI;

namespace Xat;

static class Ui
{
    public static readonly Color AccentColor = Color.FromArgb(0xFF, 0x25, 0xB0, 0x74);
    public static readonly Brush Accent = new SolidColorBrush(AccentColor);
    // Deep emerald so white text stays readable in light and dark mode.
    public static readonly Brush Outgoing = new SolidColorBrush(Color.FromArgb(0xFF, 0x0B, 0x6B, 0x4F));
    public static readonly Brush OnOutgoing = new SolidColorBrush(Colors.White);
    public static readonly Brush OnOutgoingSecondary = new SolidColorBrush(Color.FromArgb(0xC0, 0xFF, 0xFF, 0xFF));
    public static readonly Brush Transparent = new SolidColorBrush(Colors.Transparent);
    /// Darker box for a quote inside a green outgoing bubble.
    public static readonly Brush QuoteOnOutgoing = new SolidColorBrush(Color.FromArgb(0x33, 0x00, 0x00, 0x00));

    public static Brush Res(string key) => (Brush)Application.Current.Resources[key];

    static readonly Color[] senderPalette =
    {
        Color.FromArgb(255, 227, 66, 163), Color.FromArgb(255, 31, 122, 237), Color.FromArgb(255, 33, 153, 84),
        Color.FromArgb(255, 224, 107, 26), Color.FromArgb(255, 143, 84, 230), Color.FromArgb(255, 5, 153, 168),
        Color.FromArgb(255, 214, 51, 61), Color.FromArgb(255, 184, 135, 5), Color.FromArgb(255, 84, 107, 245),
        Color.FromArgb(255, 107, 153, 26), Color.FromArgb(255, 237, 89, 115), Color.FromArgb(255, 69, 140, 199),
    };

    /// Same stable per-person colour as the Mac app (FNV-1a hash of the jid).
    public static Brush SenderBrush(string key)
    {
        ulong h = 1469598103934665603;
        foreach (var b in System.Text.Encoding.UTF8.GetBytes(key)) { h ^= b; h *= 1099511628211; }
        return new SolidColorBrush(senderPalette[(int)(h % (ulong)senderPalette.Length)]);
    }

    public static Visibility Show(bool v) => v ? Visibility.Visible : Visibility.Collapsed;

    static readonly Dictionary<string, BitmapImage> cache = new();

    /// Decoded images are cached by path; the cache is cleared when it grows large.
    public static BitmapImage? Image(string? path, int decodeWidth)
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

    public static DateTimeOffset Date(long ts) => DateTimeOffset.FromUnixTimeSeconds(ts).ToLocalTime();

    public static string Clock(long ts) => Date(ts).ToString("t");

    public static string ShortTime(long ts)
    {
        if (ts <= 0) return "";
        var d = Date(ts).Date;
        if (d == DateTime.Today) return Clock(ts);
        if (d == DateTime.Today.AddDays(-1)) return "Yesterday";
        return Date(ts).ToString("d");
    }

    public static string DayLabel(long ts)
    {
        var d = Date(ts).Date;
        if (d == DateTime.Today) return "Today";
        if (d == DateTime.Today.AddDays(-1)) return "Yesterday";
        return Date(ts).ToString("D");
    }

    public static bool SameDay(long a, long b) => Date(a).Date == Date(b).Date;

    public static string Duration(double secs)
    {
        var s = (int)Math.Max(0, secs);
        return $"{s / 60}:{s % 60:00}";
    }

    public static string Size(ulong bytes)
    {
        if (bytes == 0) return "";
        string[] units = { "B", "KB", "MB", "GB" };
        double v = bytes;
        int u = 0;
        while (v >= 1024 && u < units.Length - 1) { v /= 1024; u++; }
        return u == 0 ? $"{bytes} B" : $"{v:0.#} {units[u]}";
    }
}

public sealed class ChatVM
{
    public ChatItem Item { get; }
    public string Jid => Item.Jid;
    public string Name => Item.Name;
    public string Preview => Item.Preview;
    public string Time => Ui.ShortTime(Item.LastTs);
    public string Unread => Item.Unread > 99 ? "99+" : Item.Unread.ToString();
    public Visibility UnreadVisibility => Ui.Show(Item.Unread > 0);
    public Brush TimeBrush => Item.Unread > 0 ? Ui.Accent : Ui.Res("TextFillColorSecondaryBrush");
    public ImageSource? Avatar { get; }

    public ChatVM(ChatItem item)
    {
        Item = item;
        Avatar = Ui.Image(item.AvatarPath, 88);
    }
}

public sealed class MessageVM : INotifyPropertyChanged
{
    public MessageItem Item { get; }
    public bool FirstOfDay { get; }
    readonly bool isGroup;

    public MessageVM(MessageItem item, bool firstOfDay, bool isGroup)
    {
        Item = item;
        FirstOfDay = firstOfDay;
        this.isGroup = isGroup;
        var m = Media;
        if (m != null && IsVisual)
        {
            var isStill = m.Kind == MediaType.Image || m.Kind == MediaType.Sticker;
            var path = isStill ? (m.LocalPath ?? m.ThumbPath) : m.ThumbPath;
            Visual = Ui.Image(path, (int)Math.Ceiling(VisualWidth));
        }
    }

    public event PropertyChangedEventHandler? PropertyChanged;
    void Changed([CallerMemberName] string? name = null) => PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(name));

    public string Id => Item.Id;

    /// Whether this row already shows `fresh`. Records compare by value except for arrays, which
    /// compare by reference: plain `Equals` is never true for audio because of its waveform.
    public bool Shows(MessageItem fresh)
    {
        if (Item.Media is not MediaItem mine || fresh.Media is not MediaItem theirs) return Item.Equals(fresh);
        return mine.Waveform.AsSpan().SequenceEqual(theirs.Waveform)
            && Item.Equals(fresh with { Media = theirs with { Waveform = mine.Waveform } });
    }

    MediaItem? Media => Item.Deleted ? null : Item.Media;
    bool IsSticker => Media?.Kind == MediaType.Sticker;
    bool IsVisual => Media?.Kind is MediaType.Image or MediaType.Sticker or MediaType.Video or MediaType.Gif;
    bool IsMotion => Media?.Kind is MediaType.Video or MediaType.Gif;
    bool IsAudio => Media?.Kind is MediaType.Audio or MediaType.Voice;

    // Day separator
    public Visibility DayVisibility => Ui.Show(FirstOfDay);
    public string DayLabel => Ui.DayLabel(Item.Ts);

    // Bubble
    public HorizontalAlignment Alignment => Item.FromMe ? HorizontalAlignment.Right : HorizontalAlignment.Left;
    public Thickness BubbleMargin => Item.FromMe ? new Thickness(80, 2, 0, 2) : new Thickness(0, 2, 80, 2);
    public Thickness BubblePadding => IsSticker ? new Thickness(0) : new Thickness(10, 6, 10, 6);
    public Brush Bubble => IsSticker ? Ui.Transparent : Item.FromMe ? Ui.Outgoing : Ui.Res("CardBackgroundFillColorDefaultBrush");
    public Brush BubbleStroke => IsSticker || Item.FromMe ? Ui.Transparent : Ui.Res("CardStrokeColorDefaultBrush");
    public Visibility SenderVisibility => Ui.Show(isGroup && !Item.FromMe && !string.IsNullOrEmpty(Item.SenderName));
    public string Sender => Item.SenderName ?? "";
    public Brush SenderBrush => Ui.SenderBrush(Item.SenderJid ?? Sender);

    // Quoted message (this one is a reply)
    QuoteItem? Quote => Item.Deleted ? null : Item.Quote;
    public Visibility QuoteVisibility => Ui.Show(Quote != null);
    public string QuoteSender => Quote?.SenderName ?? "";
    public string QuoteText => Quote?.Text ?? "";
    /// White on the green outgoing bubble, otherwise the author's colour (accent for "You").
    public Brush QuoteAccent => OnGreen ? Ui.OnOutgoing : Quote?.FromMe == true ? Ui.Accent : Ui.SenderBrush(Quote?.SenderKey ?? "");
    public Brush QuoteTextBrush => OnGreen ? Ui.OnOutgoingSecondary : Ui.Res("TextFillColorSecondaryBrush");
    public Brush QuoteBackground => OnGreen ? Ui.QuoteOnOutgoing : Ui.Res("SubtleFillColorSecondaryBrush");
    public ImageSource? QuoteThumb => Ui.Image(Quote?.ThumbPath, 44);
    public Visibility QuoteThumbVisibility => Ui.Show(QuoteThumb != null);

    // Link preview card (wide thumbnails as a banner on top, square ones small on the left)
    LinkItem? Link => Item.Deleted || Item.Media != null ? null : Item.Link;
    public Visibility LinkVisibility => Ui.Show(Link != null);
    public string LinkTitle => Link?.Title ?? "";
    public Visibility LinkTitleVisibility => Ui.Show(!string.IsNullOrEmpty(Link?.Title));
    public string LinkDescription => Link?.Description ?? "";
    public Visibility LinkDescriptionVisibility => Ui.Show(!string.IsNullOrEmpty(Link?.Description));
    public string LinkDomain => Link?.Domain ?? "";
    public string LinkUrl => Link?.Url ?? "";
    public Brush LinkTitleBrush => OnGreen ? Ui.OnOutgoing : Ui.Res("TextFillColorPrimaryBrush");
    bool LinkWide => Link?.ThumbWide == true;
    public ImageSource? LinkBanner => LinkWide ? Ui.Image(Link?.ThumbPath, 320) : null;
    public Visibility LinkBannerVisibility => Ui.Show(LinkBanner != null);
    public ImageSource? LinkThumb => LinkWide ? null : Ui.Image(Link?.ThumbPath, 56);
    public Visibility LinkThumbVisibility => Ui.Show(LinkThumb != null);

    // Text
    public bool HasText => Item.Deleted || !string.IsNullOrEmpty(Item.Text);
    public Visibility TextVisibility => Ui.Show(HasText);
    public string Text => Item.Deleted ? (Item.FromMe ? "You deleted this message" : "This message was deleted") : Item.Text;
    public Windows.UI.Text.FontStyle TextStyle => Item.Deleted ? Windows.UI.Text.FontStyle.Italic : Windows.UI.Text.FontStyle.Normal;
    bool OnGreen => Item.FromMe && !IsSticker;
    public Brush TextBrush => OnGreen ? (Item.Deleted ? Ui.OnOutgoingSecondary : Ui.OnOutgoing)
        : Item.Deleted ? Ui.Res("TextFillColorSecondaryBrush") : Ui.Res("TextFillColorPrimaryBrush");
    public Brush MetaBrush => OnGreen ? Ui.OnOutgoingSecondary : Ui.Res("TextFillColorSecondaryBrush");
    public string Meta => (Item.Edited ? "edited · " : "") + Ui.Clock(Item.Ts) + (Item.Sending ? " · sending" : "");

    // Image / video
    public Visibility VisualVisibility => Ui.Show(IsVisual);
    public ImageSource? Visual { get; }
    public double VisualWidth => VisualSize().w;
    public double VisualHeight => VisualSize().h;
    public bool Downloading => Media?.Downloading ?? false;
    // Expired media: the phone has to upload it again first.
    public Visibility AskingPhoneVisibility => Ui.Show(Media?.AskingPhone ?? false);
    public Visibility PlayVisibility => Ui.Show(IsVisual && !Downloading && (IsMotion || (Media?.Failed ?? false)));
    public string VisualGlyph => Media?.Failed == true ? "" : Media?.LocalPath == null ? "" : "";
    public Visibility DurationVisibility => Ui.Show(IsMotion && (Media?.Seconds ?? 0) > 0);
    public string DurationText => Ui.Duration(Media?.Seconds ?? 0);

    (double w, double h) VisualSize()
    {
        var m = Media;
        if (m == null) return (0, 0);
        if (m.Kind == MediaType.Sticker) return (150, 150);
        if (m.Width == 0 || m.Height == 0) return (300, 220);
        double w = m.Width, h = m.Height;
        var scale = Math.Min(Math.Min(320 / w, 320 / h), 1);
        return (Math.Max(w * scale, 120), Math.Max(h * scale, 80));
    }

    // Audio
    public Visibility AudioVisibility => Ui.Show(IsAudio);
    public string AudioGlyph => Media?.Kind == MediaType.Voice ? "" : "";
    double progress;
    bool playing, paused;
    double position;
    public double Progress => progress;
    public string PlayGlyph => playing && !paused ? "" : "";
    public Visibility PlayGlyphVisibility => Ui.Show(!Downloading);
    public string AudioTime => Media?.AskingPhone == true ? "Asking your phone…" : Media?.Failed == true ? "Download failed" : Ui.Duration(playing ? position : Media?.Seconds ?? 0);

    /// Playback ticks update the row in place instead of rebuilding it.
    public void UpdatePlayback(PlaybackState p)
    {
        var isMe = p.PlayingId == Id;
        if (!isMe && !playing) return;
        var prog = isMe && p.Duration > 0 ? Math.Min(p.Position / p.Duration, 1) : 0;
        if (isMe == playing && p.Paused == paused && Math.Abs(prog - progress) < 0.001 && Math.Abs(p.Position - position) < 0.05) return;
        playing = isMe;
        paused = isMe && p.Paused;
        position = isMe ? p.Position : 0;
        progress = prog;
        Changed(nameof(Progress));
        Changed(nameof(PlayGlyph));
        Changed(nameof(AudioTime));
    }

    // Document
    public Visibility DocVisibility => Ui.Show(Media?.Kind == MediaType.Document);
    public string FileName => Media?.FileName ?? "Document";
    public string FileSize => Media?.AskingPhone == true ? "Asking your phone…" : Ui.Size(Media?.Size ?? 0);
    public string DocAction => Downloading ? "Downloading…" : Media?.LocalPath == null ? "Download" : "Open";
}
