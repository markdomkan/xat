using System;
using System.Linq;

namespace Xat.ViewModels;

/// <summary>The bars that draw an audio, with the height of each one from 0 to 1.</summary>
static class WaveformBars
{
    const int Count = 36;
    /// <summary>Silence is still visible.</summary>
    const double Lowest = 0.12;
    const double LowestPlaceholder = 0.15, HighestPlaceholder = 0.45;

    /// <summary>Each bar is the loudest level of its part of the audio, and the loudest bar fills the height.</summary>
    public static double[] Of(byte[] levels)
    {
        var peak = Math.Max(levels.Max(), (byte)1);
        var bars = new double[Count];
        for (var i = 0; i < Count; i++)
        {
            var from = i * levels.Length / Count;
            var to = Math.Max(from + 1, (i + 1) * levels.Length / Count);
            bars[i] = Math.Max((double)levels[from..to].Max() / peak, Lowest);
        }
        return bars;
    }

    /// <summary>Low bars until the levels are known. They depend on the message, so they don't move when the row is made again.</summary>
    public static double[] PlaceholderFor(string id)
    {
        var random = new Random(id.GetHashCode());
        return [.. Enumerable.Range(0, Count)
            .Select(_ => LowestPlaceholder + random.NextDouble() * (HighestPlaceholder - LowestPlaceholder))];
    }
}
