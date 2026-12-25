using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
using System.Linq;

namespace Xat.ViewModels;

/// <summary>Changes a list on screen in place: emptying it would throw away where the user had scrolled to.</summary>
static class KeyedList
{
    /// <summary>Leave in `list` the rows of `updated`, in their order. The ones that are already there don't move.</summary>
    public static void Update<TRow>(ObservableCollection<TRow> list, IReadOnlyList<TRow> updated, Func<TRow, string> keyOf)
        where TRow : class
    {
        // In a long conversation every new message pushes the oldest one out, so the first rows do move.
        var kept = updated.Select(keyOf).ToHashSet();
        for (var i = list.Count - 1; i >= 0; i--)
            if (!kept.Contains(keyOf(list[i]))) list.RemoveAt(i);
        for (var i = 0; i < updated.Count; i++) Place(list, i, updated[i], keyOf);
    }

    static void Place<TRow>(ObservableCollection<TRow> list, int index, TRow row, Func<TRow, string> keyOf)
        where TRow : class
    {
        var key = keyOf(row);
        if (index < list.Count && keyOf(list[index]) == key)
        {
            if (!ReferenceEquals(list[index], row)) list[index] = row;
            return;
        }
        // New here, or it changed places.
        for (var i = list.Count - 1; i > index; i--)
            if (keyOf(list[i]) == key) list.RemoveAt(i);
        list.Insert(index, row);
    }
}
