using System.Collections.Generic;
using System.Linq;
using CommunityToolkit.Mvvm.ComponentModel;
using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>
/// A message in the conversation. It only changes in place for the playback progress and for how
/// far its transcript is, which change many times: a message that changed in anything else gets a
/// new row. Drawing a row again makes the whole list flash.
/// </summary>
public class MessageRow(MessageItem item, bool isFirstOfDay, bool isGroup) : ObservableObject
{
    /// <summary>More would not fit under a short message; the list of people has them all.</summary>
    const int MaxReactions = 5;

    /// <summary>How far the audio is; `null` when it is not the one that plays.</summary>
    PlaybackState? _playback;

    public MessageItem Item { get; private set; } = item;
    public bool IsFirstOfDay { get; } = isFirstOfDay;
    public string Id => Item.Id;
    public bool CanReply => Item.CanReply;

    /// <summary>Drawn on the green bubble of our own messages.</summary>
    public bool IsOnGreen => Item.FromMe && !IsSticker;

    public string DayLabel => Format.DayLabel(Item.Ts);
    public string Sender => Item.SenderName ?? "";
    public bool ShowsSender => isGroup && !Item.FromMe && Sender.Length > 0;

    /// <summary>When it was sent, and whether it was edited or is still going out.</summary>
    public string Meta => (Item.Edited ? $"{Texts.T(TextKey.EditedLowercase)} · " : "") + Format.Clock(Item.Ts)
        + (Item.Sending ? $" · {Texts.T(TextKey.SendingLowercase)}" : "");

    // The message that this one answers
    public QuoteItem? Quote => Item.Deleted ? null : Item.Quote;
    public bool HasQuote => Quote != null;
    public string QuoteSender => Quote?.SenderName ?? "";
    public string QuoteText => Quote?.Text ?? "";

    // Preview card of a link
    public LinkItem? Link => Item.Deleted || Item.Media != null ? null : Item.Link;
    public bool HasLink => Link != null;
    public string LinkTitle => Link?.Title ?? "";
    public bool HasLinkTitle => LinkTitle.Length > 0;
    public string LinkDescription => Link?.Description ?? "";
    public bool HasLinkDescription => LinkDescription.Length > 0;
    public string LinkDomain => Link?.Domain ?? "";
    public string LinkUrl => Link?.Url ?? "";

    // Text
    public string Text => Item.Deleted ? Texts.T(Item.FromMe ? TextKey.YouDeletedMessage : TextKey.MessageWasDeleted) : Item.Text;
    public bool HasText => Text.Length > 0;
    public IReadOnlyList<(string Text, bool IsMention)> TextParts => MentionText.Split(Text, Item.Deleted ? [] : Item.Mentions);
    /// <summary>What "Copy" takes.</summary>
    public string TextToCopy => Item.Deleted ? "" : Item.Text.Length > 0 ? Item.Text : Media?.Transcript ?? "";

    // Reactions
    public bool CanReact => Item.CanReact;
    public ReactionItem[] Reactions => Item.Reactions;
    public bool HasReactions => Reactions.Length > 0;
    public bool HasMyReaction => Reactions.Any(r => r.Mine);
    /// <summary>Each emoji, with the number of people if there is more than one.</summary>
    public string ReactionsText => string.Join("  ", Reactions.Take(MaxReactions)
        .Select(r => r.Names.Length > 1 ? $"{r.Emoji} {r.Names.Length}" : r.Emoji)) + (Reactions.Length > MaxReactions ? "  …" : "");
    public bool IsMyReaction(string emoji) => Reactions.Any(r => r.Mine && r.Emoji == emoji);

    // Files
    protected MediaItem? Media => Item.Deleted ? null : Item.Media;
    public bool IsDownloading => Media?.Downloading ?? false;
    public bool HasFailed => Media?.Failed ?? false;
    public bool IsDownloaded => Media?.LocalPath != null;
    /// <summary>It is not in the server any more: the phone has to upload it again first.</summary>
    public bool IsReuploading => Media?.Reuploading ?? false;

    // Pictures, stickers and videos
    public bool IsVisual => Media?.Kind is MediaType.Image or MediaType.Sticker || IsMotion;
    public bool IsSticker => Media?.Kind == MediaType.Sticker;
    bool IsMotion => Media?.Kind is MediaType.Video or MediaType.Gif;
    public double VisualWidth => Media is MediaItem media ? VisualSize.Of(media).Width : 0;
    public double VisualHeight => Media is MediaItem media ? VisualSize.Of(media).Height : 0;
    public bool ShowsPlay => IsVisual && !IsDownloading && (IsMotion || HasFailed);
    public bool ShowsDuration => IsMotion && Media?.Seconds > 0;
    public string DurationText => Format.Duration(Media?.Seconds ?? 0);

    // Audios
    public bool IsAudio => IsVoice || Media?.Kind == MediaType.Audio;
    public bool IsVoice => Media?.Kind == MediaType.Voice;
    public bool ShowsPlayButton => !IsDownloading;
    public double[] Bars => !IsAudio ? [] : Media?.Waveform is { Length: > 0 } levels ? WaveformBars.Of(levels) : WaveformBars.PlaceholderFor(Id);
    /// <summary>From 0 to 1.</summary>
    public double Progress => _playback?.Progress() ?? 0;
    public bool IsPlaying => _playback is { Paused: false };
    public string AudioTime => IsReuploading ? Texts.T(TextKey.AskingPhone)
        : HasFailed ? Texts.T(TextKey.DownloadFailedShort)
        : Format.Duration(_playback?.Position ?? Media?.Seconds ?? 0);
    /// <summary>What is said in it, or how far writing it down is.</summary>
    public string Transcript => Media?.Transcript ?? Media?.Transcribing ?? "";
    public bool HasTranscript => Transcript.Length > 0;
    public string? TranscribeLabel => Media?.Transcribe;

    /// <summary>Whether this row can show `fresh`, updated in place. Otherwise it needs a new one.</summary>
    public bool TryUpdate(MessageItem fresh)
    {
        if (!Item.LooksLike(fresh.WithTranscriptOf(Item))) return false;
        var shown = Transcript;
        Item = fresh;
        if (Transcript == shown) return true;
        OnPropertyChanged(nameof(Transcript));
        OnPropertyChanged(nameof(HasTranscript));
        return true;
    }

    /// <summary>Playback ticks update the row in place instead of rebuilding it.</summary>
    public void UpdatePlayback(PlaybackState playback)
    {
        var mine = playback.PlayingId == Id ? playback : null;
        if (mine == _playback) return;
        _playback = mine;
        OnPropertyChanged(nameof(Progress));
        OnPropertyChanged(nameof(IsPlaying));
        OnPropertyChanged(nameof(AudioTime));
    }

    // Documents
    public bool IsDocument => Media?.Kind == MediaType.Document;
    public string FileName => Media?.FileName ?? Texts.T(TextKey.Document);
    public string FileSize => IsReuploading ? Texts.T(TextKey.AskingPhone) : Format.Size(Media?.Size ?? 0);
    public string DocumentAction => Texts.T(IsDownloading ? TextKey.Downloading : IsDownloaded ? TextKey.Open : TextKey.Download);
}
