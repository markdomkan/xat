using System;
using System.Collections.Generic;
using System.Linq;
using CommunityToolkit.Mvvm.ComponentModel;
using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>The people tagged in the draft, and the list to choose them from.</summary>
public sealed partial class MentionsViewModel(ICore core, OpenChat openChat) : ObservableObject
{
    readonly List<MentionItem> _picked = [];
    readonly HashSet<string> _requestedAvatars = [];
    /// <summary>Where the `@` being typed is.</summary>
    uint _start;
    /// <summary>Where the `@` whose list the user closed with Esc is.</summary>
    uint? _dismissedStart;

    /// <summary>Who can be tagged by the `@` being typed.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(HasSuggestions))]
    public partial MentionCandidate[] Suggestions { get; private set; } = [];

    /// <summary>The one that Enter picks.</summary>
    [ObservableProperty]
    public partial int SelectedIndex { get; private set; }

    public bool HasSuggestions => Suggestions.Length > 0;

    /// <summary>The people picked for this draft. The core tags the ones still named in the text.</summary>
    public MentionItem[] Picked => [.. _picked];

    public void StartOver(params MentionItem[] people)
    {
        _picked.Clear();
        _picked.AddRange(people);
        _dismissedStart = null;
        Suggestions = [];
    }

    public void Refresh(string draft, int cursor)
    {
        var found = Find(draft, cursor);
        _start = found?.Start ?? 0;
        var people = found?.People ?? [];
        if (people.SequenceEqual(Suggestions)) return;
        // Keep the choice while only pictures change; typing starts again at the first one.
        var selected = people.Select(p => p.Id).SequenceEqual(Suggestions.Select(p => p.Id)) ? SelectedIndex : 0;
        Suggestions = people;
        SelectedIndex = selected;
        foreach (var person in people) RequestAvatar(person);
    }

    MentionSuggestions? Find(string draft, int cursor)
    {
        if (openChat.Id is not string chat || draft.Length == 0
            || core.MentionSuggestions(chat, draft, (uint)cursor) is not MentionSuggestions found
            || IsJustPicked(draft[(int)found.Start..cursor]))
        {
            _dismissedStart = null;
            return null;
        }
        if (found.Start == _dismissedStart) return null;
        _dismissedStart = null;
        return found;
    }

    /// <summary>Right after picking "Ana" nothing is being typed, though "Ana Maria" would fit too.</summary>
    bool IsJustPicked(string typed) => _picked.Any(m => typed == TagOf(m.Name));

    void RequestAvatar(MentionCandidate person)
    {
        if (person.AvatarPath == null && _requestedAvatars.Add(person.AvatarId)) core.RequestAvatar(person.AvatarId);
    }

    public void MoveSelection(int step)
    {
        var count = Suggestions.Length;
        if (count > 0) SelectedIndex = (SelectedIndex + step + count) % count;
    }

    public void Dismiss()
    {
        _dismissedStart = _start;
        Suggestions = [];
    }

    /// <summary>Pick this person, or the selected one. Returns what to write from the `@` on, and where it is.</summary>
    public (int Start, string Tag)? Pick(MentionCandidate? person)
    {
        if (!HasSuggestions) return null;
        person ??= Suggestions[SelectedIndex];
        _picked.Add(new MentionItem(person.Id, person.Name));
        return ((int)_start, TagOf(person.Name));
    }

    static string TagOf(string name) => $"@{name} ";
}
