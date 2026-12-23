using System;
using uniffi.xat_core;

namespace Xat.ViewModels;

/// Dates, times and sizes as the user reads them.
public static class Format
{
    public static DateTimeOffset Date(long ts) => DateTimeOffset.FromUnixTimeSeconds(ts).ToLocalTime();

    public static string Clock(long ts) => Date(ts).ToString("t");

    public static string ShortTime(long ts)
    {
        if (ts <= 0) return "";
        return Date(ts).Date == DateTime.Today ? Clock(ts) : Yesterday(ts) ?? Date(ts).ToString("d");
    }

    public static string DayLabel(long ts) =>
        Date(ts).Date == DateTime.Today ? Texts.T(TextKey.Today) : Yesterday(ts) ?? Date(ts).ToString("D");

    static string? Yesterday(long ts) => Date(ts).Date == DateTime.Today.AddDays(-1) ? Texts.T(TextKey.Yesterday) : null;

    public static bool SameDay(long a, long b) => Date(a).Date == Date(b).Date;

    public static string Duration(double secs)
    {
        var s = (int)Math.Max(0, secs);
        return $"{s / 60}:{s % 60:00}";
    }

    public static string Size(ulong bytes)
    {
        if (bytes == 0) return "";
        string[] units = ["B", "KB", "MB", "GB"];
        double v = bytes;
        var u = 0;
        while (v >= 1024 && u < units.Length - 1) { v /= 1024; u++; }
        return u == 0 ? $"{bytes} B" : $"{v:0.#} {units[u]}";
    }
}
