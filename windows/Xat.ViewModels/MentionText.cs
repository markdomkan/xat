using System;
using System.Collections.Generic;
using System.Linq;
using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>A text in pieces, to make the people it mentions stand out.</summary>
static class MentionText
{
    public static IReadOnlyList<(string Text, bool IsMention)> Split(string text, IEnumerable<MentionItem> mentions)
    {
        // Longest first: "@Ana Puig" is not "@Ana".
        var tags = mentions.Select(m => "@" + m.Name).OrderByDescending(t => t.Length).ToArray();
        var parts = new List<(string, bool)>();
        var plainStart = 0;
        for (var at = text.IndexOf('@'); at >= 0; at = NextAt(text, Math.Max(at + 1, plainStart)))
        {
            if (tags.FirstOrDefault(t => text.AsSpan(at).StartsWith(t, StringComparison.Ordinal)) is not string tag) continue;
            if (at > plainStart) parts.Add((text[plainStart..at], false));
            parts.Add((tag, true));
            plainStart = at + tag.Length;
        }
        if (plainStart < text.Length) parts.Add((text[plainStart..], false));
        return parts;
    }

    static int NextAt(string text, int from) => from < text.Length ? text.IndexOf('@', from) : -1;
}
