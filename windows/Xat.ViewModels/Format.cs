using System;
using System.Globalization;
using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>Dates, times and sizes as the user reads them.</summary>
public static class Format
{
    const uint HighestBadge = 99;
    const int BytesPerUnit = 1024;
    static readonly string[] Units = ["B", "KB", "MB", "GB"];

    static DateTimeOffset Local(long ts) => DateTimeOffset.FromUnixTimeSeconds(ts).ToLocalTime();

    public static string Clock(long ts) => Local(ts).ToString("t", CultureInfo.CurrentCulture);

    /// <summary>The time of today, or the day.</summary>
    public static string ShortTime(long ts)
    {
        if (ts <= 0) return "";
        return IsToday(ts) ? Clock(ts) : IsYesterday(ts) ? Texts.T(TextKey.Yesterday) : Local(ts).ToString("d", CultureInfo.CurrentCulture);
    }

    public static string DayLabel(long ts) =>
        IsToday(ts) ? Texts.T(TextKey.Today) : IsYesterday(ts) ? Texts.T(TextKey.Yesterday) : Local(ts).ToString("D", CultureInfo.CurrentCulture);

    static bool IsToday(long ts) => Local(ts).Date == DateTime.Today;

    static bool IsYesterday(long ts) => Local(ts).Date == DateTime.Today.AddDays(-1);

    public static bool IsSameDay(long one, long other) => Local(one).Date == Local(other).Date;

    /// <summary>A count of unread messages. Empty if there are none.</summary>
    public static string Badge(uint unread) => unread switch
    {
        0 => "",
        > HighestBadge => $"{HighestBadge}+",
        _ => $"{unread}",
    };

    /// <summary>Minutes and seconds.</summary>
    public static string Duration(double seconds)
    {
        var whole = (int)Math.Max(0, seconds);
        return $"{whole / 60}:{whole % 60:00}";
    }

    public static string Size(ulong bytes)
    {
        if (bytes == 0) return "";
        double size = bytes;
        var unit = 0;
        while (size >= BytesPerUnit && unit < Units.Length - 1)
        {
            size /= BytesPerUnit;
            unit++;
        }
        return $"{size:0.#} {Units[unit]}";
    }
}
