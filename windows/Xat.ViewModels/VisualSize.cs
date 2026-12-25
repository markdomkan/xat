using System;
using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>The size of a picture, a sticker or a video in its bubble.</summary>
readonly record struct VisualSize(double Width, double Height)
{
    static readonly VisualSize Sticker = new(150, 150);
    static readonly VisualSize Unknown = new(300, 220);
    static readonly VisualSize Smallest = new(120, 80);
    const double LongestSide = 320;

    public static VisualSize Of(MediaItem media)
    {
        if (media.Kind == MediaType.Sticker) return Sticker;
        if (media.Width == 0 || media.Height == 0) return Unknown;
        var scale = Math.Min(LongestSide / Math.Max(media.Width, media.Height), 1);
        return new(Math.Max(media.Width * scale, Smallest.Width), Math.Max(media.Height * scale, Smallest.Height));
    }
}
