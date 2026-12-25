using System;
using uniffi.xat_core;

namespace Xat.ViewModels;

static class PlaybackStateExtensions
{
    /// <summary>The part played, from 0 to 1.</summary>
    public static double Progress(this PlaybackState playback) =>
        playback.Duration > 0 ? Math.Min(playback.Position / playback.Duration, 1) : 0;
}
