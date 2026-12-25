using System;
using System.Collections.Generic;
using System.Linq;
using CommunityToolkit.Mvvm.ComponentModel;
using uniffi.xat_core;

namespace Xat.ViewModels;

/// A message in the conversation. It never changes, except for the playback progress: a message
/// that changed gets a new row.
public class MessageRow(MessageItem item, bool firstOfDay, bool isGroup) : ObservableObject
{
    public MessageItem Item { get; } = item;
    public bool FirstOfDay { get; } = firstOfDay;
    public string Id => Item.Id;
    public bool CanReply => Item.CanReply;

    /// Whether this row already shows `fresh`. Records compare by value except for arrays, which
    /// compare by reference: plain `Equals` is never true because of the reactions and the waveform.
    public bool Shows(MessageItem fresh)
    {
        if (!SameReactions(Item.Reactions, fresh.Reactions)) return false;
        if (!Item.Mentions.SequenceEqual(fresh.Mentions)) return false;
        fresh = fresh with { Reactions = Item.Reactions, Mentions = Item.Mentions };
        if (Item.Media is not MediaItem mine || fresh.Media is not MediaItem theirs) return Item.Equals(fresh);
        return mine.Waveform.AsSpan().SequenceEqual(theirs.Waveform)
            && Item.Equals(fresh with { Media = theirs with { Waveform = mine.Waveform } });
    }

    static bool SameReactions(ReactionItem[] a, ReactionItem[] b) =>
        a.Length == b.Length && a.Zip(b).All(p =>
            p.First.Emoji == p.Second.Emoji && p.First.Mine == p.Second.Mine && p.First.Names.SequenceEqual(p.Second.Names));

    protected MediaItem? Media => Item.Deleted ? null : Item.Media;
    public bool IsSticker => Media?.Kind == MediaType.Sticker;
    public bool IsVisual => Media?.Kind is MediaType.Image or MediaType.Sticker or MediaType.Video or MediaType.Gif;
    bool IsMotion => Media?.Kind is MediaType.Video or MediaType.Gif;
    public bool IsAudio => Media?.Kind is MediaType.Audio or MediaType.Voice;
    public bool IsDocument => Media?.Kind == MediaType.Document;
    /// Drawn on the green bubble of our own messages.
    public bool OnGreen => Item.FromMe && !IsSticker;

    public string DayLabel => Format.DayLabel(Item.Ts);
    public string Sender => Item.SenderName ?? "";
    public bool ShowsSender => isGroup && !Item.FromMe && Sender.Length > 0;

    // Quoted message (this one is a reply)
    public QuoteItem? Quote => Item.Deleted ? null : Item.Quote;
    public bool HasQuote => Quote != null;
    public string QuoteSender => Quote?.SenderName ?? "";
    public string QuoteText => Quote?.Text ?? "";

    // Link preview card
    public LinkItem? Link => Item.Deleted || Item.Media != null ? null : Item.Link;
    public bool HasLink => Link != null;
    public string LinkTitle => Link?.Title ?? "";
    public bool HasLinkTitle => LinkTitle.Length > 0;
    public string LinkDescription => Link?.Description ?? "";
    public bool HasLinkDescription => LinkDescription.Length > 0;
    public string LinkDomain => Link?.Domain ?? "";
    public string LinkUrl => Link?.Url ?? "";

    // Text
    public string Text => !Item.Deleted ? Item.Text : Item.FromMe ? Texts.T(TextKey.YouDeletedMessage) : Texts.T(TextKey.MessageWasDeleted);
    public bool HasText => Text.Length > 0;

    /// The text in pieces, to make the mentions stand out.
    public IReadOnlyList<(string Text, bool IsMention)> TextParts
    {
        get
        {
            var parts = new List<(string, bool)>();
            var text = Text;
            // Longest first: "@Ana Puig" is not "@Ana".
            var tags = Item.Deleted ? [] : Item.Mentions.Select(m => "@" + m.Name).OrderByDescending(t => t.Length).ToArray();
            var plain = 0;
            for (var at = text.IndexOf('@'); at >= 0 && at < text.Length; at = text.IndexOf('@', at + 1))
            {
                var tag = tags.FirstOrDefault(t => text.AsSpan(at).StartsWith(t, StringComparison.Ordinal));
                if (tag == null) continue;
                if (at > plain) parts.Add((text[plain..at], false));
                parts.Add((tag, true));
                plain = at + tag.Length;
                at = plain - 1;
            }
            if (plain < text.Length) parts.Add((text[plain..], false));
            return parts;
        }
    }
    public string Meta => (Item.Edited ? $"{Texts.T(TextKey.EditedLowercase)} · " : "") + Format.Clock(Item.Ts)
        + (Item.Sending ? $" · {Texts.T(TextKey.SendingLowercase)}" : "");

    // Reactions
    /// More would not fit under a short message; the list of people has them all.
    const int MaxReactions = 5;
    public bool CanReact => Item.CanReact;
    public ReactionItem[] Reactions => Item.Reactions;
    public bool HasReactions => Reactions.Length > 0;
    public bool HasMyReaction => Reactions.Any(r => r.Mine);
    /// Each emoji, with the number of people if there is more than one.
    public string ReactionsText => string.Join("  ", Reactions.Take(MaxReactions)
        .Select(r => r.Names.Length > 1 ? $"{r.Emoji} {r.Names.Length}" : r.Emoji)) + (Reactions.Length > MaxReactions ? "  …" : "");
    public bool IsMyReaction(string emoji) => Reactions.Any(r => r.Mine && r.Emoji == emoji);

    // Image / video
    public double VisualWidth => VisualSize().Width;
    public double VisualHeight => VisualSize().Height;
    public bool Downloading => Media?.Downloading ?? false;
    public bool Failed => Media?.Failed ?? false;
    public bool IsDownloaded => Media?.LocalPath != null;
    /// Expired media: the phone has to upload it again first.
    public bool AskingPhone => Media?.AskingPhone ?? false;
    public bool ShowsPlay => IsVisual && !Downloading && (IsMotion || Failed);
    public bool ShowsDuration => IsMotion && Media?.Seconds > 0;
    public string DurationText => Format.Duration(Media?.Seconds ?? 0);

    (double Width, double Height) VisualSize()
    {
        if (Media is not MediaItem m) return (0, 0);
        if (IsSticker) return (150, 150);
        if (m.Width == 0 || m.Height == 0) return (300, 220);
        double w = m.Width, h = m.Height;
        var scale = Math.Min(Math.Min(320 / w, 320 / h), 1);
        return (Math.Max(w * scale, 120), Math.Max(h * scale, 80));
    }

    // Audio
    /// What is said in it, or how far writing it down is.
    public string Transcript => Media?.Transcript ?? Media?.Transcribing ?? "";
    public bool HasTranscript => Transcript.Length > 0;
    public string? TranscribeLabel => Media?.Transcribe;
    /// What "Copy" takes.
    public string TextToCopy => Item.Deleted ? "" : Item.Text.Length > 0 ? Item.Text : Media?.Transcript ?? "";
    public bool IsVoice => Media?.Kind == MediaType.Voice;
    public bool ShowsPlayButton => !Downloading;
    /// From 0 to 1.
    public double Progress { get; private set; }
    public bool IsPlaying => started && !paused;
    public string AudioTime => AskingPhone ? Texts.T(TextKey.AskingPhone)
        : Failed ? Texts.T(TextKey.DownloadFailedShort)
        : Format.Duration(started ? position : Media?.Seconds ?? 0);

    const int BarCount = 36;
    const double LowestBar = 0.12;

    /// Height of each bar of the waveform, from 0 to 1: the loudest level of its part of the audio.
    public double[] WaveformBars
    {
        get
        {
            if (!IsAudio) return [];
            if (Media?.Waveform is not { Length: > 0 } levels) return PlaceholderBars();
            var peak = Math.Max(levels.Max(), (byte)1);
            var bars = new double[BarCount];
            for (var i = 0; i < BarCount; i++)
            {
                var from = i * levels.Length / BarCount;
                var to = Math.Max(from + 1, (i + 1) * levels.Length / BarCount);
                bars[i] = Math.Max((double)levels[from..to].Max() / peak, LowestBar);
            }
            return bars;
        }
    }

    /// Low bars until the levels are known. They depend on the message, so they don't move when the row is made again.
    double[] PlaceholderBars()
    {
        var random = new Random(Id.GetHashCode());
        var bars = new double[BarCount];
        for (var i = 0; i < BarCount; i++) bars[i] = 0.15 + random.NextDouble() * 0.3;
        return bars;
    }

    bool started, paused;
    double position;

    /// Playback ticks update the row in place instead of rebuilding it.
    public void UpdatePlayback(PlaybackState p)
    {
        var isMe = p.PlayingId == Id;
        if (!isMe && !started) return;
        var progress = isMe && p.Duration > 0 ? Math.Min(p.Position / p.Duration, 1) : 0;
        if (isMe == started && p.Paused == paused && Math.Abs(progress - Progress) < 0.001 && Math.Abs(p.Position - position) < 0.05) return;
        started = isMe;
        paused = isMe && p.Paused;
        position = isMe ? p.Position : 0;
        Progress = progress;
        OnPropertyChanged(nameof(Progress));
        OnPropertyChanged(nameof(IsPlaying));
        OnPropertyChanged(nameof(AudioTime));
    }

    // Document
    public string FileName => Media?.FileName ?? Texts.T(TextKey.Document);
    public string FileSize => AskingPhone ? Texts.T(TextKey.AskingPhone) : Format.Size(Media?.Size ?? 0);
    public string DocumentAction => Downloading ? Texts.T(TextKey.Downloading) : IsDownloaded ? Texts.T(TextKey.Open) : Texts.T(TextKey.Download);
}
