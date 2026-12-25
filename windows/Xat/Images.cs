using System;
using System.Collections.Generic;
using System.IO;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;

namespace Xat;

/// <summary>The pictures of the disk, decoded at the size they are shown. The XAML calls it in its bindings.</summary>
public static class Images
{
    const int MaxCached = 400;

    static readonly Dictionary<(string Path, int Width), BitmapImage> Cache = [];

    /// <summary>`null` when there is no such file.</summary>
    public static ImageSource? Load(string? path, int decodeWidth)
    {
        if (string.IsNullOrEmpty(path) || !File.Exists(path)) return null;
        var key = (path, decodeWidth);
        if (Cache.TryGetValue(key, out var cached)) return cached;
        if (Cache.Count > MaxCached) Cache.Clear();
        var image = new BitmapImage { DecodePixelWidth = decodeWidth, DecodePixelType = DecodePixelType.Logical, UriSource = new Uri(path) };
        Cache[key] = image;
        return image;
    }
}
