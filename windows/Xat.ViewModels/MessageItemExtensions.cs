using System;
using System.Linq;
using uniffi.xat_core;

namespace Xat.ViewModels;

static class MessageItemExtensions
{
    /// <summary>
    /// Whether both show the same. Records compare by value except for arrays, which compare by
    /// reference: `Equals` is never true, because the core builds the arrays again each time.
    /// </summary>
    public static bool LooksLike(this MessageItem mine, MessageItem other)
    {
        if (!mine.Mentions.SequenceEqual(other.Mentions) || !HasSameReactions(mine.Reactions, other.Reactions)) return false;
        other = other with { Reactions = mine.Reactions, Mentions = mine.Mentions, Media = WithArraysOf(mine.Media, other.Media) };
        return mine.Equals(other);
    }

    /// <summary>`item`, with what `other` says about writing its audio down.</summary>
    public static MessageItem WithTranscriptOf(this MessageItem item, MessageItem other) =>
        item.Media is MediaItem media && other.Media is MediaItem source
            ? item with { Media = media with { Transcript = source.Transcript, Transcribing = source.Transcribing, Transcribe = source.Transcribe } }
            : item;

    static bool HasSameReactions(ReactionItem[] mine, ReactionItem[] other) =>
        mine.Length == other.Length && mine.Zip(other).All(p => p.First with { Names = p.Second.Names } == p.Second
            && p.First.Names.SequenceEqual(p.Second.Names));

    /// <summary>`other`, with the waveform of `mine` if they are equal.</summary>
    static MediaItem? WithArraysOf(MediaItem? mine, MediaItem? other) =>
        mine != null && other != null && mine.Waveform.AsSpan().SequenceEqual(other.Waveform)
            ? other with { Waveform = mine.Waveform }
            : other;
}
